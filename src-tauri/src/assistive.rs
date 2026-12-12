use anyhow::{Result, anyhow};

use arboard::Error as ClipboardError;
#[cfg(target_os = "windows")]
use arboard::{Clipboard, ImageData, SetExtWindows};
#[cfg(target_os = "macos")]
use arboard::{Clipboard, SetExtApple};
#[cfg(target_os = "macos")]
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGKeyCode};
#[cfg(target_os = "macos")]
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use std::{thread, time::Duration};
#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_INSERT,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_V,
};

const MAX_FOCUSED_TEXT_SNAPSHOT_LEN: usize = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub struct FocusedTextSnapshot {
    pub pid: i32,
    pub role: Option<String>,
    pub subrole: Option<String>,
    pub value: String,
    pub frame: Option<(f64, f64, f64, f64)>,
}

#[cfg(target_os = "macos")]
pub fn focused_text_snapshot() -> Option<FocusedTextSnapshot> {
    macos_ax::focused_text_snapshot()
}

#[cfg(target_os = "windows")]
pub fn focused_text_snapshot() -> Option<FocusedTextSnapshot> {
    windows_uia::focused_text_snapshot()
}

enum SelectionProbe {
    Text(String),
    Empty,
    Unknown,
}

#[cfg(target_os = "macos")]
use macos_ax::probe_selection;
#[cfg(target_os = "windows")]
use windows_uia::probe_selection;

#[cfg(target_os = "macos")]
const COPY_SETTLE: Duration = Duration::from_millis(50);
#[cfg(target_os = "windows")]
const COPY_SETTLE: Duration = Duration::from_millis(80);

pub fn get_selected_text_ax() -> Option<String> {
    match probe_selection() {
        SelectionProbe::Text(text) if !text.trim().is_empty() => return Some(text),
        SelectionProbe::Empty => return None,
        SelectionProbe::Text(_) | SelectionProbe::Unknown => {}
    }
    copy_selection_via_clipboard(COPY_SETTLE)
}

/// The selection as the accessibility API reports it, never copying. None when it can't tell.
pub fn selected_text_without_copy() -> Option<String> {
    match probe_selection() {
        SelectionProbe::Text(text) if !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
mod macos_ax {
    use super::SelectionProbe;
    use core_foundation::base::{CFRelease, CFType, CFTypeRef, TCFType};
    use core_foundation::string::CFString;
    use std::ffi::c_void;
    use std::ptr;

    type AXUIElementRef = *mut c_void;
    type AXError = i32;
    const AX_ERROR_SUCCESS: AXError = 0;
    const AX_VALUE_TYPE_CG_POINT: u32 = 1;
    const AX_VALUE_TYPE_CG_SIZE: u32 = 2;
    const AX_VALUE_TYPE_CF_RANGE: u32 = 4;

    #[repr(C)]
    struct CFRange {
        location: isize,
        length: isize,
    }

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
        fn AXUIElementCopyAttributeValue(
            element: *mut c_void,
            attribute: *const c_void,
            value: *mut *mut c_void,
        ) -> i32;
        fn AXUIElementGetPid(element: *mut c_void, pid: *mut i32) -> i32;
        fn AXUIElementSetMessagingTimeout(element: *mut c_void, timeout: f32) -> i32;
        fn AXValueGetValue(value: *const c_void, ax_type: u32, value_ptr: *mut c_void) -> bool;
        fn AXIsProcessTrusted() -> u8;
    }

    pub(super) fn probe_selection() -> SelectionProbe {
        let Some(focused) = copy_focused_element() else {
            return SelectionProbe::Unknown;
        };

        unsafe {
            let result = probe_focused(focused);
            CFRelease(focused as CFTypeRef);
            result
        }
    }

    pub(super) fn focused_text_snapshot() -> Option<super::FocusedTextSnapshot> {
        let focused = copy_focused_element()?;

        unsafe {
            let role = read_string_attribute(focused, "AXRole");
            let subrole = read_string_attribute(focused, "AXSubrole");
            if is_secure_text_field(role.as_deref(), subrole.as_deref()) {
                CFRelease(focused as CFTypeRef);
                return None;
            }

            let Some(value) = read_string_attribute(focused, "AXValue") else {
                CFRelease(focused as CFTypeRef);
                return None;
            };
            if value.len() > super::MAX_FOCUSED_TEXT_SNAPSHOT_LEN {
                CFRelease(focused as CFTypeRef);
                return None;
            }

            let frame = read_frame(focused);
            let Some(pid) = read_pid(focused) else {
                CFRelease(focused as CFTypeRef);
                return None;
            };
            CFRelease(focused as CFTypeRef);

            Some(super::FocusedTextSnapshot {
                pid,
                role,
                subrole,
                value,
                frame,
            })
        }
    }

    fn copy_focused_element() -> Option<AXUIElementRef> {
        if unsafe { AXIsProcessTrusted() } == 0 {
            return None;
        }

        let pid = crate::accessibility_context::frontmost_pid()?;
        unsafe {
            let app = AXUIElementCreateApplication(pid);
            if app.is_null() {
                return None;
            }
            AXUIElementSetMessagingTimeout(
                app,
                crate::accessibility_context::AX_MESSAGING_TIMEOUT_SECS,
            );

            let focused_attr = CFString::new("AXFocusedUIElement");
            let mut focused: *mut c_void = ptr::null_mut();
            let err = AXUIElementCopyAttributeValue(
                app,
                focused_attr.as_concrete_TypeRef() as *const c_void,
                &mut focused,
            );
            CFRelease(app as CFTypeRef);

            if err != AX_ERROR_SUCCESS || focused.is_null() {
                return None;
            }

            Some(focused)
        }
    }

    fn is_secure_text_field(role: Option<&str>, subrole: Option<&str>) -> bool {
        matches!(role, Some("AXSecureTextField")) || matches!(subrole, Some("AXSecureTextField"))
    }

    unsafe fn probe_focused(focused: AXUIElementRef) -> SelectionProbe {
        unsafe {
            if let Some(text) = read_string_attribute(focused, "AXSelectedText")
                && !text.is_empty()
            {
                return SelectionProbe::Text(text);
            }

            if matches!(
                read_selected_text_range(focused),
                Some(CFRange { length: 0, .. })
            ) {
                return SelectionProbe::Empty;
            }

            SelectionProbe::Unknown
        }
    }

    unsafe fn read_string_attribute(element: AXUIElementRef, attribute: &str) -> Option<String> {
        unsafe {
            let value = copy_attribute(element, attribute)?;
            let cf_type: CFType = CFType::wrap_under_create_rule(value as *const _);
            let cf_string = cf_type.downcast::<CFString>()?;
            Some(cf_string.to_string())
        }
    }

    unsafe fn read_selected_text_range(element: AXUIElementRef) -> Option<CFRange> {
        unsafe {
            let value = copy_attribute(element, "AXSelectedTextRange")?;
            let mut range = CFRange {
                location: 0,
                length: 0,
            };
            let ok = AXValueGetValue(
                value,
                AX_VALUE_TYPE_CF_RANGE,
                &mut range as *mut CFRange as *mut c_void,
            );
            CFRelease(value as CFTypeRef);

            ok.then_some(range)
        }
    }

    unsafe fn read_pid(element: AXUIElementRef) -> Option<i32> {
        unsafe {
            let mut pid = 0;
            let err = AXUIElementGetPid(element, &mut pid);
            (err == AX_ERROR_SUCCESS).then_some(pid)
        }
    }

    unsafe fn read_frame(element: AXUIElementRef) -> Option<(f64, f64, f64, f64)> {
        unsafe {
            let position_value = copy_attribute(element, "AXPosition")?;
            let Some(size_value) = copy_attribute(element, "AXSize") else {
                CFRelease(position_value as CFTypeRef);
                return None;
            };

            let mut point = CGPoint { x: 0.0, y: 0.0 };
            let mut size = CGSize {
                width: 0.0,
                height: 0.0,
            };
            let point_ok = AXValueGetValue(
                position_value,
                AX_VALUE_TYPE_CG_POINT,
                &mut point as *mut CGPoint as *mut c_void,
            );
            let size_ok = AXValueGetValue(
                size_value,
                AX_VALUE_TYPE_CG_SIZE,
                &mut size as *mut CGSize as *mut c_void,
            );
            CFRelease(position_value as CFTypeRef);
            CFRelease(size_value as CFTypeRef);

            (point_ok && size_ok).then_some((point.x, point.y, size.width, size.height))
        }
    }

    unsafe fn copy_attribute(element: AXUIElementRef, attribute: &str) -> Option<*mut c_void> {
        unsafe {
            let attribute = CFString::new(attribute);
            let mut value: *mut c_void = ptr::null_mut();
            let err = AXUIElementCopyAttributeValue(
                element,
                attribute.as_concrete_TypeRef() as *const c_void,
                &mut value,
            );

            if err == AX_ERROR_SUCCESS && !value.is_null() {
                return Some(value);
            }

            None
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_uia {
    use super::{FocusedTextSnapshot, MAX_FOCUSED_TEXT_SNAPSHOT_LEN, SelectionProbe};
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
            IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId,
        },
    };

    // Every dictation stop waits on this. Chromium can take over a second to answer its
    // first query, and UI Automation's own timeouts don't cut that short.
    const SELECTION_DEADLINE: std::time::Duration = std::time::Duration::from_millis(100);

    pub(super) fn focused_text_snapshot() -> Option<FocusedTextSnapshot> {
        unsafe {
            let _guard = ComGuard::new()?;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            let element = automation.GetFocusedElement().ok()?;

            if element.CurrentIsPassword().ok()?.as_bool() {
                return None;
            }

            let value = read_text_value(&element)?;
            if value.len() > MAX_FOCUSED_TEXT_SNAPSHOT_LEN {
                return None;
            }

            let pid = element.CurrentProcessId().ok()?;
            let role = element
                .CurrentControlType()
                .ok()
                .map(|control_type| control_type.0.to_string());
            let subrole = element
                .CurrentLocalizedControlType()
                .ok()
                .map(|control_type| control_type.to_string());
            let frame = element.CurrentBoundingRectangle().ok().map(|rect| {
                (
                    rect.left as f64,
                    rect.top as f64,
                    (rect.right - rect.left) as f64,
                    (rect.bottom - rect.top) as f64,
                )
            });

            Some(FocusedTextSnapshot {
                pid,
                role,
                subrole,
                value,
                frame,
            })
        }
    }

    // One read at a time, so an app whose UI Automation calls never return holds at most one thread.
    static READ_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

    pub(super) fn probe_selection() -> SelectionProbe {
        if READ_IN_FLIGHT.swap(true, Ordering::AcqRel) {
            return SelectionProbe::Unknown;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        // Abandoned on timeout; a slow app can't block the caller.
        std::thread::spawn(move || {
            let probe = unsafe { read_selection() };
            READ_IN_FLIGHT.store(false, Ordering::Release);
            let _ = tx.send(probe);
        });
        rx.recv_timeout(SELECTION_DEADLINE)
            .ok()
            .flatten()
            .unwrap_or(SelectionProbe::Unknown)
    }

    unsafe fn read_selection() -> Option<SelectionProbe> {
        unsafe {
            let _guard = ComGuard::new()?;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            let element = automation.GetFocusedElement().ok()?;
            if element.CurrentIsPassword().ok()?.as_bool() {
                return Some(SelectionProbe::Empty);
            }
            let pattern = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()?;
            let ranges = pattern.GetSelection().ok()?;
            let max_length = MAX_FOCUSED_TEXT_SNAPSHOT_LEN.try_into().ok()?;
            let mut text = String::new();
            for index in 0..ranges.Length().ok()? {
                let range = ranges.GetElement(index).ok()?;
                text.push_str(&range.GetText(max_length).ok()?.to_string());
            }
            Some(if text.trim().is_empty() {
                SelectionProbe::Empty
            } else {
                SelectionProbe::Text(text)
            })
        }
    }

    fn read_text_value(element: &IUIAutomationElement) -> Option<String> {
        unsafe {
            if let Ok(pattern) =
                element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            {
                return Some(pattern.CurrentValue().ok()?.to_string());
            }

            let pattern = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()?;
            let range = pattern.DocumentRange().ok()?;
            let max_length = MAX_FOCUSED_TEXT_SNAPSHOT_LEN
                .saturating_add(1)
                .try_into()
                .ok()?;

            Some(range.GetText(max_length).ok()?.to_string())
        }
    }

    struct ComGuard {
        uninitialize_on_drop: bool,
    }

    impl ComGuard {
        fn new() -> Option<Self> {
            let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            if result.is_ok() {
                Some(Self {
                    uninitialize_on_drop: true,
                })
            } else if result == RPC_E_CHANGED_MODE {
                Some(Self {
                    uninitialize_on_drop: false,
                })
            } else {
                None
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.uninitialize_on_drop {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
const COPY_KEY: CGKeyCode = 8;
#[cfg(target_os = "macos")]
const PASTE_KEY: CGKeyCode = 9;

#[cfg(target_os = "macos")]
fn send_shortcut_keystroke(key: CGKeyCode) -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
        .map_err(|_| anyhow!("Failed to create CGEventSource"))?;

    let key_down = CGEvent::new_keyboard_event(source.clone(), key, true)
        .map_err(|_| anyhow!("Failed to create key-down event"))?;
    key_down.set_flags(CGEventFlags::CGEventFlagCommand);
    key_down.post(CGEventTapLocation::HID);

    thread::sleep(Duration::from_millis(5));

    let key_up = CGEvent::new_keyboard_event(source, key, false)
        .map_err(|_| anyhow!("Failed to create key-up event"))?;
    key_up.set_flags(CGEventFlags::empty());
    key_up.post(CGEventTapLocation::HID);

    Ok(())
}

#[cfg(target_os = "windows")]
// Ctrl+C interrupts console programs when there is no selection.
const COPY_KEY: VIRTUAL_KEY = VK_INSERT;
#[cfg(target_os = "windows")]
const PASTE_KEY: VIRTUAL_KEY = VK_V;

#[cfg(target_os = "windows")]
fn send_shortcut_keystroke(key: VIRTUAL_KEY) -> Result<()> {
    // SendInput adds to the keys the user is still holding, unlike a CGEvent
    // whose flags replace them. A held shortcut modifier would change the
    // copy or paste shortcut, so release it first.
    let held: Vec<(VIRTUAL_KEY, KEYBD_EVENT_FLAGS)> = [
        (VK_LSHIFT, KEYBD_EVENT_FLAGS(0)),
        (VK_RSHIFT, KEYBD_EVENT_FLAGS(0)),
        (VK_LMENU, KEYBD_EVENT_FLAGS(0)),
        (VK_RMENU, KEYEVENTF_EXTENDEDKEY),
        (VK_LWIN, KEYEVENTF_EXTENDEDKEY),
        (VK_RWIN, KEYEVENTF_EXTENDEDKEY),
    ]
    .into_iter()
    .filter(|(vk, _)| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
    .collect();

    let mut inputs = Vec::with_capacity(held.len() * 2 + 8);
    let masks_alt_or_win = held
        .iter()
        .any(|(vk, _)| ![VK_LSHIFT, VK_RSHIFT].contains(vk));
    if masks_alt_or_win {
        inputs.push(keyboard_input(VK_DUMMY, KEYBD_EVENT_FLAGS(0)));
        inputs.push(keyboard_input(VK_DUMMY, KEYEVENTF_KEYUP));
    }
    for &(vk, flags) in &held {
        inputs.push(keyboard_input(vk, flags | KEYEVENTF_KEYUP));
    }
    let flags = if key == VK_INSERT {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    inputs.extend([
        keyboard_input(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        keyboard_input(key, flags),
        keyboard_input(key, flags | KEYEVENTF_KEYUP),
        keyboard_input(VK_CONTROL, KEYEVENTF_KEYUP),
    ]);
    // Press the held keys again so they still read as held (a released Shift
    // would make the next letters lowercase). After Alt or Win, a dummy key keeps
    // the user's own release from counting as a bare tap, which would open the
    // menu bar or the Start menu.
    for &(vk, flags) in &held {
        inputs.push(keyboard_input(vk, flags));
    }
    if masks_alt_or_win {
        inputs.push(keyboard_input(VK_DUMMY, KEYBD_EVENT_FLAGS(0)));
        inputs.push(keyboard_input(VK_DUMMY, KEYEVENTF_KEYUP));
    }

    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(anyhow!(
            "Failed to send Ctrl keystroke for virtual key {}",
            key.0
        ));
    }

    Ok(())
}

/// The paste was skipped because macOS Accessibility access is off. The text
/// was left on the clipboard instead.
#[cfg(target_os = "macos")]
#[derive(Debug)]
pub struct AccessibilityMissing;

#[cfg(target_os = "macos")]
impl std::fmt::Display for AccessibilityMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Accessibility permission is not granted")
    }
}

#[cfg(target_os = "macos")]
impl std::error::Error for AccessibilityMissing {}

/// The paste was skipped because the app in front runs as administrator, which
/// Windows doesn't let Glimpse type into. The text was left on the clipboard.
#[cfg(target_os = "windows")]
#[derive(Debug)]
pub struct ElevatedTarget;

#[cfg(target_os = "windows")]
impl std::fmt::Display for ElevatedTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The app in front runs as administrator")
    }
}

#[cfg(target_os = "windows")]
impl std::error::Error for ElevatedTarget {}

pub fn paste_text(text: &str) -> Result<()> {
    let mut clipboard = Clipboard::new().map_err(|e| anyhow!("Failed to access clipboard: {e}"))?;

    // Without Accessibility access macOS drops the synthetic Cmd+V without an
    // error, and the clipboard restore below would then lose the text.
    #[cfg(target_os = "macos")]
    if !crate::permissions::check_accessibility_permission() {
        clipboard
            .set_text(text)
            .map_err(|e| anyhow!("Failed to set clipboard: {e}"))?;
        return Err(AccessibilityMissing.into());
    }

    // Windows drops synthetic keystrokes sent to an elevated app without an error.
    #[cfg(target_os = "windows")]
    if crate::platform::windows::elevation::foreground_blocks_input() {
        clipboard
            .set_text(text)
            .map_err(|e| anyhow!("Failed to set clipboard: {e}"))?;
        return Err(ElevatedTarget.into());
    }

    let generation = {
        let mut pending = PASTE_BACKUP.lock();
        if pending.1.is_none() {
            pending.1 = Some(ClipboardBackup::capture(&mut clipboard));
        }
        pending.0 += 1;
        pending.0
    };

    let inserted_text = text.to_string();
    let paste_result =
        set_text_excluding_history(&mut clipboard, inserted_text.clone()).and_then(|()| {
            thread::sleep(Duration::from_millis(10));
            send_shortcut_keystroke(PASTE_KEY)
        });

    thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        let mut pending = PASTE_BACKUP.lock();
        if pending.0 != generation {
            return;
        }
        if let Some(backup) = pending.1.take()
            && let Ok(mut clipboard) = Clipboard::new()
            && should_restore_after_paste(&mut clipboard, &inserted_text)
        {
            backup.restore(&mut clipboard);
        }
    });

    paste_result
}

/// A recent paste hasn't given the clipboard back yet, so its app may still be reading it.
pub(crate) fn paste_settling() -> bool {
    PASTE_BACKUP.lock().1.is_some()
}

// Overlapping pastes, like an action's beside a dictation's, keep the clipboard
// from before the first, and only the last one restores it.
static PASTE_BACKUP: parking_lot::Mutex<(u64, Option<ClipboardBackup>)> =
    parking_lot::Mutex::new((0, None));

pub fn copy_text_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = Clipboard::new().map_err(|e| anyhow!("Failed to access clipboard: {e}"))?;
    set_text_excluding_history(&mut clipboard, text.to_string())
}

fn set_text_excluding_history(clipboard: &mut Clipboard, text: String) -> Result<()> {
    clipboard
        .set()
        .exclude_from_history()
        .text(text)
        .map_err(|e| anyhow!("Failed to set clipboard: {e}"))?;
    Ok(())
}

fn should_restore_after_paste(clipboard: &mut Clipboard, inserted_text: &str) -> bool {
    match clipboard.get_text() {
        Ok(current) => return current == inserted_text || current.is_empty(),
        Err(ClipboardError::ContentNotAvailable) => {}
        Err(_) => return false,
    }

    clipboard
        .get()
        .html()
        .is_err_and(|err| matches!(err, ClipboardError::ContentNotAvailable))
        && clipboard
            .get_image()
            .is_err_and(|err| matches!(err, ClipboardError::ContentNotAvailable))
        && clipboard
            .get()
            .file_list()
            .is_err_and(|err| matches!(err, ClipboardError::ContentNotAvailable))
}

fn copy_selection_via_clipboard(settle: Duration) -> Option<String> {
    let mut clipboard = Clipboard::new().ok()?;
    let backup = ClipboardBackup::capture(&mut clipboard);

    if clipboard.clear().is_err() {
        backup.restore(&mut clipboard);
        return None;
    }
    thread::sleep(Duration::from_millis(5));

    if send_shortcut_keystroke(COPY_KEY).is_err() {
        backup.restore(&mut clipboard);
        return None;
    }
    thread::sleep(settle);

    let text = clipboard.get_text().ok();
    backup.restore(&mut clipboard);

    match text {
        Some(t) if !t.trim().is_empty() => Some(t),
        _ => None,
    }
}

struct ClipboardBackup {
    text: Option<String>,
    html: Option<String>,
    #[cfg(target_os = "macos")]
    image: Option<(String, Vec<u8>)>,
    #[cfg(target_os = "windows")]
    image: Option<ImageData<'static>>,
}

impl ClipboardBackup {
    fn capture(clipboard: &mut Clipboard) -> Self {
        Self {
            text: clipboard.get_text().ok(),
            html: clipboard.get().html().ok(),
            #[cfg(target_os = "macos")]
            image: pasteboard_image(),
            #[cfg(target_os = "windows")]
            image: clipboard.get_image().ok(),
        }
    }

    fn restore(self, clipboard: &mut Clipboard) {
        let ClipboardBackup { text, html, image } = self;

        if let Some(html) = html {
            let alt_text = text.clone();
            if clipboard
                .set()
                .exclude_from_history()
                .html(html, alt_text.clone())
                .is_ok()
            {
                return;
            }

            if let Some(text) = alt_text {
                let _ = set_text_excluding_history(clipboard, text);
                return;
            }
        }

        if let Some(image) = image {
            #[cfg(target_os = "macos")]
            set_pasteboard_image(image);
            #[cfg(target_os = "windows")]
            let _ = clipboard.set_image(image);
            return;
        }

        if let Some(text) = text {
            let _ = set_text_excluding_history(clipboard, text);
        } else {
            let _ = clipboard.clear();
        }
    }
}

// Copies the image as stored, undecoded; asking for TIFF makes macOS convert
// a PNG screenshot first.
#[cfg(target_os = "macos")]
fn pasteboard_image() -> Option<(String, Vec<u8>)> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeTIFF};
    use objc2_foundation::NSArray;

    // Runs on a reused blocking-pool thread, which drains no pool of its own.
    objc2::rc::autoreleasepool(|_| {
        let pasteboard = NSPasteboard::generalPasteboard();
        let types = unsafe { NSArray::from_slice(&[NSPasteboardTypePNG, NSPasteboardTypeTIFF]) };
        let image_type = pasteboard.availableTypeFromArray(&types)?;
        let data = pasteboard.dataForType(&image_type)?;
        Some((image_type.to_string(), data.to_vec()))
    })
}

#[cfg(target_os = "macos")]
fn set_pasteboard_image((image_type, bytes): (String, Vec<u8>)) {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSData, NSString};

    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    pasteboard.setData_forType(
        Some(&NSData::from_vec(bytes)),
        &NSString::from_str(&image_type),
    );
}

// Marks keys Glimpse sends so its own shortcut hook ignores them.
#[cfg(target_os = "windows")]
pub(crate) const GLIMPSE_INPUT_TAG: usize = 0x474C_4D50;

// Releasing a lone Alt or Win opens the menu bar or Start; pressing this no-op
// key first makes it part of a combination. Same trick as PowerToys Keyboard Manager.
#[cfg(target_os = "windows")]
pub(crate) const VK_DUMMY: VIRTUAL_KEY = VIRTUAL_KEY(0xFF);

#[cfg(target_os = "windows")]
pub(crate) fn keyboard_input(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: GLIMPSE_INPUT_TAG,
            },
        },
    }
}
