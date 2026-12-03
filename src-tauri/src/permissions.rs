//! macOS permission checking for microphone, accessibility, and input monitoring access.

#[cfg(target_os = "macos")]
mod macos {
    use std::process::Command;
    use std::sync::LazyLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightPostEventAccess() -> bool;
    }

    pub const POST_EVENTS_CHECK_ARG: &str = "--check-post-events";

    pub fn post_events_allowed() -> bool {
        unsafe { CGPreflightPostEventAccess() }
    }

    // From 27.3, Choose Apps leaves Glimpse trusted but unable to send keys or
    // watch for shortcuts.
    static TRUST_IS_PARTIAL: LazyLock<bool> = LazyLock::new(|| {
        let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        (version.majorVersion, version.minorVersion) >= (27, 3)
    });
    static POST_ALLOWED: LazyLock<AtomicBool> =
        LazyLock::new(|| AtomicBool::new(post_events_allowed()));
    static CHECKED: AtomicBool = AtomicBool::new(false);
    // When the last check started. Held while a check runs.
    static LAST_PROBE: parking_lot::Mutex<Option<Instant>> = parking_lot::Mutex::new(None);
    const PROBE_INTERVAL: Duration = Duration::from_secs(1);

    /// Whether Glimpse is in the Accessibility list, which is enough to read
    /// the frontmost app and window even when it can't send keys.
    pub fn is_trusted() -> bool {
        unsafe { AXIsProcessTrusted() != 0 }
    }

    /// Whether Glimpse can watch for shortcuts and paste into any app. Cheap:
    /// on 27.3 it reads the last check, and rechecks until one succeeds after
    /// trust turns on.
    pub fn check_accessibility_permission() -> bool {
        let trusted = is_trusted();
        if !*TRUST_IS_PARTIAL {
            return trusted;
        }
        if !trusted {
            CHECKED.store(false, Ordering::Release);
            POST_ALLOWED.store(false, Ordering::Release);
            return false;
        }
        if !CHECKED.load(Ordering::Acquire) {
            refresh_accessibility();
        }
        POST_ALLOWED.load(Ordering::Acquire)
    }

    /// Same as `check_accessibility_permission`, but waits for a check from
    /// the last second.
    pub fn current_accessibility() -> bool {
        if *TRUST_IS_PARTIAL && is_trusted() {
            probe();
        }
        check_accessibility_permission()
    }

    /// Rechecks full access in the background, at most once a second.
    pub fn refresh_accessibility() {
        if !*TRUST_IS_PARTIAL || !is_trusted() {
            return;
        }
        let due = LAST_PROBE
            .try_lock()
            .is_some_and(|last| last.is_none_or(|at| at.elapsed() >= PROBE_INTERVAL));
        if due {
            let _ = std::thread::Builder::new()
                .name("accessibility-probe".to_string())
                .spawn(probe);
        }
    }

    // Core Graphics keeps its first answer for the life of the process, so a
    // fresh process reads the current grant. Callers waiting on a running
    // check share its answer.
    fn probe() {
        let mut last = LAST_PROBE.lock();
        if last.is_some_and(|at| at.elapsed() < PROBE_INTERVAL) {
            return;
        }
        *last = Some(Instant::now());
        let code = std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg(POST_EVENTS_CHECK_ARG).status())
            .ok()
            .and_then(|status| status.code());
        if let Some(code @ (0 | 1)) = code {
            POST_ALLOWED.store(code == 0, Ordering::Release);
            CHECKED.store(true, Ordering::Release);
        }
    }

    static ACCESSIBILITY_WATCH: AtomicBool = AtomicBool::new(false);

    /// Polls until accessibility is granted, then runs `on_granted` once.
    /// Does nothing while a watch is already running.
    pub fn watch_accessibility_grant(on_granted: impl FnOnce() + Send + 'static) {
        if ACCESSIBILITY_WATCH.swap(true, Ordering::AcqRel) {
            return;
        }

        let spawned = std::thread::Builder::new()
            .name("accessibility-watch".to_string())
            .spawn(move || {
                while !check_accessibility_permission() {
                    std::thread::sleep(Duration::from_secs(1));
                }
                ACCESSIBILITY_WATCH.store(false, Ordering::Release);
                on_granted();
            });
        if spawned.is_err() {
            ACCESSIBILITY_WATCH.store(false, Ordering::Release);
        }
    }

    /// Opens the Accessibility pane with a guide beside it. Main thread only.
    pub fn open_accessibility_settings(
        strings: &crate::native_i18n::MenuStrings,
    ) -> Result<(), String> {
        use std::ffi::{CString, c_char};
        unsafe extern "C" {
            fn glimpse_show_accessibility_guide(
                strings: *const *const c_char,
                has_access: extern "C" fn() -> bool,
            );
        }
        extern "C" fn has_access() -> bool {
            refresh_accessibility();
            check_accessibility_permission()
        }
        let strings = [
            "native.permission.accessibility_drag",
            "native.permission.guide_title",
            "native.permission.remove_app",
            "native.permission.add_app",
            "native.permission.every_warning",
            "native.permission.password",
            "native.permission.warnings_note",
            "native.permission.learn_more",
        ]
        .map(|key| CString::new(strings.get(key)).map_err(|err| err.to_string()))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
        let pointers: Vec<*const c_char> = strings.iter().map(|s| s.as_ptr()).collect();
        unsafe { glimpse_show_accessibility_guide(pointers.as_ptr(), has_access) };
        Ok(())
    }

    /// Open System Settings to the sound input devices.
    pub fn open_sound_settings() -> Result<(), String> {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.sound?input")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open System Settings: {e}"))
    }

    /// Open System Settings to the Microphone privacy pane.
    pub fn open_microphone_settings() -> Result<(), String> {
        let result = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            .spawn();

        match result {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to open System Settings: {}", e)),
        }
    }

    /// Check if microphone permission is granted. Preflights TCC over XPC, which can block.
    pub fn check_microphone_permission() -> bool {
        tauri::async_runtime::block_on(async {
            tauri_plugin_macos_permissions::check_microphone_permission().await
        })
    }

    static MICROPHONE_GRANTED: AtomicBool = AtomicBool::new(false);
    static MICROPHONE_CHECKED: AtomicBool = AtomicBool::new(false);

    pub fn check_microphone_permission_cached() -> bool {
        if MICROPHONE_GRANTED.load(Ordering::Relaxed) {
            return true;
        }

        let granted = check_microphone_permission();
        if granted {
            MICROPHONE_GRANTED.store(true, Ordering::Relaxed);
        }
        MICROPHONE_CHECKED.store(true, Ordering::Relaxed);
        granted
    }

    /// Re-queries TCC and updates the cache, so a revoked grant is picked up.
    pub fn refresh_microphone_permission() -> bool {
        let granted = check_microphone_permission();
        MICROPHONE_GRANTED.store(granted, Ordering::Relaxed);
        MICROPHONE_CHECKED.store(true, Ordering::Relaxed);
        granted
    }

    /// The last known grant without querying TCC; None before the first check.
    pub fn microphone_permission_known() -> Option<bool> {
        if MICROPHONE_GRANTED.load(Ordering::Relaxed) {
            Some(true)
        } else {
            MICROPHONE_CHECKED.load(Ordering::Relaxed).then_some(false)
        }
    }

    static REFRESH_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

    /// Refreshes off the caller's thread, for hot paths that must not block.
    pub fn refresh_microphone_permission_detached() {
        if REFRESH_IN_FLIGHT.swap(true, Ordering::Relaxed) {
            return;
        }

        std::thread::spawn(|| {
            let _ = refresh_microphone_permission();
            REFRESH_IN_FLIGHT.store(false, Ordering::Relaxed);
        });
    }

    /// Request microphone permission from macOS.
    pub fn request_microphone_permission() -> Result<(), String> {
        tauri::async_runtime::block_on(async {
            tauri_plugin_macos_permissions::request_microphone_permission().await
        })
    }

    /// Shows macOS's microphone prompt and waits for the answer, or opens the
    /// Microphone pane when macOS won't ask again.
    pub async fn ask_microphone_permission() -> Result<(), String> {
        use objc2::{class, msg_send, runtime::Bool};
        use objc2_foundation::NSString;

        let answered = {
            let media = NSString::from_str("soun");
            let status: isize = unsafe {
                msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*media]
            };
            match status {
                3 => return Ok(()),
                0 => {}
                _ => return open_microphone_settings(),
            }
            let (tx, rx) = tokio::sync::oneshot::channel();
            let tx = std::sync::Mutex::new(Some(tx));
            let done = block2::RcBlock::new(move |_: Bool| {
                if let Some(tx) = tx.lock().ok().and_then(|mut tx| tx.take()) {
                    let _ = tx.send(());
                }
            });
            unsafe {
                let _: () = msg_send![
                    class!(AVCaptureDevice),
                    requestAccessForMediaType: &*media,
                    completionHandler: &*done
                ];
            }
            rx
        };
        let _ = answered.await;
        Ok(())
    }

    /// Open System Settings to the Input Monitoring privacy pane.
    pub fn open_input_monitoring_settings() -> Result<(), String> {
        let result = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
            .spawn();

        match result {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Failed to open System Settings: {}", e)),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod other {
    pub fn check_accessibility_permission() -> bool {
        true
    }

    pub fn current_accessibility() -> bool {
        true
    }

    pub fn is_trusted() -> bool {
        true
    }

    pub fn open_accessibility_settings(
        _strings: &crate::native_i18n::MenuStrings,
    ) -> Result<(), String> {
        Err("Accessibility settings are only available on macOS".to_string())
    }

    pub fn open_microphone_settings() -> Result<(), String> {
        std::process::Command::new("explorer")
            .arg("ms-settings:privacy-microphone")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open Windows Settings: {e}"))
    }

    pub fn open_sound_settings() -> Result<(), String> {
        std::process::Command::new("explorer")
            .arg("ms-settings:sound")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open Windows Settings: {e}"))
    }

    /// Reads the Windows privacy switches (device, all apps, this app) from the registry.
    pub fn check_microphone_permission() -> bool {
        const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

        let app_key = match crate::platform::windows::store::package_family_name() {
            Some(family) => format!(r"{CONSENT}\{family}"),
            None => format!(r"{CONSENT}\NonPackaged"),
        };

        !is_denied(CONSENT, true) && !is_denied(CONSENT, false) && !is_denied(&app_key, false)
    }

    // A missing key or value is the Windows default, which allows access.
    // hklm_only=false reads HKCU and falls back to HKLM.
    fn is_denied(subkey: &str, hklm_only: bool) -> bool {
        use windows::Win32::Foundation::ERROR_SUCCESS;
        use windows::Win32::UI::Shell::SHRegGetUSValueW;
        use windows::core::HSTRING;

        let mut buffer = [0u16; 16];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        let err = unsafe {
            SHRegGetUSValueW(
                &HSTRING::from(subkey),
                &HSTRING::from("Value"),
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size as *mut u32),
                hklm_only,
                None,
                0,
            )
        };
        if err != ERROR_SUCCESS {
            return false;
        }
        let len = (size as usize / 2).min(buffer.len());
        String::from_utf16_lossy(&buffer[..len]).trim_end_matches('\0') == "Deny"
    }

    pub async fn ask_microphone_permission() -> Result<(), String> {
        if check_microphone_permission() {
            return Ok(());
        }
        open_microphone_settings()
    }

    pub fn open_input_monitoring_settings() -> Result<(), String> {
        Err("Input Monitoring settings are only available on macOS".to_string())
    }
}

#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(not(target_os = "macos"))]
pub use other::*;
