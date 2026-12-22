//! `glimpse dev live` input as AppKit events, made in this process and handed to the panel, so
//! they take the way real ones do without the system's event queue or the cursor.

use super::{Window, mtm};
use crate::native_ui::window::{Key, Motion, WindowEvent};
use anyhow::Context;
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSTextInputClient, NSView,
};
use objc2_foundation::{NSArray, NSPoint, NSRange, NSRect, NSSize, NSString};
use serde_json::{Value, json};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

static HELD: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct CGEvent {
    _opaque: [u8; 0],
}

// SAFETY: the type AppKit declares for a CGEventRef.
unsafe impl RefEncode for CGEvent {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateScrollWheelEvent2(
        source: *const AnyObject,
        units: u32,
        wheels: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *mut CGEvent;
    fn CFRelease(object: *const std::ffi::c_void);
}

fn chord(key: Key) -> (&'static str, u16, Flags) {
    let arrow = Flags::Function | Flags::NumericPad;
    match key {
        Key::Move(motion, extend) => {
            let (text, code, flags) = match motion {
                Motion::Left => ("\u{f702}", 123, arrow),
                Motion::Right => ("\u{f703}", 124, arrow),
                Motion::WordLeft => ("\u{f702}", 123, arrow | Flags::Option),
                Motion::WordRight => ("\u{f703}", 124, arrow | Flags::Option),
                Motion::Start => ("\u{f702}", 123, arrow | Flags::Command),
                Motion::End => ("\u{f703}", 124, arrow | Flags::Command),
            };
            let shift = if extend { Flags::Shift } else { Flags::empty() };
            (text, code, flags | shift)
        }
        Key::Delete(Motion::WordLeft) => ("\u{7f}", 51, Flags::Option),
        Key::Delete(Motion::Start) => ("\u{7f}", 51, Flags::Command),
        Key::Delete(Motion::Left) => ("\u{7f}", 51, Flags::empty()),
        Key::Delete(_) => ("\u{f728}", 117, Flags::Function),
        Key::SelectAll => ("a", 0, Flags::Command),
        Key::Copy => ("c", 8, Flags::Command),
        Key::Cut => ("x", 7, Flags::Command),
        Key::Paste => ("v", 9, Flags::Command),
        Key::Undo => ("z", 6, Flags::Command),
        Key::Redo => ("z", 6, Flags::Command | Flags::Shift),
        Key::Up => ("\u{f700}", 126, arrow),
        Key::Down => ("\u{f701}", 125, arrow),
        Key::Enter => ("\r", 36, Flags::empty()),
        Key::Escape => ("\u{1b}", 53, Flags::empty()),
        Key::Tab => ("\t", 48, Flags::empty()),
        Key::BackTab => ("\u{19}", 48, Flags::Shift),
    }
}

impl Window {
    fn dev_view(&self) -> anyhow::Result<Retained<NSView>> {
        self.panel.get(mtm()).contentView().context("no view")
    }

    fn mouse(
        &self,
        kind: NSEventType,
        (x, y): (f64, f64),
        clicks: u8,
    ) -> anyhow::Result<Retained<NSEvent>> {
        let panel = self.panel.get(mtm());
        let at = NSPoint::new(x, panel.frame().size.height - y);
        let none: Option<&AnyObject> = None;
        // SAFETY: AppKit's constructor, with the argument types it declares.
        let event: Option<Retained<NSEvent>> = unsafe {
            msg_send![
                objc2::class!(NSEvent),
                mouseEventWithType: kind,
                location: at,
                modifierFlags: Flags::empty(),
                timestamp: 0.0f64,
                windowNumber: panel.windowNumber(),
                context: none,
                eventNumber: 0isize,
                clickCount: isize::from(clicks),
                pressure: 1.0f32
            ]
        };
        event.context("no mouse event")
    }

    // Dragging and resizing read what follows a press from the queue themselves.
    fn post_mouse(&self, kind: NSEventType, at: (f64, f64), clicks: u8) -> anyhow::Result<()> {
        let event = self.mouse(kind, at, clicks)?;
        NSApplication::sharedApplication(mtm()).postEvent_atStart(&event, false);
        Ok(())
    }

    fn press_key(&self, text: &str, code: u16, flags: Flags) -> anyhow::Result<()> {
        let panel = self.panel.get(mtm());
        let text = NSString::from_str(text);
        let none: Option<&AnyObject> = None;
        // SAFETY: AppKit's constructor, with the argument types it declares.
        let event: Option<Retained<NSEvent>> = unsafe {
            msg_send![
                objc2::class!(NSEvent),
                keyEventWithType: NSEventType::KeyDown,
                location: NSPoint::ZERO,
                modifierFlags: flags,
                timestamp: 0.0f64,
                windowNumber: panel.windowNumber(),
                context: none,
                characters: &*text,
                charactersIgnoringModifiers: &*text,
                isARepeat: false,
                keyCode: code
            ]
        };
        let event = event.context("no key event")?;
        // NSApplication asks the key window for its shortcuts first.
        if !(flags.contains(Flags::Command) && panel.performKeyEquivalent(&event)) {
            panel.sendEvent(&event);
        }
        Ok(())
    }

    pub fn dev_input(&self, event: WindowEvent) -> anyhow::Result<()> {
        let view = self.dev_view()?;
        match event {
            WindowEvent::MouseMoved { x, y } if HELD.load(Ordering::Relaxed) => {
                self.post_mouse(NSEventType::LeftMouseDragged, (x, y), 1)?;
            }
            // A tracking area hands these straight to the view.
            WindowEvent::MouseMoved { x, y } => {
                view.mouseMoved(&*self.mouse(NSEventType::MouseMoved, (x, y), 0)?);
            }
            WindowEvent::MouseDown { x, y, clicks, .. } => {
                HELD.store(true, Ordering::Relaxed);
                self.post_mouse(NSEventType::LeftMouseDown, (x, y), clicks)?;
            }
            WindowEvent::MouseUp { x, y } => {
                HELD.store(false, Ordering::Relaxed);
                self.post_mouse(NSEventType::LeftMouseUp, (x, y), 1)?;
            }
            WindowEvent::RightClick { x, y } => {
                self.post_mouse(NSEventType::RightMouseDown, (x, y), 1)?;
                self.post_mouse(NSEventType::RightMouseUp, (x, y), 1)?;
            }
            WindowEvent::Scroll { dy, smooth } => {
                // SAFETY: a new event, released once AppKit has its own.
                let event: Option<Retained<NSEvent>> = unsafe {
                    let units = u32::from(!smooth);
                    let scroll =
                        CGEventCreateScrollWheelEvent2(std::ptr::null(), units, 1, dy as i32, 0, 0);
                    let event = msg_send![objc2::class!(NSEvent), eventWithCGEvent: scroll];
                    CFRelease(scroll.cast_const().cast());
                    event
                };
                view.scrollWheel(&*event.context("no scroll event")?);
            }
            WindowEvent::Key(key) => {
                let (text, code, flags) = chord(key);
                self.press_key(text, code, flags)?;
            }
            WindowEvent::Text(text, None) => {
                for c in text.chars() {
                    self.press_key(c.encode_utf8(&mut [0; 4]), 0, Flags::empty())?;
                }
            }
            // What an input method calls while composing and when done.
            WindowEvent::Composing(text, selected) => {
                let selected = NSRange::new(selected.start, selected.len());
                let text = NSString::from_str(&text);
                let nowhere = super::NOWHERE;
                // SAFETY: NSTextInputClient's own signature.
                let () = unsafe {
                    msg_send![&*view, setMarkedText: &*text, selectedRange: selected, replacementRange: nowhere]
                };
            }
            WindowEvent::Text(text, Some(range)) => {
                let range = if range.is_empty() {
                    super::NOWHERE
                } else {
                    NSRange::new(range.start, range.len())
                };
                let text = NSString::from_str(&text);
                // SAFETY: NSTextInputClient's own signature.
                let () = unsafe { msg_send![&*view, insertText: &*text, replacementRange: range] };
            }
            other => super::emit(&self.handler, other),
        }
        Ok(())
    }

    /// What AppKit, input methods and screen readers see.
    pub fn dev_state(&self) -> anyhow::Result<Value> {
        let panel = self.panel.get(mtm());
        let view = self.dev_view()?;
        let frame = panel.frame();
        let range = |range: NSRange| {
            (range.location != super::NOWHERE.location)
                .then(|| json!([range.location, range.length]))
        };
        // SAFETY: the content view is ours and an NSTextInputClient.
        let client: &super::View = unsafe { &*Retained::as_ptr(&view).cast() };
        // SAFETY: a null range pointer is allowed.
        let (text, caret) = unsafe {
            let all = NSRange::new(0, 10_000);
            (
                client.attributedSubstringForProposedRange_actualRange(all, std::ptr::null_mut()),
                client.firstRectForCharacterRange_actualRange(all, std::ptr::null_mut()),
            )
        };
        let (min, max) = (panel.minSize(), panel.maxSize());
        Ok(json!({
            "visible": panel.isVisible(),
            "level": panel.level(),
            "key": panel.isKeyWindow(),
            "frame": [frame.origin.x, frame.origin.y, frame.size.width, frame.size.height],
            "limits": [min.width, min.height, max.width],
            "resizable": panel.styleMask().contains(objc2_app_kit::NSWindowStyleMask::Resizable),
            "text": text.map(|text| text.string().to_string()),
            "selected": range(client.selectedRange()),
            "marked": range(client.markedRange()),
            "caret": [caret.origin.x - frame.origin.x, caret.origin.y - frame.origin.y],
            "tree": nodes(&view).iter().map(|node| describe(node)).collect::<Vec<_>>(),
        }))
    }

    /// Presses the control screen readers know as `label`.
    pub fn dev_press(&self, label: &str) -> anyhow::Result<()> {
        let nodes = nodes(&*self.dev_view()?);
        let node = nodes
            .iter()
            .rev()
            .find(|node| string(node, sel!(accessibilityTitle)).as_deref() == Some(label))
            .with_context(|| format!("no `{label}` for screen readers"))?;
        // SAFETY: AccessKit's nodes implement NSAccessibility.
        let pressed: bool = unsafe { msg_send![&**node, accessibilityPerformPress] };
        anyhow::ensure!(pressed, "`{label}` can't be pressed");
        Ok(())
    }
}

fn nodes(parent: &AnyObject) -> Vec<Retained<AnyObject>> {
    // SAFETY: NSAccessibility's own signature.
    let children: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![parent, accessibilityChildren] };
    children
        .iter()
        .flat_map(|children| children.iter())
        .flat_map(|child| {
            let below = nodes(&child);
            std::iter::once(child).chain(below)
        })
        .collect()
}

fn string(node: &AnyObject, attribute: objc2::runtime::Sel) -> Option<String> {
    // SAFETY: an NSAccessibility getter that takes nothing and returns an object.
    let value: *mut AnyObject = unsafe { msg_send![node, performSelector: attribute] };
    // SAFETY: autoreleased, so alive until the event loop turns.
    let value = unsafe { NonNull::new(value)?.as_ref() };
    // SAFETY: every object has a description.
    let text: Retained<NSString> = unsafe { msg_send![value, description] };
    Some(text.to_string())
}

fn describe(node: &AnyObject) -> Value {
    // SAFETY: NSAccessibility getters.
    let (enabled, focused, frame): (bool, bool, NSRect) = unsafe {
        (
            msg_send![node, isAccessibilityEnabled],
            msg_send![node, isAccessibilityFocused],
            msg_send![node, accessibilityFrame],
        )
    };
    let NSSize { width, height } = frame.size;
    json!({
        "role": string(node, sel!(accessibilityRole)),
        "title": string(node, sel!(accessibilityTitle)),
        "value": string(node, sel!(accessibilityValue)),
        "enabled": enabled,
        "focused": focused,
        "frame": [frame.origin.x, frame.origin.y, width, height],
    })
}
