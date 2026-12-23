use super::window::NativeWindow;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// The wgpu device every native window draws with. A lost device is replaced by a new one.
pub struct Gpu {
    adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    fn mark_lost(&self, why: &str) {
        if !self.lost.swap(true, Ordering::Relaxed) {
            tracing::error!("[NativeUI] {why}; starting over with a new device");
        }
    }
}

fn instance() -> &'static wgpu::Instance {
    static INSTANCE: OnceLock<wgpu::Instance> = OnceLock::new();
    INSTANCE.get_or_init(|| {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::METAL | wgpu::Backends::DX12;
        // DirectComposition is the DX12 path that keeps a transparent window transparent.
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        wgpu::Instance::new(desc)
    })
}

/// The shared device, made again if it was lost.
fn shared(surface: &wgpu::Surface) -> anyhow::Result<Arc<Gpu>> {
    static GPU: Mutex<Option<Arc<Gpu>>> = Mutex::new(None);
    let mut shared = GPU.lock();
    if let Some(gpu) = shared
        .as_ref()
        .filter(|gpu| !gpu.lost() && gpu.adapter.is_surface_supported(surface))
    {
        return Ok(gpu.clone());
    }
    let gpu = Arc::new(create(surface)?);
    *shared = Some(gpu.clone());
    Ok(gpu)
}

fn create(surface: &wgpu::Surface) -> anyhow::Result<Gpu> {
    let request = |force_fallback_adapter| {
        tauri::async_runtime::block_on(instance().request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter,
            compatible_surface: Some(surface),
            ..Default::default()
        }))
    };
    // Windows without a usable GPU (some VMs and remote sessions) still has the WARP software adapter.
    let adapter = request(false).or_else(|err| {
        tracing::warn!("[NativeUI] no GPU adapter ({err}), trying the software one");
        request(true)
    })?;
    let (device, queue) =
        tauri::async_runtime::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    device.on_uncaptured_error(Arc::new(|err| {
        tracing::error!("[NativeUI] {err}");
    }));
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        if !flag.swap(true, Ordering::Relaxed) {
            tracing::error!("[NativeUI] GPU device lost ({reason:?}): {message}");
        }
    });
    Ok(Gpu {
        adapter,
        device,
        queue,
        lost,
    })
}

/// What came of drawing a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawn {
    Yes,
    /// Try again next frame.
    Retry,
    /// The window is covered or not on screen yet.
    Covered,
}

/// A window's surface, made once: on macOS each surface made from a view adds a Metal
/// layer to it, and an old one would keep showing its last frame.
pub struct Target(wgpu::Surface<'static>);

impl Target {
    pub fn new(window: &NativeWindow) -> anyhow::Result<Self> {
        // AppKit only lets its views take a Metal layer on the main thread.
        let (sender, receiver) = sync_channel(1);
        let for_surface = window.clone();
        window.app().run_on_main_thread(move || {
            let surface = instance().create_surface(for_surface.clone());
            for_surface.surface_made();
            let _ = sender.send(surface);
        })?;
        Ok(Self(receiver.recv()??))
    }
}

/// A drawn frame for the main thread to present, so it shows together with the window's new size.
pub struct Held {
    texture: wgpu::SurfaceTexture,
    gpu: Arc<Gpu>,
    // Dropped once presented, which lets the renderer go on.
    _presented: SyncSender<()>,
}

impl Held {
    pub fn present(self) {
        self.gpu.queue.present(self.texture);
    }
}

// Whether frames show with the main thread's other window changes, or as soon as they're ready.
#[cfg(target_os = "macos")]
fn present_with_window(surface: &wgpu::Surface, on: bool) {
    // SAFETY: the layer lives as long as the surface, and any thread may set this property.
    unsafe {
        if let Some(surface) = surface.as_hal::<wgpu::hal::api::Metal>() {
            let layer = surface.render_layer().lock();
            let _: () = objc2::msg_send![&**layer, setPresentsWithTransaction: on];
        }
    }
}

/// The device as one window uses it, made again when the device is lost.
pub struct Screen {
    pub gpu: Arc<Gpu>,
    config: wgpu::SurfaceConfiguration,
    #[cfg(target_os = "macos")]
    held: bool,
}

impl Screen {
    pub fn new(target: &Target) -> anyhow::Result<Self> {
        let gpu = shared(&target.0)?;
        let caps = target.0.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .ok_or_else(|| anyhow::anyhow!("no surface format"))?;
        // The shaders write premultiplied color; Metal only lists PostMultiplied but composites it the same way.
        let alpha_mode = [
            wgpu::CompositeAlphaMode::PreMultiplied,
            wgpu::CompositeAlphaMode::PostMultiplied,
        ]
        .into_iter()
        .find(|m| caps.alpha_modes.contains(m))
        .ok_or_else(|| anyhow::anyhow!("surface can't be transparent"))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        Ok(Self {
            gpu,
            config,
            #[cfg(target_os = "macos")]
            held: false,
        })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Drops the full-size frames kept for a window that's gone from the screen.
    pub fn release(&mut self, target: &Target) {
        (self.config.width, self.config.height) = (1, 1);
        target.0.configure(&self.gpu.device, &self.config);
    }

    /// Clears the window and runs `paint` in one render pass. The frame goes to `hold` when
    /// there's one, and is presented there.
    pub fn draw(
        &mut self,
        target: &Target,
        (width, height): (u32, u32),
        hold: Option<&SyncSender<Held>>,
        paint: impl FnOnce(&mut wgpu::RenderPass),
    ) -> Drawn {
        if width == 0 || height == 0 {
            return Drawn::Yes;
        }
        let surface = &target.0;
        let device = &self.gpu.device;
        if (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            surface.configure(device, &self.config);
        }
        #[cfg(target_os = "macos")]
        if self.held != hold.is_some() {
            self.held = hold.is_some();
            present_with_window(surface, self.held);
        }
        let texture = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(device, &self.config);
                return Drawn::Retry;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.gpu.mark_lost("a window's surface was lost");
                return Drawn::Retry;
            }
            _ => {
                std::thread::sleep(Duration::from_millis(8));
                return Drawn::Covered;
            }
        };
        let view = texture.texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        paint(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        self.gpu.queue.submit([encoder.finish()]);
        let Some(hold) = hold else {
            self.gpu.queue.present(texture);
            return Drawn::Yes;
        };
        let (presented, wait) = sync_channel(0);
        let held = Held {
            texture,
            gpu: self.gpu.clone(),
            _presented: presented,
        };
        if hold.send(held).is_err() {
            return Drawn::Retry;
        }
        let _ = wait.recv();
        Drawn::Yes
    }
}
