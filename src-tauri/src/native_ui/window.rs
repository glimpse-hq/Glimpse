use super::canvas::Rect;
use crate::AppRuntime;
#[cfg(target_os = "macos")]
use crate::platform::macos::native_window as platform;
#[cfg(target_os = "windows")]
use crate::platform::windows::native_window as platform;
use std::sync::Arc;
use tauri::AppHandle;
#[cfg(debug_assertions)]
use tauri::PhysicalRect;
use wgpu::rwh;

pub use platform::{on_screens_changed, reduce_motion};

/// A borderless, transparent, always-on-top window of our own. An overlay never takes focus;
/// a sidebar can be moved, resized and typed in.
#[derive(Clone)]
pub struct NativeWindow {
    app: AppHandle<AppRuntime>,
    inner: Arc<platform::Window>,
}

/// Sizes a sidebar can be dragged to, in points.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub min: (f64, f64),
    pub max_width: f64,
    pub resizable: bool,
}

/// What the main thread has to know about a sidebar's layout to answer the system right away.
#[derive(Clone, Default, PartialEq)]
pub struct Regions {
    /// Moves the window when dragged, except where something else is.
    pub drag: Rect,
    /// Shows the pointing hand.
    pub controls: Vec<Rect>,
    /// Menus, which neither drag nor point.
    pub surfaces: Vec<Rect>,
    /// Shows the text cursor.
    pub text: Vec<Rect>,
    /// Takes keyboard focus when clicked, on macOS. Everything else leaves it with the app in front.
    pub keys: Vec<Rect>,
}

impl Regions {
    pub fn drags(&self, (x, y): (f64, f64)) -> bool {
        self.drag.contains(x as f32, y as f32)
            && !Self::any(&self.controls, (x, y))
            && !Self::any(&self.surfaces, (x, y))
    }

    pub fn any(rects: &[Rect], (x, y): (f64, f64)) -> bool {
        rects.iter().any(|r| r.contains(x as f32, y as f32))
    }
}

/// The text field being edited, as input methods need to see it. Offsets are UTF-16.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInput {
    pub text: String,
    pub selection: std::ops::Range<usize>,
    pub marked: Option<std::ops::Range<usize>>,
    /// Where the caret is, in points from the window's top left.
    pub caret: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

/// A key press, already translated by the platform's own bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Moves the caret, extending the selection when true.
    Move(Motion, bool),
    /// Deletes the selection, or up to where the motion leads.
    Delete(Motion),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Up,
    Down,
    Enter,
    Escape,
    Tab,
    BackTab,
}

/// Input for a window, with positions in points from its top-left corner.
#[derive(Clone, Debug)]
pub enum WindowEvent {
    MouseMoved {
        x: f64,
        y: f64,
    },
    MouseExited,
    MouseDown {
        x: f64,
        y: f64,
        /// 2 for a double click.
        clicks: u8,
        shift: bool,
    },
    RightClick {
        x: f64,
        y: f64,
    },
    MouseUp {
        x: f64,
        y: f64,
    },
    /// Positive scrolls toward the top.
    Scroll {
        dy: f64,
        /// A trackpad, which sends smooth steps by itself. A wheel jumps.
        smooth: bool,
    },
    /// The part of a sidebar that moves it was double-clicked.
    DragDoubleClick,
    Key(Key),
    /// Typed or composed text, replacing the UTF-16 range if there is one.
    Text(String, Option<std::ops::Range<usize>>),
    /// Text an input method is still composing, and the UTF-16 selection inside it.
    Composing(String, std::ops::Range<usize>),
    /// Keyboard focus came or went.
    Focus(bool),
    Resized,
    /// An edge is being dragged. The window shows its new size once this is handled.
    Resizing,
    /// The system's light or dark appearance changed.
    Appearance,
    /// The window came out from under others, or went.
    #[cfg(target_os = "macos")]
    Visible(bool),
    /// The system asked the window to close.
    #[cfg(target_os = "windows")]
    Close,
}

pub type Handler = Arc<dyn Fn(WindowEvent) + Send + Sync>;

impl NativeWindow {
    /// Creates the hidden overlay, `size` points, on the main thread, waiting for it when called from another.
    pub fn new(app: &AppHandle<AppRuntime>, size: (f64, f64)) -> anyhow::Result<Self> {
        Self::create(app, size, None)
    }

    /// Creates a hidden sidebar, as [`Self::new`] does an overlay.
    pub fn sidebar(
        app: &AppHandle<AppRuntime>,
        size: (f64, f64),
        limits: Limits,
    ) -> anyhow::Result<Self> {
        Self::create(app, size, Some(limits))
    }

    fn create(
        app: &AppHandle<AppRuntime>,
        size: (f64, f64),
        sidebar: Option<Limits>,
    ) -> anyhow::Result<Self> {
        let window = if std::thread::current().name() == Some("main") {
            platform::Window::new(size, sidebar)?
        } else {
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);
            app.run_on_main_thread(move || {
                let _ = sender.send(platform::Window::new(size, sidebar));
            })?;
            receiver.recv()??
        };
        Ok(Self {
            app: app.clone(),
            inner: Arc::new(window),
        })
    }

    pub fn app(&self) -> &AppHandle<AppRuntime> {
        &self.app
    }

    // Queued in order, so a show after a move draws at the new place and scale.
    fn on_main(
        &self,
        apply: impl FnOnce(&platform::Window) -> anyhow::Result<()> + Send + 'static,
    ) {
        let inner = self.inner.clone();
        let queued = self.app.run_on_main_thread(move || {
            if let Err(err) = apply(&inner) {
                tracing::error!("[NativeWindow] {err:#}");
            }
        });
        if let Err(err) = queued {
            tracing::error!("[NativeWindow] {err}");
        }
    }

    /// Centers the window on the full frame of the monitor under the cursor, its bottom edge
    /// `bottom_margin` points above the monitor's bottom, sized for that monitor's scale.
    pub fn place_bottom_center(&self, bottom_margin: f64) {
        self.on_main(move |window| window.place_bottom_center(bottom_margin));
    }

    /// Takes clicks when true; lets them through to what's below when false.
    pub fn set_interactive(&self, on: bool) {
        self.on_main(move |window| window.set_interactive(on));
    }

    /// The cursor in points from the window's top-left corner.
    pub fn cursor_point(&self) -> Option<(f64, f64)> {
        self.inner.cursor_point()
    }

    /// Puts the window in front without activating anything, then calls `on_screen` once it is up.
    pub fn show(&self, on_screen: impl FnOnce() + Send + 'static) {
        self.on_main(move |window| {
            window.show()?;
            on_screen();
            Ok(())
        });
    }

    /// Orders the window out on the main thread if `still_wanted` agrees there. A show that
    /// ran inline on the main thread can come first, so the caller rechecks before it's hidden.
    pub fn hide(&self, still_wanted: impl FnOnce() -> bool + Send + 'static) {
        self.on_main(move |window| {
            if still_wanted() {
                window.hide()?;
            }
            Ok(())
        });
    }

    /// Moves a sidebar's top left to `position`, in Tauri's physical coordinates, on a monitor
    /// with `scale`, and sizes it in points.
    pub fn place(&self, position: (i32, i32), scale: f64, size: (f64, f64)) {
        self.on_main(move |window| window.place(position, scale, size));
    }

    /// Changes a sidebar's height in points, keeping its top edge, and what it can be dragged to.
    pub fn set_height(&self, height: f64, limits: Limits) {
        self.on_main(move |window| window.set_height(height, limits));
    }

    pub fn set_on_top(&self, on: bool) {
        self.on_main(move |window| window.set_on_top(on));
    }

    pub fn set_regions(&self, regions: Regions) {
        self.inner.set_regions(regions);
    }

    /// The field that takes typed text, or none.
    pub fn set_text_input(&self, input: Option<TextInput>) {
        let moved = self.inner.set_text_input(input);
        if moved {
            self.on_main(platform::Window::text_input_moved);
        }
    }

    /// Runs on the main thread once the window has the surface it's drawn with.
    pub(super) fn surface_made(&self) {
        self.inner.surface_made();
    }

    /// Fits the system's shadow to what was last drawn.
    pub fn refresh_shadow(&self) {
        self.on_main(platform::Window::refresh_shadow);
    }

    /// Whether the system is dark. A sidebar hears about changes as [`WindowEvent::Appearance`].
    pub fn system_dark(&self) -> bool {
        self.inner.system_dark()
    }

    /// The drawable size in pixels, and pixels per point.
    pub fn metrics(&self) -> (u32, u32, f64) {
        self.inner.metrics()
    }

    /// The CGWindowID on macOS, the HWND on Windows.
    pub fn native_id(&self) -> i64 {
        self.inner.native_id()
    }

    /// The frame in Tauri's physical coordinates, which on macOS are points times the window's scale.
    #[cfg(debug_assertions)]
    pub fn frame_physical(&self) -> PhysicalRect<i32, u32> {
        self.inner.frame_physical()
    }

    /// Runs `ask` on the main thread and waits for its answer, for `glimpse dev live`.
    #[cfg(all(debug_assertions, target_os = "macos"))]
    pub fn dev<R: Send + 'static>(
        &self,
        ask: impl FnOnce(&platform::Window) -> anyhow::Result<R> + Send + 'static,
    ) -> anyhow::Result<R> {
        let inner = self.inner.clone();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        self.app.run_on_main_thread(move || {
            let _ = sender.send(ask(&inner));
        })?;
        receiver.recv()?
    }

    /// Receives mouse input on the main thread.
    pub fn set_handler(&self, handler: Handler) {
        self.inner.set_handler(handler);
    }
}

impl rwh::HasWindowHandle for NativeWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        // SAFETY: the native window is never destroyed while `inner` is alive.
        Ok(unsafe { rwh::WindowHandle::borrow_raw(self.inner.raw_window_handle()) })
    }
}

impl rwh::HasDisplayHandle for NativeWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        #[cfg(target_os = "macos")]
        return Ok(rwh::DisplayHandle::appkit());
        #[cfg(target_os = "windows")]
        return Ok(rwh::DisplayHandle::windows());
    }
}
