//! `glimpse dev …` - drives the screenshot sandbox started by
//! `scripts/screenshots/run.mjs`. Debug builds only, and the app answers only
//! when it was started as the sandbox (see [`super::dev_sandbox`]).

use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Listener, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use super::{client, output, str_flag, wants_help};
use crate::license::DevLicense;
use crate::{AppRuntime, AppState, toast};

const REPLY_EVENT: &str = "dev:reply";
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);
const RESEND_INTERVAL: Duration = Duration::from_millis(250);

fn help() {
    super::print_command_help(
        "Drive the screenshot sandbox. Debug builds only.",
        "glimpse dev <command> [arguments]",
        &[(
            "COMMANDS",
            &[
                ("identifier", "Print this build's app identifier."),
                (
                    "license <state>",
                    "none, trial, trial-last-day, expired, unlocked-1 or unlocked-3.",
                ),
                (
                    "onboarding <action>",
                    "reset, complete, a step, dictated, download-failed, disk-full, setup-failed, faq or close.",
                ),
                (
                    "show <what>",
                    "trial-ended, release-notes [--markdown <text>], toast <id> or nothing.",
                ),
                (
                    "window <label> <action>",
                    "info, show, hide, size <w> <h> or position <x> <y>.",
                ),
                (
                    "live <scene>",
                    "Pretend a recording: empty, short, long, stream, still, paused, silent, catching-up, unavailable or end.",
                ),
                ("live open", "Open the live view on the pretend recording."),
                (
                    "live <input> [arguments]",
                    "click, right-click or hover <label>, drag <x> <y> <dx> <dy>, double-click-at <x> <y>, scroll <dy>, type, compose or commit <text>, or key <name>.",
                ),
                (
                    "live state",
                    "macOS: the live view as AppKit and screen readers see it; press <label> and focus on|off act on it.",
                ),
                (
                    "focus on|off",
                    "macOS: activate the sandbox for active window chrome, then give focus back.",
                ),
                (
                    "wait-idle [--window <label>]",
                    "Wait until fonts, queries, images and animations settle.",
                ),
            ],
        )],
    );
}

pub(crate) fn run(identifier: &str, args: &[String], json: bool) -> Result<()> {
    let Some((command, rest)) = args.split_first() else {
        help();
        return Ok(());
    };
    if wants_help(args) {
        help();
        return Ok(());
    }
    if command == "identifier" {
        println!("{identifier}");
        return Ok(());
    }

    let markdown = str_flag(rest, "--markdown")?;
    let window = str_flag(rest, "--window")?;
    let words = super::positionals(rest, &["--markdown", "--window"]);
    let payload = json!({ "args": words, "markdown": markdown, "window": window });
    let Some(data) =
        client::try_request_data(&format!("dev.{command}"), payload, "dev command failed")?
    else {
        bail!("The sandbox app is not running.");
    };
    if json {
        output::print_json_ok(data);
    } else if !data.is_null() {
        println!("{data}");
    }
    Ok(())
}

pub(crate) fn handle(
    app: &AppHandle<AppRuntime>,
    command: &str,
    args: &Value,
) -> Result<Value, String> {
    if !super::dev_sandbox() {
        return Err("glimpse dev only drives the screenshot sandbox.".to_string());
    }
    let words: Vec<&str> = args
        .get("args")
        .and_then(Value::as_array)
        .map_or_default(|words| words.iter().filter_map(Value::as_str).collect());
    match command {
        "dev.license" => license(app, &words),
        "dev.onboarding" => onboarding(app, &words),
        "dev.show" => show(app, &words, args.get("markdown").and_then(Value::as_str)),
        "dev.window" => window(app, &words),
        "dev.live" => live(app, &words),
        "dev.focus" => match words.first().copied() {
            Some("on") => focus(app, true),
            Some("off") => focus(app, false),
            _ => Err("Use glimpse dev focus on|off.".to_string()),
        },
        "dev.wait-idle" => {
            let label = args
                .get("window")
                .and_then(Value::as_str)
                .unwrap_or(crate::SETTINGS_WINDOW_LABEL);
            ask(app, label, "dev:idle", json!({}))
        }
        other => Err(format!("Unknown command: {other}")),
    }
}

fn license(app: &AppHandle<AppRuntime>, words: &[&str]) -> Result<Value, String> {
    let name = words.first().copied().unwrap_or_default();
    let license = DevLicense::parse(name).ok_or_else(|| {
        format!(
            "Unknown license state `{name}`. Use one of: {}.",
            DevLicense::NAMES.join(", ")
        )
    })?;
    crate::license::set_dev_license(Some(license), false);
    license_changed(app)?;
    Ok(json!({ "license": name }))
}

fn license_changed(app: &AppHandle<AppRuntime>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let license_state = crate::license::get_license_state(&state.settings_store)?;
    crate::note_license_state(app, &state, &license_state);
    let _ = app.emit("license:changed", &license_state);
    refetch(app);
    Ok(())
}

// Every query refetches, so screens pick up state that has no event of its own.
fn refetch(app: &AppHandle<AppRuntime>) {
    let _ = app.emit("dev:refetch", ());
}

fn onboarding(app: &AppHandle<AppRuntime>, words: &[&str]) -> Result<Value, String> {
    let action = words.first().copied().unwrap_or_default();
    let state = app.state::<AppState>();
    match action {
        "reset" => crate::core::settings::reset_onboarding(app, &state)?,
        "complete" => {
            let mut settings = state.current_settings_unmasked();
            settings.onboarding_completed = true;
            let next = state
                .persist_settings(settings)
                .map_err(|err| err.to_string())?;
            state.emit_settings_changed(app, &next);
        }
        _ => {
            ask(
                app,
                crate::SETTINGS_WINDOW_LABEL,
                "dev:onboarding",
                json!({ "action": action }),
            )?;
        }
    }
    Ok(json!({ "onboarding": action }))
}

fn show(
    app: &AppHandle<AppRuntime>,
    words: &[&str],
    markdown: Option<&str>,
) -> Result<Value, String> {
    let what = words.first().copied().unwrap_or_default();
    match what {
        "trial-ended" => {
            crate::license::set_dev_license(Some(DevLicense::None), true);
            license_changed(app)?;
        }
        "release-notes" => {
            *crate::announcements::DEV_RELEASE_NOTES.lock() =
                Some(markdown.unwrap_or("- Release notes go here.").to_string());
            refetch(app);
        }
        "nothing" => {
            crate::announcements::DEV_RELEASE_NOTES.lock().take();
            crate::license::set_dev_license(None, false);
            crate::voice_prompt::close_all();
            toast::hide(app);
            license_changed(app)?;
        }
        "toast" => show_toast(app, words.get(1).copied().unwrap_or_default())?,
        "pill" => show_pill(app, words.get(1).copied().unwrap_or_default())?,
        "discarded" => {
            let notice = words.get(1).copied().unwrap_or_default();
            let notice = serde_json::from_value(json!(notice))
                .map_err(|_| format!("Unknown discard notice `{notice}`."))?;
            crate::notify_discarded(app, notice);
        }
        other => return Err(format!("Unknown screen `{other}`.")),
    }
    Ok(json!({ "shown": words.join(" ") }))
}

/// Puts the pill in a state without recording; listening plays a synthetic voice for six
/// seconds, and transcript also streams words into the expanded pill.
fn show_pill(app: &AppHandle<AppRuntime>, state: &str) -> Result<(), String> {
    use crate::pill::PillStatus;
    let status = match state {
        "idle" => PillStatus::Idle,
        "listening" | "transcript" => PillStatus::Listening,
        "processing" | "cleanup" => PillStatus::Processing,
        "error" => PillStatus::Error,
        other => return Err(format!("Unknown pill state `{other}`.")),
    };
    let was_idle = app.state::<AppState>().pill().status() == PillStatus::Idle;
    app.state::<AppState>().pill().transition_to(app, status);
    // Like a real recording start, which closes a toast that didn't ask to stay.
    if was_idle && status == PillStatus::Listening {
        crate::native_ui::toast::recording_started();
    }
    if state == "cleanup" {
        crate::pill::emit_pill_mode_with_tone(app, false, "", crate::pill::PILL_TONE_CLEANUP);
    } else if state != "transcript" {
        crate::pill::collapse_expanded_pill(app);
    }
    if state == "transcript" {
        let app = app.clone();
        std::thread::spawn(move || {
            const WORDS: &str = "So the plan for this week is to finish the overlay, test it on \
                Windows, and then write up what we measured before anything ships.";
            let mut shown = String::new();
            for word in WORDS.split(' ') {
                std::thread::sleep(Duration::from_millis(350));
                if app.state::<AppState>().pill().status() != PillStatus::Listening {
                    break;
                }
                shown.push_str(word);
                crate::pill::emit_pill_mode(&app, true, &shown);
                shown.push(' ');
            }
        });
    }
    if status == PillStatus::Listening {
        let app = app.clone();
        std::thread::spawn(move || {
            for frame in 0..150u16 {
                if app.state::<AppState>().pill().status() != PillStatus::Listening {
                    break;
                }
                let t = f32::from(frame) * 0.04;
                let level = (0.55 + 0.45 * (t * 7.0).sin()) * (0.6 + 0.4 * (t * 2.3).sin());
                let bins: Vec<u8> = (0..256u16)
                    .map(|i| {
                        let f = f32::from(i);
                        let ripple = 0.7 + 0.3 * (f * 0.3 + t * 5.0).sin();
                        (level * 255.0 * (-f / 40.0).exp() * ripple).clamp(0.0, 255.0) as u8
                    })
                    .collect();
                crate::native_ui::pill::set_spectrum(&bins);
                std::thread::sleep(Duration::from_millis(40));
            }
        });
    }
    Ok(())
}

fn show_toast(app: &AppHandle<AppRuntime>, id: &str) -> Result<(), String> {
    if id == "milestone" {
        toast::show_word_milestone(app, 9_999, 10_000);
        return Ok(());
    }
    if id == "ask" {
        crate::voice_prompt::open(
            app,
            "Claude Code",
            "Should the summary go at the top of the note or the bottom?",
            Vec::new(),
        )?;
        return Ok(());
    }
    if id == "titled" {
        toast::emit_toast(
            app,
            toast::Payload {
                toast_type: "warning".to_string(),
                title: Some("Summarize".to_string()),
                message: "The script stopped after 30 seconds.".to_string(),
                auto_dismiss: Some(false),
                ..Default::default()
            },
        );
        return Ok(());
    }
    if id == "update" {
        let (major_minor, patch) = env!("CARGO_PKG_VERSION")
            .rsplit_once('.')
            .ok_or("Unexpected app version.")?;
        let next = format!("{major_minor}.{}", patch.parse::<u32>().unwrap_or(0) + 1);
        crate::update_checker::show_update_toast(app, &next);
        return Ok(());
    }
    let key = match id {
        "no-words" => "native.toast.no_words",
        "disk-full" => "native.toast.dictation_disk_full",
        other => return Err(format!("Unknown toast `{other}`.")),
    };
    toast::emit_toast(
        app,
        toast::Payload {
            toast_type: "warning".to_string(),
            message: toast::native(app, key),
            auto_dismiss: Some(false),
            ..Default::default()
        },
    );
    Ok(())
}

// Input stays inside the app, never through the system's event queue.
fn live(app: &AppHandle<AppRuntime>, words: &[&str]) -> Result<Value, String> {
    use crate::native_ui::live as view;
    use crate::native_ui::window::WindowEvent;
    let [word, rest @ ..] = words else {
        return Err("Usage: glimpse dev live <scene|open|input>".to_string());
    };
    let text = rest.join(" ");
    let send = |events| view::dev_input(events).map_err(|err| format!("{err:#}"));
    let place = |label: &str| {
        view::dev_find(label)
            .map(|(x, y)| (f64::from(x), f64::from(y)))
            .ok_or_else(|| format!("The live view shows no `{label}`."))
    };
    // Pointed at, pressed and let go of `(dx, dy)` further.
    let drag = |(x, y): (f64, f64), (dx, dy): (f64, f64), clicks| {
        let mut events = vec![
            WindowEvent::MouseMoved { x, y },
            WindowEvent::MouseDown {
                x,
                y,
                clicks,
                shift: false,
            },
        ];
        if (dx, dy) != (0.0, 0.0) {
            // AppKit starts resizing with the second move.
            let (x, y) = (x + dx / 2.0, y + dy / 2.0);
            events.push(WindowEvent::MouseMoved { x, y });
            let (x, y) = (x + dx / 2.0, y + dy / 2.0);
            events.push(WindowEvent::MouseMoved { x, y });
        }
        let (x, y) = (x + dx, y + dy);
        events.push(WindowEvent::MouseUp { x, y });
        send(events)
    };
    let numbers = |words: &[&str]| -> Result<(f64, f64), String> {
        match words {
            [a, b] => a.parse().ok().zip(b.parse().ok()),
            _ => None,
        }
        .ok_or_else(|| "Expected two numbers.".to_string())
    };
    match *word {
        "open" => tauri::async_runtime::block_on(crate::recording::live_window::open_live_view(
            app.clone(),
            1.0,
            false,
            None,
        ))?,
        "click" => drag(place(&text)?, (0.0, 0.0), 1)?,
        "double-click-at" => drag(numbers(rest)?, (0.0, 0.0), 2)?,
        "drag" => {
            let [x, y, dx, dy] = rest else {
                return Err("Usage: glimpse dev live drag <x> <y> <dx> <dy>".to_string());
            };
            drag(numbers(&[x, y])?, numbers(&[dx, dy])?, 1)?;
        }
        "right-click" => {
            let (x, y) = place(&text)?;
            send(vec![WindowEvent::RightClick { x, y }])?;
        }
        "hover" => {
            let (x, y) = place(&text)?;
            send(vec![WindowEvent::MouseMoved { x, y }])?;
        }
        "scroll" => {
            let dy = text.parse().map_err(|_| "Expected a number.".to_string())?;
            send(vec![
                WindowEvent::MouseMoved { x: 100.0, y: 200.0 },
                WindowEvent::Scroll { dy, smooth: true },
            ])?;
        }
        "type" => send(vec![WindowEvent::Text(text, None)])?,
        "compose" => {
            let end = text.encode_utf16().count();
            send(vec![WindowEvent::Composing(text, end..end)])?;
        }
        "focus" => send(vec![WindowEvent::Focus(text == "on")])?,
        "commit" => send(vec![WindowEvent::Text(text, Some(0..0))])?,
        "key" => send(vec![WindowEvent::Key(live_key(&text)?)])?,
        #[cfg(target_os = "macos")]
        "press" | "state" => {
            let window = view::window().ok_or("The live view is not open.")?;
            let press = *word == "press";
            return window
                .dev(move |window| {
                    if press {
                        window.dev_press(&text)?;
                    }
                    window.dev_state()
                })
                .map_err(|err| format!("{err:#}"));
        }
        scene => crate::recording::dev_session::set(app, scene)?,
    }
    Ok(json!({}))
}

fn live_key(name: &str) -> Result<crate::native_ui::window::Key, String> {
    use crate::native_ui::window::{Key, Motion};
    Ok(match name {
        "enter" => Key::Enter,
        "escape" => Key::Escape,
        "tab" => Key::Tab,
        "back-tab" => Key::BackTab,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Move(Motion::Left, false),
        "right" => Key::Move(Motion::Right, false),
        "select-left" => Key::Move(Motion::Left, true),
        "word-left" => Key::Move(Motion::WordLeft, false),
        "start" => Key::Move(Motion::Start, false),
        "end" => Key::Move(Motion::End, false),
        "delete" => Key::Delete(Motion::Left),
        "delete-word" => Key::Delete(Motion::WordLeft),
        "select-all" => Key::SelectAll,
        "copy" => Key::Copy,
        "cut" => Key::Cut,
        "paste" => Key::Paste,
        "undo" => Key::Undo,
        "redo" => Key::Redo,
        other => return Err(format!("Unknown key `{other}`.")),
    })
}

fn window(app: &AppHandle<AppRuntime>, words: &[&str]) -> Result<Value, String> {
    let [label, action, rest @ ..] = words else {
        return Err("Usage: glimpse dev window <label> <action>".to_string());
    };
    let Some(window) = app.get_webview_window(label) else {
        // The pill and toasts draw in the native overlay, which only reports its info.
        return match (*label, *action, crate::native_ui::overlay::info()) {
            ("overlay", "info", Some(info)) => native_window_info(label, info).map(|mut info| {
                info["buttons"] = crate::native_ui::toast::buttons();
                info
            }),
            ("live", "info", _) if let Some(info) = crate::native_ui::live::dev_info() => {
                native_window_info(label, info)
            }
            ("overlay", other, Some(_)) => Err(format!("`overlay` has no webview for `{other}`.")),
            _ => Err(format!("No `{label}` window is open.")),
        };
    };
    let numbers = || -> Result<(f64, f64), String> {
        match rest {
            [a, b] => a
                .parse()
                .and_then(|a| b.parse().map(|b| (a, b)))
                .map_err(|_| "Expected two numbers.".to_string()),
            _ => Err("Expected two numbers.".to_string()),
        }
    };
    let result = match *action {
        "info" => return window_info(&window),
        "show" => show_in_background(&window),
        "hide" => window.hide(),
        "size" => {
            let (width, height) = numbers()?;
            window.set_size(LogicalSize::new(width, height))
        }
        "position" => {
            let (x, y) = numbers()?;
            window.set_position(LogicalPosition::new(x, y))
        }
        other => return Err(format!("Unknown window action `{other}`.")),
    };
    result.map_err(|err| err.to_string())?;
    window_info(&window)
}

// A native window's info, in the shape `window_info` gives webview windows.
fn native_window_info(
    label: &str,
    (id, visible, frame, scale): (i64, bool, tauri::PhysicalRect<i32, u32>, f64),
) -> Result<Value, String> {
    let position = frame.position.to_logical::<f64>(scale);
    let size = frame.size.to_logical::<f64>(scale);
    Ok(json!({
        "label": label,
        "id": id,
        "visible": visible,
        "x": position.x,
        "y": position.y,
        "width": size.width,
        "height": size.height,
        "scale": scale,
    }))
}

/// The README shots want active window chrome, which needs the app active.
/// Only the sandbox activates itself; hiding it afterwards lets macOS hand
/// focus back to whatever was in front before.
fn focus(app: &AppHandle<AppRuntime>, on: bool) -> Result<Value, String> {
    #[cfg(target_os = "macos")]
    {
        use tauri::ActivationPolicy;
        if on {
            app.set_activation_policy(ActivationPolicy::Accessory)
                .map_err(|err| err.to_string())?;
            let window = app
                .get_webview_window(crate::SETTINGS_WINDOW_LABEL)
                .ok_or("No settings window is open.")?;
            window.set_focus().map_err(|err| err.to_string())?;
        } else {
            let hidden = app.hide();
            app.set_activation_policy(ActivationPolicy::Prohibited)
                .map_err(|err| err.to_string())?;
            hidden.map_err(|err| err.to_string())?;
        }
    }
    #[cfg(target_os = "windows")]
    let _ = app;
    Ok(json!({ "focus": on }))
}

fn window_info(window: &WebviewWindow<AppRuntime>) -> Result<Value, String> {
    let scale = window.scale_factor().map_err(|err| err.to_string())?;
    let position = window
        .outer_position()
        .map_err(|err| err.to_string())?
        .to_logical::<f64>(scale);
    let size = window
        .outer_size()
        .map_err(|err| err.to_string())?
        .to_logical::<f64>(scale);
    Ok(json!({
        "label": window.label(),
        "id": native_id(window)?,
        "visible": window.is_visible().unwrap_or(false),
        "x": position.x,
        "y": position.y,
        "width": size.width,
        "height": size.height,
        "scale": scale,
    }))
}

/// The CGWindowID on macOS (for `screencapture -l`), the HWND on Windows.
fn native_id(window: &WebviewWindow<AppRuntime>) -> Result<i64, String> {
    #[cfg(target_os = "macos")]
    {
        let ns_window = window.ns_window().map_err(|err| err.to_string())? as usize;
        let (sender, receiver) = std::sync::mpsc::channel();
        window
            .run_on_main_thread(move || {
                // SAFETY: Tauri's NSWindow pointer, used on the main thread while the window lives.
                let ns_window = unsafe { &*(ns_window as *const objc2::runtime::AnyObject) };
                let number: isize = unsafe { objc2::msg_send![ns_window, windowNumber] };
                let _ = sender.send(number as i64);
            })
            .map_err(|err| err.to_string())?;
        receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|err| err.to_string())
    }
    #[cfg(target_os = "windows")]
    {
        let hwnd = window.hwnd().map_err(|err| err.to_string())?;
        Ok(hwnd.0 as i64)
    }
}

/// Right of the rightmost display, at its top, in physical pixels. Anchored by the left edge,
/// so a window that resizes stays parked. Windows needs no parking.
pub(crate) fn parked_position(app: &AppHandle<AppRuntime>) -> tauri::Result<(i32, i32)> {
    // macOS can't capture a window that is entirely off screen.
    const VISIBLE_WIDTH: f64 = 40.0;
    Ok(app
        .available_monitors()?
        .iter()
        .map(|monitor| {
            let inset = (VISIBLE_WIDTH * monitor.scale_factor()) as i32;
            let (position, size) = (monitor.position(), monitor.size());
            (position.x + size.width as i32 - inset, position.y + inset)
        })
        .max_by_key(|(x, _)| *x)
        .unwrap_or_default())
}

/// Shows a window without activating the app or raising the window. On macOS
/// it goes behind every other window with all but a sliver right of the
/// displays, and its webview keeps rendering there; on Windows it goes to the
/// bottom of the z-order.
pub(crate) fn show_in_background(window: &WebviewWindow<AppRuntime>) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let (x, y) = parked_position(window.app_handle())?;
        window.set_position(tauri::PhysicalPosition::new(x, y))?;
        let ns_window = window.ns_window()? as usize;
        window.run_on_main_thread(move || {
            // SAFETY: Tauri's NSWindow pointer, used on the main thread while the window lives.
            let ns_window = unsafe { &*(ns_window as *const objc2::runtime::AnyObject) };
            // Panels float above other apps; level 0 is NSNormalWindowLevel.
            let no_sender: Option<&objc2::runtime::AnyObject> = None;
            unsafe {
                let _: () = objc2::msg_send![ns_window, setLevel: 0isize];
                let _: () = objc2::msg_send![ns_window, orderBack: no_sender];
            }
        })?;
        // WebKit stops painting a covered window; this private switch keeps it painting.
        window.with_webview(|webview| {
            // SAFETY: wry's WKWebView, on the main thread.
            let view = unsafe { &*(webview.inner() as *const objc2::runtime::AnyObject) };
            let selector = objc2::sel!(_setWindowOcclusionDetectionEnabled:);
            let supported: bool = unsafe { objc2::msg_send![view, respondsToSelector: selector] };
            if supported {
                let _: () =
                    unsafe { objc2::msg_send![view, _setWindowOcclusionDetectionEnabled: false] };
            }
        })?;
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_BOTTOM, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
            ShowWindow,
        };
        let hwnd = HWND(window.hwnd()?.0);
        // SAFETY: a live HWND owned by this process.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        // tao's own show is a no-op now, but it records the window as visible.
        window.show()?;
        // SAFETY: as above.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    Ok(())
}

/// Sends `event` to a window's dev hooks (`src/shared/hooks/devSandbox.ts`) and waits for the
/// reply. Resent until answered, since a window that is still loading has no
/// listener yet; the hooks handle each token once.
fn ask(
    app: &AppHandle<AppRuntime>,
    label: &str,
    event: &str,
    mut payload: Value,
) -> Result<Value, String> {
    let token = uuid::Uuid::new_v4().to_string();
    payload["token"] = json!(token);
    let (sender, receiver) = std::sync::mpsc::channel::<Value>();
    let listener = app.listen_any(REPLY_EVENT, move |event| {
        if let Ok(reply) = serde_json::from_str::<Value>(event.payload())
            && reply.get("token").and_then(Value::as_str) == Some(token.as_str())
        {
            let _ = sender.send(reply);
        }
    });
    let deadline = Instant::now() + REPLY_TIMEOUT;
    let reply = loop {
        if app.get_webview_window(label).is_some() {
            let _ = app.emit_to(label, event, &payload);
        }
        if let Ok(reply) = receiver.recv_timeout(RESEND_INTERVAL) {
            break Ok(reply);
        }
        if Instant::now() >= deadline {
            break Err(format!("The `{label}` window didn't answer {event}."));
        }
    };
    app.unlisten(listener);
    let reply = reply?;
    match reply.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_string()),
        None => Ok(reply),
    }
}
