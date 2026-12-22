use crate::native_ui::window::{Handler, Key, Limits, Motion, Regions, TextInput, WindowEvent};
use anyhow::Context;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize};
use wgpu::rwh;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_CANDIDATEPOS, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC, IACE_DEFAULT,
    IME_COMPOSITION_STRING, ISC_SHOWUICOMPOSITIONWINDOW, ImmAssociateContextEx,
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_INSERT,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, GUI_INMOVESIZE, GUITHREADINFO, GWL_EXSTYLE,
    GWL_STYLE, GWLP_USERDATA, GetClientRect, GetCursorPos, GetGUIThreadInfo, GetWindowLongPtrW,
    GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM,
    LoadCursorW, MA_NOACTIVATE, MINMAXINFO, RegisterClassExW, SPI_GETCLIENTAREAANIMATION, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursor, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, WHEEL_DELTA, WM_CHAR, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_GETMINMAXINFO, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION,
    WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE,
    WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS,
    WM_SETTINGCHANGE, WM_SIZE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    WS_THICKFRAME,
};
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("GlimpseNativeWindow");
// Three 10 pt lines per wheel notch, Windows' default.
const NOTCH: f64 = 30.0;
// How close to a sidebar's edge a press resizes it, in points.
const GRIP: i32 = 6;

struct State {
    handler: Mutex<Option<Handler>>,
    tracking: AtomicBool,
    /// The window's size in points.
    size: (f64, f64),
    sidebar: Option<Sidebar>,
}

struct Sidebar {
    limits: Mutex<Limits>,
    regions: Mutex<Regions>,
    input: Mutex<Option<TextInput>>,
    /// The first half of a character `WM_CHAR` sends in two.
    half: Mutex<Option<u16>>,
}

pub struct Window {
    hwnd: isize,
    // Points; each move sizes the window for its monitor's scale.
    size: Mutex<(f64, f64)>,
    state: Arc<State>,
}

fn scale_of(hwnd: HWND) -> f64 {
    f64::from(unsafe { GetDpiForWindow(hwnd) }) / 96.0
}

fn monitor_frame(monitor: HMONITOR) -> anyhow::Result<(RECT, f64)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .ok()
        .context("read monitor bounds")?;
    let (mut dpi, mut dpi_y) = (0, 0);
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) }
        .context("read monitor DPI")?;
    Ok((info.rcMonitor, f64::from(dpi) / 96.0))
}

static SCREENS_CHANGED: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();

/// Runs `on_change` on the main thread whenever displays are added, removed or rescaled.
pub fn on_screens_changed(on_change: impl Fn() + Send + Sync + 'static) {
    let _ = SCREENS_CHANGED.set(Box::new(on_change));
}

fn screens_changed() {
    if let Some(on_change) = SCREENS_CHANGED.get() {
        on_change();
    }
}

/// Windows' "Animation effects" setting, off.
pub fn reduce_motion() -> bool {
    let mut animate = windows::core::BOOL(1);
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut animate as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && !animate.as_bool()
}

fn system_dark() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .is_ok_and(|light| light == 0)
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    rect
}

impl Window {
    pub fn new(size: (f64, f64), limits: Option<Limits>) -> anyhow::Result<Self> {
        static REGISTER: std::sync::Once = std::sync::Once::new();
        let instance = unsafe { GetModuleHandleW(None) }.context("get module handle")?;
        REGISTER.call_once(|| {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            unsafe { RegisterClassExW(&class) };
        });

        let mut ex_style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        if limits.is_none() {
            // Clicks pass through an overlay until `set_interactive`.
            ex_style |= WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        }
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                size.0.round() as i32,
                size.1.round() as i32,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }
        .context("create native window")?;
        let state = Arc::new(State {
            handler: Mutex::new(None),
            tracking: AtomicBool::new(false),
            size,
            sidebar: limits.map(|limits| Sidebar {
                limits: Mutex::new(limits),
                regions: Mutex::default(),
                input: Mutex::default(),
                half: Mutex::default(),
            }),
        });
        // The window is never destroyed, so this reference is never released.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::into_raw(state.clone()) as isize) };
        if let Some(limits) = limits {
            set_resizable(hwnd, limits.resizable);
            // The resize frame is cut away in WM_NCCALCSIZE; DWM still draws its shadow around
            // a window with a sliver of frame left.
            let margins = MARGINS {
                cyTopHeight: 1,
                ..Default::default()
            };
            unsafe {
                let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
                // Windows 10 has no such attribute and keeps square corners.
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &DWMWCP_ROUND as *const _ as *const c_void,
                    size_of_val(&DWMWCP_ROUND) as u32,
                );
                let _ = ImmAssociateContextEx(hwnd, HIMC::default(), 0);
            }
        }
        Ok(Self {
            hwnd: hwnd.0 as isize,
            size: Mutex::new(size),
            state,
        })
    }

    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    fn pixels(&self, scale: f64) -> (i32, i32) {
        let (width, height) = *self.size.lock();
        (
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        )
    }

    pub fn place_bottom_center(&self, bottom_margin: f64) -> anyhow::Result<()> {
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) }.context("read cursor position")?;
        let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
        let (area, scale) = monitor_frame(monitor)?;
        let (width, height) = self.pixels(scale);
        let x = area.left + (area.right - area.left - width) / 2;
        let y = area.bottom - (bottom_margin * scale).round() as i32 - height;
        unsafe {
            SetWindowPos(
                self.hwnd(),
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .context("place native window")
    }

    /// Moving first lets the size convert with the target monitor's scale; moving again undoes
    /// the shift from the resize on the way there.
    pub fn place(
        &self,
        (x, y): (i32, i32),
        scale: f64,
        (width, height): (f64, f64),
    ) -> anyhow::Result<()> {
        let size = (
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        );
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe {
            SetWindowPos(self.hwnd(), None, x, y, 0, 0, flags | SWP_NOSIZE)?;
            SetWindowPos(self.hwnd(), None, x, y, size.0, size.1, flags)?;
        }
        Ok(())
    }

    pub fn set_height(&self, height: f64, limits: Limits) -> anyhow::Result<()> {
        if let Some(sidebar) = &self.state.sidebar {
            *sidebar.limits.lock() = limits;
        }
        let hwnd = self.hwnd();
        set_resizable(hwnd, limits.resizable);
        let rect = window_rect(hwnd);
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                rect.right - rect.left,
                (height * scale_of(hwnd)).round() as i32,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        }
        .context("resize native window")
    }

    pub fn set_on_top(&self, on: bool) -> anyhow::Result<()> {
        let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.hwnd(), Some(after), 0, 0, 0, 0, flags) }
            .context("change native window level")
    }

    pub fn set_regions(&self, regions: Regions) {
        if let Some(sidebar) = &self.state.sidebar {
            *sidebar.regions.lock() = regions;
        }
    }

    /// True when the system has to be told with `text_input_moved`.
    pub fn set_text_input(&self, input: Option<TextInput>) -> bool {
        let Some(sidebar) = &self.state.sidebar else {
            return false;
        };
        let mut shared = sidebar.input.lock();
        let moved = *shared != input;
        *shared = input;
        moved
    }

    // Input methods only work while a field is edited, so keys reach the buttons otherwise.
    pub fn text_input_moved(&self) -> anyhow::Result<()> {
        let caret = (self.state.sidebar.as_ref())
            .and_then(|s| s.input.lock().as_ref().map(|input| input.caret));
        let hwnd = self.hwnd();
        let Some(caret) = caret else {
            let _ = unsafe { ImmAssociateContextEx(hwnd, HIMC::default(), 0) };
            return Ok(());
        };
        let scale = scale_of(hwnd) as f32;
        let form = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_CANDIDATEPOS,
            ptCurrentPos: POINT {
                x: (caret.x * scale) as i32,
                y: (caret.bottom() * scale) as i32,
            },
            rcArea: RECT::default(),
        };
        unsafe {
            let _ = ImmAssociateContextEx(hwnd, HIMC::default(), IACE_DEFAULT);
            let context = ImmGetContext(hwnd);
            let _ = ImmSetCandidateWindow(context, &form);
            let _ = ImmReleaseContext(hwnd, context);
        }
        Ok(())
    }

    pub fn surface_made(&self) {}

    pub fn refresh_shadow(&self) -> anyhow::Result<()> {
        Ok(())
    }

    pub fn system_dark(&self) -> bool {
        system_dark()
    }

    pub fn show(&self) -> anyhow::Result<()> {
        if self.state.sidebar.is_some() {
            let _ = unsafe { ShowWindow(self.hwnd(), SW_SHOWNOACTIVATE) };
            return Ok(());
        }
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_SHOWNOACTIVATE);
            SetWindowPos(
                self.hwnd(),
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        }
        .context("show native window")
    }

    /// Takes clicks when true; lets them through to what's below when false.
    pub fn set_interactive(&self, on: bool) -> anyhow::Result<()> {
        let bits = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
        let style = unsafe { GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE) };
        let style = if on { style & !bits } else { style | bits };
        unsafe { SetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE, style) };
        Ok(())
    }

    /// The cursor in points from the window's top-left corner.
    pub fn cursor_point(&self) -> Option<(f64, f64)> {
        let mut cursor = POINT::default();
        unsafe { GetCursorPos(&mut cursor) }.ok()?;
        let rect = window_rect(self.hwnd());
        let scale = scale_of(self.hwnd());
        Some((
            f64::from(cursor.x - rect.left) / scale,
            f64::from(cursor.y - rect.top) / scale,
        ))
    }

    pub fn hide(&self) -> anyhow::Result<()> {
        let _ = unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
        Ok(())
    }

    pub fn metrics(&self) -> (u32, u32, f64) {
        let mut rect = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd(), &mut rect) };
        (
            (rect.right - rect.left).max(0) as u32,
            (rect.bottom - rect.top).max(0) as u32,
            scale_of(self.hwnd()),
        )
    }

    pub fn native_id(&self) -> i64 {
        self.hwnd as i64
    }

    #[cfg(debug_assertions)]
    pub fn frame_physical(&self) -> PhysicalRect<i32, u32> {
        let rect = window_rect(self.hwnd());
        PhysicalRect {
            position: PhysicalPosition::new(rect.left, rect.top),
            size: PhysicalSize::new(
                (rect.right - rect.left).max(0) as u32,
                (rect.bottom - rect.top).max(0) as u32,
            ),
        }
    }

    pub fn set_handler(&self, handler: Handler) {
        *self.state.handler.lock() = Some(handler);
    }

    pub fn raw_window_handle(&self) -> rwh::RawWindowHandle {
        let hwnd = NonZeroIsize::new(self.hwnd).expect("the window exists");
        rwh::RawWindowHandle::Win32(rwh::Win32WindowHandle::new(hwnd))
    }
}

fn set_resizable(hwnd: HWND, on: bool) {
    let bit = WS_THICKFRAME.0 as isize;
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let style = if on { style | bit } else { style & !bit };
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
    }
}

fn state_of(hwnd: HWND) -> Option<&'static State> {
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    // SAFETY: set right after creation from an Arc that is never released.
    unsafe { state.as_ref() }
}

fn emit(state: &State, event: WindowEvent) {
    let handler = state.handler.lock().clone();
    if let Some(handler) = handler {
        handler(event);
    }
}

fn lparam_point(hwnd: HWND, lparam: LPARAM) -> (f64, f64) {
    let scale = scale_of(hwnd);
    let x = f64::from(lparam.0 as u16 as i16);
    let y = f64::from((lparam.0 >> 16) as u16 as i16);
    (x / scale, y / scale)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state = state_of(hwnd);
    if let Some((state, sidebar)) = state.and_then(|s| Some((s, s.sidebar.as_ref()?)))
        && let Some(result) = sidebar_proc(state, sidebar, hwnd, message, wparam, lparam)
    {
        return result;
    }
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_DISPLAYCHANGE => screens_changed(),
        // The window now sits on a display with another scale. A move by `place_bottom_center`
        // already sized it for that scale, and the rectangle Windows suggests would scale it
        // again, so it's sized from points here, keeping its bottom center.
        WM_DPICHANGED => {
            if let Some(state) = state {
                let scale = f64::from(wparam.0 as u16) / 96.0;
                let width = (state.size.0 * scale).round() as i32;
                let height = (state.size.1 * scale).round() as i32;
                let rect = window_rect(hwnd);
                if (rect.right - rect.left, rect.bottom - rect.top) != (width, height) {
                    let x = (rect.left + rect.right - width) / 2;
                    let _ = unsafe {
                        SetWindowPos(
                            hwnd,
                            None,
                            x,
                            rect.bottom - height,
                            width,
                            height,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        )
                    };
                }
            }
            screens_changed();
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP
        | WM_RBUTTONUP | WM_MOUSEWHEEL => {
            if let Some(state) = state {
                mouse(state, hwnd, message, wparam, lparam);
                return LRESULT(0);
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn mouse(state: &State, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
    let event = match message {
        WM_MOUSEMOVE => {
            if !state.tracking.swap(true, Ordering::Relaxed) {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut track) };
            }
            let (x, y) = lparam_point(hwnd, lparam);
            WindowEvent::MouseMoved { x, y }
        }
        WM_MOUSELEAVE => {
            state.tracking.store(false, Ordering::Relaxed);
            WindowEvent::MouseExited
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            // Keeps the matching button-up coming here when it's released outside.
            unsafe { SetCapture(hwnd) };
            let (x, y) = lparam_point(hwnd, lparam);
            WindowEvent::MouseDown {
                x,
                y,
                clicks: if message == WM_LBUTTONDBLCLK { 2 } else { 1 },
                shift: held(VK_SHIFT),
            }
        }
        WM_LBUTTONUP => {
            let _ = unsafe { ReleaseCapture() };
            let (x, y) = lparam_point(hwnd, lparam);
            WindowEvent::MouseUp { x, y }
        }
        WM_RBUTTONUP => {
            let (x, y) = lparam_point(hwnd, lparam);
            WindowEvent::RightClick { x, y }
        }
        _ => {
            let delta = f64::from((wparam.0 >> 16) as u16 as i16);
            WindowEvent::Scroll {
                dy: delta / f64::from(WHEEL_DELTA) * NOTCH,
                smooth: false,
            }
        }
    };
    emit(state, event);
}

fn held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

// What only a sidebar answers. None leaves the message to the overlay's handling.
fn sidebar_proc(
    state: &State,
    sidebar: &Sidebar,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    const DONE: Option<LRESULT> = Some(LRESULT(0));
    match message {
        // The default activates the window, so it can be typed in.
        WM_MOUSEACTIVATE => return Some(unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }),
        // The whole window is client area.
        WM_NCCALCSIZE if wparam.0 != 0 => return DONE,
        WM_NCHITTEST => return Some(LRESULT(hit_test(sidebar, hwnd, lparam) as isize)),
        // Menus close on any click, and a press here never reaches WM_LBUTTONDOWN.
        WM_NCLBUTTONDOWN => {
            let mut at = POINT {
                x: i32::from(lparam.0 as u16 as i16),
                y: i32::from((lparam.0 >> 16) as u16 as i16),
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut at) };
            let scale = scale_of(hwnd);
            emit(
                state,
                WindowEvent::MouseDown {
                    x: f64::from(at.x) / scale,
                    y: f64::from(at.y) / scale,
                    clicks: 1,
                    shift: false,
                },
            );
        }
        WM_NCLBUTTONDBLCLK if wparam.0 == HTCAPTION as usize => {
            emit(state, WindowEvent::DragDoubleClick);
            return DONE;
        }
        WM_GETMINMAXINFO => {
            let limits = *sidebar.limits.lock();
            let scale = scale_of(hwnd);
            // SAFETY: Windows passes a valid MINMAXINFO.
            if let Some(info) = unsafe { (lparam.0 as *mut MINMAXINFO).as_mut() } {
                info.ptMinTrackSize = POINT {
                    x: (limits.min.0 * scale).round() as i32,
                    y: (limits.min.1 * scale).round() as i32,
                };
                info.ptMaxTrackSize = POINT {
                    x: (limits.max_width * scale).round() as i32,
                    y: i32::from(i16::MAX),
                };
            }
            return DONE;
        }
        WM_SIZE => {
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            let dragged = unsafe { GetGUIThreadInfo(GetCurrentThreadId(), &mut info) }.is_ok()
                && info.flags.contains(GUI_INMOVESIZE);
            emit(
                state,
                if dragged {
                    WindowEvent::Resizing
                } else {
                    WindowEvent::Resized
                },
            );
        }
        WM_DPICHANGED => {
            // SAFETY: Windows passes the rectangle that keeps the window's size in points.
            if let Some(r) = unsafe { (lparam.0 as *const RECT).as_ref() } {
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            emit(state, WindowEvent::Resized);
            return DONE;
        }
        // Sent for light and dark mode, among everything else.
        WM_SETTINGCHANGE => emit(state, WindowEvent::Appearance),
        WM_CLOSE => {
            emit(state, WindowEvent::Close);
            return DONE;
        }
        WM_SETFOCUS => emit(state, WindowEvent::Focus(true)),
        WM_KILLFOCUS => emit(state, WindowEvent::Focus(false)),
        WM_SETCURSOR if (lparam.0 as u16) == HTCLIENT as u16 => {
            let mut at = POINT::default();
            let _ = unsafe { GetCursorPos(&mut at) };
            let _ = unsafe { ScreenToClient(hwnd, &mut at) };
            let scale = scale_of(hwnd);
            let at = (f64::from(at.x) / scale, f64::from(at.y) / scale);
            let regions = sidebar.regions.lock();
            let cursor = if Regions::any(&regions.text, at) {
                IDC_IBEAM
            } else if Regions::any(&regions.controls, at) {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
            return Some(LRESULT(1));
        }
        WM_KEYDOWN => {
            if let Some(key) = key_of(VIRTUAL_KEY(wparam.0 as u16)) {
                emit(state, WindowEvent::Key(key));
                return DONE;
            }
        }
        WM_CHAR => {
            if let Some(text) = typed(sidebar, wparam.0 as u16) {
                emit(state, WindowEvent::Text(text, None));
            }
            return DONE;
        }
        // The field draws what is being composed itself.
        WM_IME_SETCONTEXT => {
            let shown = LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
            return Some(unsafe { DefWindowProcW(hwnd, message, wparam, shown) });
        }
        WM_IME_STARTCOMPOSITION => return DONE,
        WM_IME_COMPOSITION => {
            compose(state, hwnd, lparam.0 as u32);
            return DONE;
        }
        WM_IME_ENDCOMPOSITION => {
            emit(state, WindowEvent::Composing(String::new(), 0..0));
            return DONE;
        }
        _ => {}
    }
    None
}

fn hit_test(sidebar: &Sidebar, hwnd: HWND, lparam: LPARAM) -> u32 {
    let scale = scale_of(hwnd);
    let rect = window_rect(hwnd);
    let x = i32::from(lparam.0 as u16 as i16);
    let y = i32::from((lparam.0 >> 16) as u16 as i16);
    if sidebar.limits.lock().resizable {
        let grip = (f64::from(GRIP) * scale).round() as i32;
        let (left, right) = (x < rect.left + grip, x >= rect.right - grip);
        let (top, bottom) = (y < rect.top + grip, y >= rect.bottom - grip);
        match (left, right, top, bottom) {
            (true, _, true, _) => return HTTOPLEFT,
            (_, true, true, _) => return HTTOPRIGHT,
            (true, _, _, true) => return HTBOTTOMLEFT,
            (_, true, _, true) => return HTBOTTOMRIGHT,
            (true, ..) => return HTLEFT,
            (_, true, ..) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (.., true) => return HTBOTTOM,
            _ => {}
        }
    }
    let at = (
        f64::from(x - rect.left) / scale,
        f64::from(y - rect.top) / scale,
    );
    if sidebar.regions.lock().drags(at) {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

fn key_of(key: VIRTUAL_KEY) -> Option<Key> {
    use Motion::*;
    let (control, shift) = (held(VK_CONTROL), held(VK_SHIFT));
    let word = |plain, word| if control { word } else { plain };
    Some(match key {
        VK_LEFT => Key::Move(word(Left, WordLeft), shift),
        VK_RIGHT => Key::Move(word(Right, WordRight), shift),
        VK_HOME => Key::Move(Start, shift),
        VK_END => Key::Move(End, shift),
        VK_BACK => Key::Delete(word(Left, WordLeft)),
        VK_DELETE if shift => Key::Cut,
        VK_DELETE => Key::Delete(word(Right, WordRight)),
        VK_INSERT if shift => Key::Paste,
        VK_INSERT if control => Key::Copy,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_TAB if shift => Key::BackTab,
        VK_TAB => Key::Tab,
        // Ctrl with Alt is AltGr, which types characters.
        VIRTUAL_KEY(letter) if control && !held(VIRTUAL_KEY(0x12)) => match letter as u8 {
            b'A' => Key::SelectAll,
            b'C' => Key::Copy,
            b'X' => Key::Cut,
            b'V' => Key::Paste,
            b'Z' if shift => Key::Redo,
            b'Z' => Key::Undo,
            b'Y' => Key::Redo,
            _ => return None,
        },
        _ => return None,
    })
}

// The character a WM_CHAR completes. Control characters are handled as keys.
fn typed(sidebar: &Sidebar, unit: u16) -> Option<String> {
    let mut half = sidebar.half.lock();
    if (0xD800..0xDC00).contains(&unit) {
        *half = Some(unit);
        return None;
    }
    let units: Vec<u16> = half.take().into_iter().chain([unit]).collect();
    String::from_utf16(&units)
        .ok()
        .filter(|text| !text.chars().any(char::is_control))
}

fn compose(state: &State, hwnd: HWND, flags: u32) {
    let context = unsafe { ImmGetContext(hwnd) };
    let read = |what: IME_COMPOSITION_STRING| {
        let bytes = unsafe { ImmGetCompositionStringW(context, what, None, 0) }.max(0) as u32;
        let mut units = vec![0u16; bytes as usize / 2];
        unsafe {
            ImmGetCompositionStringW(context, what, Some(units.as_mut_ptr().cast()), bytes);
        }
        String::from_utf16_lossy(&units)
    };
    if flags & GCS_RESULTSTR.0 != 0 {
        emit(state, WindowEvent::Text(read(GCS_RESULTSTR), None));
    }
    if flags & GCS_COMPSTR.0 != 0 {
        let caret = unsafe { ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0) };
        let caret = (caret & 0xFFFF).max(0) as usize;
        emit(
            state,
            WindowEvent::Composing(read(GCS_COMPSTR), caret..caret),
        );
    }
    let _ = unsafe { ImmReleaseContext(hwnd, context) };
}
