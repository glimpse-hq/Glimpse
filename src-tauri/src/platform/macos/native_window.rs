#[cfg(debug_assertions)]
mod dev;

use crate::native_ui::window::{Handler, Key, Limits, Motion, Regions, TextInput, WindowEvent};
use anyhow::Context;
use dispatch2::MainThreadBound;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBackingStoreType,
    NSColor, NSCursor, NSEvent, NSEventModifierFlags, NSFloatingWindowLevel, NSNormalWindowLevel,
    NSPanel, NSResponder, NSScreen, NSTextInputClient, NSTrackingArea, NSTrackingAreaOptions,
    NSView, NSWindow, NSWindowCollectionBehavior, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSAttributedString, NSNotFound, NSNotificationName, NSObject,
    NSObjectProtocol, NSPoint, NSRange, NSRangePointer, NSRect, NSSize, NSString, NSUInteger,
    ns_string,
};
use parking_lot::Mutex;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize};
use wgpu::rwh;

// NSScrollView's default line scroll, for wheels that report whole lines.
const LINE: f64 = 10.0;

struct PanelIvars {
    takes_keys: bool,
}

define_class!(
    // SAFETY: NSPanel has no subclassing requirements, and Panel has no Drop.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlimpseNativePanel"]
    #[ivars = PanelIvars]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            self.ivars().takes_keys
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

struct ViewIvars {
    handler: Arc<Mutex<Option<Handler>>>,
    /// Only for a sidebar.
    sidebar: Option<Arc<Sidebar>>,
}

#[derive(Default)]
struct Sidebar {
    regions: Mutex<Regions>,
    input: Mutex<Option<TextInput>>,
    dark: AtomicBool,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements, and View has no Drop.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlimpseNativeView"]
    #[ivars = ViewIvars]
    struct View;

    impl View {
        // The click lands on the view instead of only bringing the window forward.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let (x, y) = self.point(event);
            self.set_cursor((x, y));
            self.emit(WindowEvent::MouseMoved { x, y });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let (x, y) = self.point(event);
            self.emit(WindowEvent::MouseMoved { x, y });
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            if self.ivars().sidebar.is_some() {
                NSCursor::arrowCursor().set();
            }
            self.emit(WindowEvent::MouseExited);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let (x, y) = self.point(event);
            let clicks = event.clickCount().clamp(1, 3) as u8;
            let modifiers = event.modifierFlags();
            if let (Some(sidebar), Some(window)) = (&self.ivars().sidebar, self.window()) {
                if modifiers.contains(NSEventModifierFlags::Control) {
                    self.emit(WindowEvent::RightClick { x, y });
                    return;
                }
                let regions = sidebar.regions.lock().clone();
                if regions.drags((x, y)) {
                    if clicks == 2 {
                        self.emit(WindowEvent::DragDoubleClick);
                    } else {
                        // Menus close on any click.
                        self.emit(WindowEvent::MouseDown { x, y, clicks, shift: false });
                        window.performWindowDragWithEvent(event);
                    }
                    return;
                }
                if Regions::any(&regions.keys, (x, y)) {
                    window.makeKeyWindow();
                    window.makeFirstResponder(Some(self));
                }
            }
            self.emit(WindowEvent::MouseDown {
                x,
                y,
                clicks,
                shift: modifiers.contains(NSEventModifierFlags::Shift),
            });
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            let (x, y) = self.point(event);
            self.emit(WindowEvent::RightClick { x, y });
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let (x, y) = self.point(event);
            self.emit(WindowEvent::MouseUp { x, y });
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let dy = event.scrollingDeltaY();
            let smooth = event.hasPreciseScrollingDeltas();
            let dy = if smooth { dy } else { dy * LINE };
            self.emit(WindowEvent::Scroll { dy, smooth });
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            self.ivars().sidebar.is_some()
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.interpretKeyEvents(&NSArray::from_slice(&[event]));
        }

        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            let key = self.shortcut(event);
            if let Some(key) = key {
                self.emit(WindowEvent::Key(key));
            }
            key.is_some()
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn view_did_change_effective_appearance(&self) {
            if let Some(sidebar) = &self.ivars().sidebar {
                sidebar.dark.store(is_dark(self), Ordering::Relaxed);
                self.emit(WindowEvent::Appearance);
            }
        }
    }

    unsafe impl NSObjectProtocol for View {}

    // SAFETY: the methods follow NSTextInputClient's contract for a single line of text.
    unsafe impl NSTextInputClient for View {
        #[unsafe(method(insertText:replacementRange:))]
        unsafe fn insert_text(&self, string: &AnyObject, range: NSRange) {
            let text = plain(string);
            if !text.is_empty() {
                self.emit(WindowEvent::Text(text, utf16_range(range)));
            }
        }

        #[unsafe(method(doCommandBySelector:))]
        unsafe fn do_command_by_selector(&self, selector: Sel) {
            if let Some(key) = key_of(selector) {
                self.emit(WindowEvent::Key(key));
            }
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        unsafe fn set_marked_text(&self, string: &AnyObject, selected: NSRange, _range: NSRange) {
            let selected = selected.location..selected.location + selected.length;
            self.emit(WindowEvent::Composing(plain(string), selected));
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            // Keeps what was composed, as the last click or key did.
            let marked = self.input(|input| {
                let marked = input.marked.clone()?;
                let units: Vec<u16> = input.text.encode_utf16().collect();
                String::from_utf16(units.get(marked)?).ok()
            });
            if let Some(text) = marked.flatten() {
                self.emit(WindowEvent::Text(text, None));
            }
        }

        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            self.input(|input| {
                NSRange::new(input.selection.start, input.selection.len())
            })
            .unwrap_or(NOWHERE)
        }

        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            self.input(|input| input.marked.clone())
                .flatten()
                .map_or(NOWHERE, |m| NSRange::new(m.start, m.len()))
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            self.input(|input| input.marked.is_some()).unwrap_or(false)
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        unsafe fn attributed_substring(
            &self,
            range: NSRange,
            _actual: NSRangePointer,
        ) -> Option<Retained<NSAttributedString>> {
            let text = self.input(|input| {
                let units: Vec<u16> = input.text.encode_utf16().collect();
                let end = range.location.checked_add(range.length)?.min(units.len());
                String::from_utf16(units.get(range.location..end)?).ok()
            });
            text.flatten()
                .map(|text| NSAttributedString::from_nsstring(&NSString::from_str(&text)))
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn valid_attributes(&self) -> Retained<NSArray<NSString>> {
            NSArray::new()
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        unsafe fn first_rect(&self, _range: NSRange, _actual: NSRangePointer) -> NSRect {
            let caret = self.input(|input| input.caret).unwrap_or_default();
            let height = self.bounds().size.height;
            let rect = NSRect::new(
                NSPoint::new(caret.x.into(), height - f64::from(caret.y + caret.h)),
                NSSize::new(caret.w.into(), caret.h.into()),
            );
            let rect = self.convertRect_toView(rect, None);
            self.window().map_or(rect, |w| w.convertRectToScreen(rect))
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index(&self, _point: NSPoint) -> NSUInteger {
            NSNotFound as NSUInteger
        }
    }
);

const NOWHERE: NSRange = NSRange {
    location: NSNotFound as usize,
    length: 0,
};

fn utf16_range(range: NSRange) -> Option<std::ops::Range<usize>> {
    (range.location != NOWHERE.location).then(|| range.location..range.location + range.length)
}

// Input methods send either a string or an attributed one.
fn plain(string: &AnyObject) -> String {
    if let Some(string) = string.downcast_ref::<NSString>() {
        string.to_string()
    } else if let Some(string) = string.downcast_ref::<NSAttributedString>() {
        string.string().to_string()
    } else {
        String::new()
    }
}

fn key_of(command: Sel) -> Option<Key> {
    use Motion::*;
    let name = command.name().to_str().ok()?;
    let (name, extend) = match name.strip_suffix("AndModifySelection:") {
        Some(name) => (name, true),
        None => (name.strip_suffix(':')?, false),
    };
    let motion = match name {
        "moveLeft" | "moveBackward" => Some(Left),
        "moveRight" | "moveForward" => Some(Right),
        "moveWordLeft" | "moveWordBackward" => Some(WordLeft),
        "moveWordRight" | "moveWordForward" => Some(WordRight),
        "moveToBeginningOfLine"
        | "moveToLeftEndOfLine"
        | "moveToBeginningOfParagraph"
        | "moveToBeginningOfDocument" => Some(Start),
        "moveToEndOfLine"
        | "moveToRightEndOfLine"
        | "moveToEndOfParagraph"
        | "moveToEndOfDocument" => Some(End),
        _ => None,
    };
    if let Some(motion) = motion {
        return Some(Key::Move(motion, extend));
    }
    Some(match name {
        "deleteBackward" | "deleteBackwardByDecomposingPreviousCharacter" => Key::Delete(Left),
        "deleteForward" => Key::Delete(Right),
        "deleteWordBackward" => Key::Delete(WordLeft),
        "deleteWordForward" => Key::Delete(WordRight),
        "deleteToBeginningOfLine" | "deleteToBeginningOfParagraph" => Key::Delete(Start),
        "deleteToEndOfLine" | "deleteToEndOfParagraph" => Key::Delete(End),
        "moveUp" => Key::Up,
        "moveDown" => Key::Down,
        "insertNewline" => Key::Enter,
        "cancelOperation" => Key::Escape,
        "insertTab" => Key::Tab,
        "insertBacktab" => Key::BackTab,
        "selectAll" => Key::SelectAll,
        _ => return None,
    })
}

fn is_dark(view: &NSView) -> bool {
    // SAFETY: AppKit's constants.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    view.effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))
        .is_some_and(|name| &*name == dark)
}

impl View {
    fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        handler: Arc<Mutex<Option<Handler>>>,
        sidebar: Option<Arc<Sidebar>>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars { handler, sidebar });
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn point(&self, event: &NSEvent) -> (f64, f64) {
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        (point.x, self.bounds().size.height - point.y)
    }

    fn emit(&self, event: WindowEvent) {
        emit(&self.ivars().handler, event);
    }

    // The editing shortcuts, while a field is being typed in.
    fn shortcut(&self, event: &NSEvent) -> Option<Key> {
        let modifiers = event.modifierFlags();
        if self.input(|_| ()).is_none() || !modifiers.contains(NSEventModifierFlags::Command) {
            return None;
        }
        let letter = event.charactersIgnoringModifiers()?;
        Some(match letter.to_string().to_lowercase().as_str() {
            "a" => Key::SelectAll,
            "c" => Key::Copy,
            "x" => Key::Cut,
            "v" => Key::Paste,
            "z" if modifiers.contains(NSEventModifierFlags::Shift) => Key::Redo,
            "z" => Key::Undo,
            _ => return None,
        })
    }

    fn input<R>(&self, read: impl FnOnce(&TextInput) -> R) -> Option<R> {
        let sidebar = self.ivars().sidebar.as_ref()?;
        sidebar.input.lock().as_ref().map(read)
    }

    // Set by hand, since cursor rectangles only work in a key window.
    fn set_cursor(&self, at: (f64, f64)) {
        let Some(sidebar) = &self.ivars().sidebar else {
            return;
        };
        let regions = sidebar.regions.lock();
        if Regions::any(&regions.text, at) {
            NSCursor::IBeamCursor().set();
        } else if Regions::any(&regions.controls, at) {
            NSCursor::pointingHandCursor().set();
        } else {
            NSCursor::arrowCursor().set();
        }
    }
}

// AppKit only shows its arrows at the edges while the app is in front, unless told otherwise.
fn show_resize_arrows(panel: &NSPanel) {
    let allow = objc2::sel!(_setAllowEdgeResizingCursorsInInactiveApp:);
    if panel.respondsToSelector(allow) {
        // SAFETY: takes a BOOL.
        let () = unsafe { msg_send![panel, _setAllowEdgeResizingCursorsInInactiveApp: true] };
    }
}

// macOS ignores cursors set by an app that isn't in front, as when the sidebar floats over a
// call. There's no public way to ask for it.
fn allow_background_cursor() {
    type Connection = unsafe extern "C" fn() -> i32;
    type SetProperty = unsafe extern "C" fn(i32, i32, *const NSString, *const AnyObject) -> i32;
    // SAFETY: the signatures WebKit and Chromium use. A missing symbol leaves the arrow.
    unsafe {
        let connection = libc::dlsym(libc::RTLD_DEFAULT, c"_CGSDefaultConnection".as_ptr());
        let set = libc::dlsym(libc::RTLD_DEFAULT, c"CGSSetConnectionProperty".as_ptr());
        if connection.is_null() || set.is_null() {
            return;
        }
        let connection = std::mem::transmute::<*mut c_void, Connection>(connection)();
        let set = std::mem::transmute::<*mut c_void, SetProperty>(set);
        let on = objc2_foundation::NSNumber::new_bool(true);
        let on: &AnyObject = &on;
        set(
            connection,
            connection,
            ns_string!("SetsCursorInBackground"),
            on,
        );
    }
}

fn emit(handler: &Mutex<Option<Handler>>, event: WindowEvent) {
    let handler = handler.lock().clone();
    if let Some(handler) = handler {
        handler(event);
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    // AppKit points, bottom-left origin.
    frame: NSRect,
    scale: f64,
    // Tao's physical coordinates flip y around the primary screen's height.
    #[cfg(debug_assertions)]
    primary_height: f64,
}

impl Geometry {
    fn of(window: &NSWindow, _mtm: MainThreadMarker) -> Self {
        Self {
            frame: window.frame(),
            scale: window.backingScaleFactor(),
            #[cfg(debug_assertions)]
            primary_height: primary_height(_mtm),
        }
    }
}

pub struct Window {
    panel: MainThreadBound<Retained<Panel>>,
    view: usize,
    id: i64,
    geometry: Arc<Mutex<Geometry>>,
    handler: Arc<Mutex<Option<Handler>>>,
    sidebar: Option<Arc<Sidebar>>,
}

fn mtm() -> MainThreadMarker {
    MainThreadMarker::new().expect("native windows change on the main thread")
}

// AppKit puts the mouse on a screen's top row at the screen's maxY.
fn contains(rect: NSRect, point: NSPoint) -> bool {
    point.x >= rect.origin.x
        && point.x < rect.origin.x + rect.size.width
        && point.y > rect.origin.y
        && point.y <= rect.origin.y + rect.size.height
}

/// Runs `on_change` on the main thread whenever displays are added, removed or rescaled.
pub fn on_screens_changed(on_change: impl Fn() + Send + Sync + 'static) {
    let block =
        block2::RcBlock::new(move |_: NonNull<objc2_foundation::NSNotification>| on_change());
    let center = objc2_foundation::NSNotificationCenter::defaultCenter();
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(objc2_app_kit::NSApplicationDidChangeScreenParametersNotification),
            None,
            Some(&objc2_foundation::NSOperationQueue::mainQueue()),
            &block,
        )
    };
    // Observes for as long as the app runs.
    std::mem::forget(observer);
}

/// The Reduce Motion accessibility setting.
pub fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |screen| screen.frame().size.height)
}

fn set_limits(panel: &NSPanel, limits: Limits) {
    let mut style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    style.set(NSWindowStyleMask::Resizable, limits.resizable);
    panel.setStyleMask(style);
    panel.setMinSize(NSSize::new(limits.min.0, limits.min.1));
    panel.setMaxSize(NSSize::new(limits.max_width, f64::from(f32::MAX)));
}

type EventOf = fn(&NSWindow) -> Option<WindowEvent>;

// Keeps `geometry` right and tells the handler while the user moves and resizes the window.
fn follow(panel: &Panel, geometry: Arc<Mutex<Geometry>>, handler: Arc<Mutex<Option<Handler>>>) {
    use objc2_app_kit as kit;
    // SAFETY: AppKit's constants.
    let names: [(&'static NSNotificationName, EventOf); 7] = unsafe {
        [
            (kit::NSWindowDidMoveNotification, |_| None),
            (kit::NSWindowDidResizeNotification, |window| {
                Some(if window.inLiveResize() {
                    WindowEvent::Resizing
                } else {
                    WindowEvent::Resized
                })
            }),
            (kit::NSWindowDidChangeScreenNotification, |_| {
                Some(WindowEvent::Resized)
            }),
            (kit::NSWindowDidChangeBackingPropertiesNotification, |_| {
                Some(WindowEvent::Resized)
            }),
            (kit::NSWindowDidChangeOcclusionStateNotification, |window| {
                let visible = window
                    .occlusionState()
                    .contains(NSWindowOcclusionState::Visible);
                Some(WindowEvent::Visible(visible))
            }),
            (kit::NSWindowDidBecomeKeyNotification, |_| {
                Some(WindowEvent::Focus(true))
            }),
            (kit::NSWindowDidResignKeyNotification, |_| {
                Some(WindowEvent::Focus(false))
            }),
        ]
    };
    for (name, event) in names {
        let (geometry, handler) = (geometry.clone(), handler.clone());
        let block = block2::RcBlock::new(move |note: NonNull<objc2_foundation::NSNotification>| {
            // SAFETY: AppKit passes a valid notification, on the main thread.
            let window = unsafe { note.as_ref() }
                .object()
                .and_then(|o| o.downcast::<NSWindow>().ok());
            if let (Some(window), Some(mtm)) = (window, MainThreadMarker::new()) {
                *geometry.lock() = Geometry::of(&window, mtm);
                if let Some(event) = event(&window) {
                    emit(&handler, event);
                }
            }
        });
        // The window is never closed, so its observers stay for as long as the app runs.
        std::mem::forget(unsafe {
            objc2_foundation::NSNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(Some(name), Some(panel), None, &block)
        });
    }
}

impl Window {
    pub fn new(size: (f64, f64), limits: Option<Limits>) -> anyhow::Result<Self> {
        let mtm = MainThreadMarker::new().context("native windows are made on the main thread")?;
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(size.0, size.1));
        let takes_keys = limits.is_some();
        if limits.is_some() {
            allow_background_cursor();
        }
        // The sandbox runs while someone types in another app.
        #[cfg(debug_assertions)]
        let takes_keys = takes_keys && !crate::integrations::dev_sandbox();
        let this = Panel::alloc(mtm).set_ivars(PanelIvars { takes_keys });
        let panel: Retained<Panel> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        if limits.is_some() {
            show_resize_arrows(&panel);
        }
        // SAFETY: the panel is kept in `Window` and never closed.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        panel.setHidesOnDeactivate(false);
        panel.setFloatingPanel(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        // Clicks pass through an overlay until `set_interactive`.
        panel.setIgnoresMouseEvents(limits.is_none());
        let sidebar = limits.map(|limits| {
            panel.setHasShadow(true);
            set_limits(&panel, limits);
            Arc::new(Sidebar::default())
        });

        let handler = Arc::new(Mutex::new(None));
        let view = View::new(mtm, frame, handler.clone(), sidebar.clone());
        view.setWantsLayer(true);
        {
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    NSTrackingAreaOptions::MouseEnteredAndExited
                        | NSTrackingAreaOptions::MouseMoved
                        | NSTrackingAreaOptions::ActiveAlways
                        | NSTrackingAreaOptions::InVisibleRect,
                    Some(&view),
                    None,
                )
            };
            view.addTrackingArea(&area);
        }
        panel.setContentView(Some(&view));

        let geometry = Arc::new(Mutex::new(Geometry::of(&panel, mtm)));
        if let Some(sidebar) = &sidebar {
            sidebar.dark.store(is_dark(&view), Ordering::Relaxed);
            follow(&panel, geometry.clone(), handler.clone());
        }
        Ok(Self {
            view: Retained::as_ptr(&view) as usize,
            id: panel.windowNumber() as i64,
            geometry,
            panel: MainThreadBound::new(panel, mtm),
            handler,
            sidebar,
        })
    }

    pub fn place(
        &self,
        (x, y): (i32, i32),
        scale: f64,
        (width, height): (f64, f64),
    ) -> anyhow::Result<()> {
        let mtm = mtm();
        let top = primary_height(mtm) - f64::from(y) / scale;
        let frame = NSRect::new(
            NSPoint::new(f64::from(x) / scale, top - height),
            NSSize::new(width, height),
        );
        self.set_frame(mtm, frame, scale);
        Ok(())
    }

    pub fn set_height(&self, height: f64, limits: Limits) -> anyhow::Result<()> {
        let mtm = mtm();
        let panel = self.panel.get(mtm);
        set_limits(panel, limits);
        let mut frame = panel.frame();
        frame.origin.y += frame.size.height - height;
        frame.size.height = height;
        self.set_frame(mtm, frame, panel.backingScaleFactor());
        emit(&self.handler, WindowEvent::Resized);
        Ok(())
    }

    pub fn set_on_top(&self, on: bool) -> anyhow::Result<()> {
        let level = if on {
            NSFloatingWindowLevel
        } else {
            NSNormalWindowLevel
        };
        let panel = self.panel.get(mtm());
        // A floating panel goes back to the floating level by itself.
        panel.setFloatingPanel(on);
        panel.setLevel(level);
        Ok(())
    }

    pub fn set_regions(&self, regions: Regions) {
        if let Some(sidebar) = &self.sidebar {
            *sidebar.regions.lock() = regions;
        }
    }

    /// True when the system has to be told with `text_input_moved`.
    pub fn set_text_input(&self, input: Option<TextInput>) -> bool {
        let Some(sidebar) = &self.sidebar else {
            return false;
        };
        let mut shared = sidebar.input.lock();
        let moved = *shared != input;
        *shared = input;
        moved
    }

    pub fn text_input_moved(&self) -> anyhow::Result<()> {
        let view = self.panel.get(mtm()).contentView();
        if let Some(context) = view.and_then(|view| view.inputContext()) {
            if self
                .sidebar
                .as_ref()
                .is_some_and(|s| s.input.lock().is_none())
            {
                context.discardMarkedText();
            }
            context.invalidateCharacterCoordinates();
        }
        Ok(())
    }

    pub fn surface_made(&self) {
        if self.sidebar.is_none() {
            return;
        }
        let layer = self.panel.get(mtm()).contentView().and_then(|v| {
            // SAFETY: a layer-backed view's layer.
            let layer: Option<Retained<AnyObject>> = unsafe { msg_send![&*v, layer] };
            layer
        });
        let Some(layer) = layer else { return };
        // SAFETY: CALayer's properties. The frame drawn for the old size stays put at the top
        // left while the window is dragged larger, where it would stretch otherwise.
        unsafe {
            let layers: Option<Retained<NSArray<AnyObject>>> = msg_send![&*layer, sublayers];
            for sublayer in layers.iter().flat_map(|layers| layers.iter()) {
                let _: () = msg_send![&*sublayer, setContentsGravity: ns_string!("topLeft")];
            }
        }
    }

    pub fn refresh_shadow(&self) -> anyhow::Result<()> {
        self.panel.get(mtm()).invalidateShadow();
        Ok(())
    }

    pub fn system_dark(&self) -> bool {
        self.sidebar
            .as_ref()
            .is_some_and(|s| s.dark.load(Ordering::Relaxed))
    }

    fn set_frame(&self, mtm: MainThreadMarker, frame: NSRect, scale: f64) {
        self.panel.get(mtm).setFrame_display(frame, false);
        *self.geometry.lock() = Geometry {
            frame,
            scale,
            #[cfg(debug_assertions)]
            primary_height: primary_height(mtm),
        };
    }

    pub fn place_bottom_center(&self, bottom_margin: f64) -> anyhow::Result<()> {
        let mtm = mtm();
        let target = NSEvent::mouseLocation();
        let screens = NSScreen::screens(mtm);
        let screen = screens
            .iter()
            .find(|screen| contains(screen.frame(), target))
            .or_else(|| screens.firstObject())
            .context("no screens")?;
        let area = screen.frame();
        let size = self.geometry.lock().frame.size;
        let origin = NSPoint::new(
            (area.origin.x + (area.size.width - size.width) / 2.0).round(),
            area.origin.y + bottom_margin,
        );
        self.set_frame(mtm, NSRect::new(origin, size), screen.backingScaleFactor());
        Ok(())
    }

    pub fn show(&self) -> anyhow::Result<()> {
        self.panel.get(mtm()).orderFrontRegardless();
        Ok(())
    }

    /// Takes clicks when true; lets them through to what's below when false.
    pub fn set_interactive(&self, on: bool) -> anyhow::Result<()> {
        self.panel.get(mtm()).setIgnoresMouseEvents(!on);
        Ok(())
    }

    /// The cursor in points from the window's top-left corner.
    pub fn cursor_point(&self) -> Option<(f64, f64)> {
        let frame = self.geometry.lock().frame;
        let mouse = NSEvent::mouseLocation();
        Some((
            mouse.x - frame.origin.x,
            frame.origin.y + frame.size.height - mouse.y,
        ))
    }

    pub fn hide(&self) -> anyhow::Result<()> {
        self.panel.get(mtm()).orderOut(None);
        Ok(())
    }

    pub fn metrics(&self) -> (u32, u32, f64) {
        let Geometry { frame, scale, .. } = *self.geometry.lock();
        (
            (frame.size.width * scale).round() as u32,
            (frame.size.height * scale).round() as u32,
            scale,
        )
    }

    pub fn native_id(&self) -> i64 {
        self.id
    }

    #[cfg(debug_assertions)]
    pub fn frame_physical(&self) -> PhysicalRect<i32, u32> {
        let Geometry {
            frame,
            scale,
            primary_height,
        } = *self.geometry.lock();
        let top = primary_height - (frame.origin.y + frame.size.height);
        PhysicalRect {
            position: PhysicalPosition::new(
                (frame.origin.x * scale).round() as i32,
                (top * scale).round() as i32,
            ),
            size: PhysicalSize::new(
                (frame.size.width * scale).round() as u32,
                (frame.size.height * scale).round() as u32,
            ),
        }
    }

    pub fn set_handler(&self, handler: Handler) {
        *self.handler.lock() = Some(handler);
    }

    pub fn raw_window_handle(&self) -> rwh::RawWindowHandle {
        let view = NonNull::new(self.view as *mut c_void).expect("the content view exists");
        rwh::RawWindowHandle::AppKit(rwh::AppKitWindowHandle::new(view))
    }
}
