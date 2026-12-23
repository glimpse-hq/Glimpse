#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PauseSession(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaMode {
    Pause,
    Duck(u8),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum MediaSession {
    Pause(PauseSession),
    Duck(PauseSession),
}

static PAUSE: coord::Coordinator<imp::PausedTarget> =
    coord::Coordinator::new(imp::pause_now_playing, imp::resume_target);
static DUCK: duck::Ducker = duck::Ducker::new();

pub(crate) fn engage(mode: MediaMode) -> MediaSession {
    match mode {
        MediaMode::Pause => MediaSession::Pause(PAUSE.pause_if_playing()),
        MediaMode::Duck(percent) => MediaSession::Duck(DUCK.lower(percent)),
    }
}

pub(crate) fn disengage(session: Option<MediaSession>) {
    match session {
        Some(MediaSession::Pause(session)) => PAUSE.resume_if_paused_by_us(session),
        Some(MediaSession::Duck(session)) => DUCK.restore(session),
        None => {}
    }
}

/// Puts back a ducked volume before the app quits.
pub(crate) fn restore_volume_now() {
    DUCK.restore_now();
}

mod coord {
    use super::PauseSession;
    use parking_lot::Mutex;
    use tauri::async_runtime;

    struct MediaState<T> {
        next_session: u64,
        active_session: Option<PauseSession>,
        paused_target: Option<T>,
    }

    pub(super) type CancelFn<'a> = &'a dyn Fn() -> bool;

    pub(super) struct Coordinator<T: Send + 'static> {
        state: Mutex<MediaState<T>>,
        pause_fn: fn() -> Option<T>,
        resume_fn: fn(&T, CancelFn<'_>) -> bool,
    }

    impl<T: Send + 'static> Coordinator<T> {
        pub(super) const fn new(
            pause_fn: fn() -> Option<T>,
            resume_fn: fn(&T, CancelFn<'_>) -> bool,
        ) -> Self {
            Self {
                state: Mutex::new(MediaState {
                    next_session: 0,
                    active_session: None,
                    paused_target: None,
                }),
                pause_fn,
                resume_fn,
            }
        }

        pub(super) fn pause_if_playing(&'static self) -> PauseSession {
            let session = {
                let mut shared = self.state.lock();
                shared.next_session = shared.next_session.wrapping_add(1);
                if shared.next_session == 0 {
                    shared.next_session = 1;
                }
                let session = PauseSession(shared.next_session);
                shared.active_session = Some(session);
                session
            };

            std::mem::drop(async_runtime::spawn_blocking(move || {
                let pause_fn = self.pause_fn;
                let target = pause_fn();
                self.finish_pause(session, target);
            }));

            session
        }

        pub(super) fn resume_if_paused_by_us(&'static self, session: PauseSession) {
            let target = {
                let mut shared = self.state.lock();
                if shared.active_session != Some(session) {
                    return;
                }
                shared.active_session = None;
                shared.paused_target.take()
            };

            if let Some(target) = target {
                std::mem::drop(async_runtime::spawn_blocking(move || {
                    self.resume_or_keep(target);
                }));
            }
        }

        fn finish_pause(&'static self, session: PauseSession, target: Option<T>) {
            let target_to_resume = {
                let mut shared = self.state.lock();
                match (shared.active_session, target) {
                    // Original session still active: store our pause result.
                    (Some(active), Some(t)) if active == session => {
                        shared.paused_target = Some(t);
                        None
                    }
                    // Newer session preempted us: carry late pause forward without overwriting.
                    (Some(_), Some(t)) => {
                        shared.paused_target.get_or_insert(t);
                        None
                    }
                    (Some(_), None) => None,
                    // No active session: resume immediately if we have a target.
                    (None, target) => target,
                }
            };

            if let Some(target) = target_to_resume {
                self.resume_or_keep(target);
            }
        }

        fn resume_or_keep(&'static self, target: T) {
            {
                let mut shared = self.state.lock();
                if shared.active_session.is_some() {
                    shared.paused_target.get_or_insert(target);
                    return;
                }
            }

            let played = (self.resume_fn)(&target, &|| self.state.lock().active_session.is_some());

            if !played {
                let mut shared = self.state.lock();
                if shared.active_session.is_some() {
                    shared.paused_target.get_or_insert(target);
                }
            }
        }
    }
}

mod duck {
    use super::PauseSession;
    use super::imp::{self, Output};
    use parking_lot::{Condvar, Mutex};
    use std::time::{Duration, Instant};

    const FADE_DOWN: Duration = Duration::from_millis(200);
    const FADE_UP: Duration = Duration::from_millis(250);
    const STEP: Duration = Duration::from_millis(10);

    #[derive(Clone, Copy)]
    struct Request {
        session: PauseSession,
        level: f32,
    }

    struct State {
        next_session: u64,
        request: Option<Request>,
        working: bool,
        quitting: bool,
    }

    impl State {
        fn session(&self) -> Option<PauseSession> {
            self.request.map(|request| request.session)
        }
    }

    enum Fade {
        Done,
        Interrupted,
        // The user moved the volume or the device went away, so it is no longer ours to restore.
        Lost,
    }

    struct Ducked {
        output: Output,
        original: f32,
        last_read: f32,
        last_set: f32,
    }

    impl Ducked {
        /// The current volume, or None once someone else has changed it.
        fn read(&mut self) -> Option<f32> {
            let volume = self.output.volume()?;
            // A device can report a step late or rounded, so anything between is ours.
            let low = self.last_read.min(self.last_set) - imp::VOLUME_TOLERANCE;
            let high = self.last_read.max(self.last_set) + imp::VOLUME_TOLERANCE;
            if !(low..=high).contains(&volume) {
                return None;
            }
            self.last_read = volume;
            Some(volume)
        }

        fn set(&mut self, volume: f32) -> bool {
            self.last_set = volume;
            self.output.set_volume(volume)
        }
    }

    /// One worker thread owns the volume from the first fade down until it is restored, so
    /// fades never overlap and a level in the middle of a fade is never taken for the original.
    pub(super) struct Ducker {
        state: Mutex<State>,
        changed: Condvar,
    }

    impl Ducker {
        pub(super) const fn new() -> Self {
            Self {
                state: Mutex::new(State {
                    next_session: 0,
                    request: None,
                    working: false,
                    quitting: false,
                }),
                changed: Condvar::new(),
            }
        }

        pub(super) fn lower(&'static self, percent: u8) -> PauseSession {
            let mut state = self.state.lock();
            state.next_session += 1;
            let session = PauseSession(state.next_session);
            if state.quitting {
                return session;
            }
            state.request = Some(Request {
                session,
                level: f32::from(percent) / 100.0,
            });
            if state.working {
                self.changed.notify_all();
            } else {
                state.working = std::thread::Builder::new()
                    .name("media-volume".to_string())
                    .spawn(move || self.work())
                    .is_ok();
            }
            session
        }

        pub(super) fn restore(&self, session: PauseSession) {
            let mut state = self.state.lock();
            if state.session() == Some(session) {
                state.request = None;
                self.changed.notify_all();
            }
        }

        // Synchronous, for quitting, when a fade would be cut off by the exit.
        pub(super) fn restore_now(&self) {
            let mut state = self.state.lock();
            state.request = None;
            state.quitting = true;
            self.changed.notify_all();
            self.changed
                .wait_while_for(&mut state, |state| state.working, Duration::from_secs(3));
        }

        fn work(&self) {
            let mut ducked: Option<Ducked> = None;
            let mut handled = None;
            loop {
                let request = {
                    let mut state = self.state.lock();
                    loop {
                        match state.request {
                            Some(request) if handled == Some(request.session) => {
                                self.changed.wait(&mut state);
                            }
                            None if ducked.is_none() => {
                                state.working = false;
                                self.changed.notify_all();
                                return;
                            }
                            request => break request,
                        }
                    }
                };

                if let Some(request) = request {
                    handled = Some(request.session);
                    if ducked.is_none() {
                        ducked = self.duckable(request.level);
                    }
                }
                let Some(target) = ducked.as_mut() else {
                    continue;
                };
                let fade = match request {
                    Some(request) => {
                        let level = request.level.min(target.original);
                        self.fade(target, level, FADE_DOWN, Some(request.session))
                    }
                    None => self.fade(target, target.original, FADE_UP, None),
                };
                match fade {
                    Fade::Lost => ducked = None,
                    Fade::Done if request.is_none() => ducked = None,
                    Fade::Done | Fade::Interrupted => {}
                }
            }
        }

        fn duckable(&self, level: f32) -> Option<Ducked> {
            let released = || self.state.lock().request.is_none();
            if !imp::is_playing(&released) || released() {
                return None;
            }
            let output = Output::current()?;
            let original = output.volume()?;
            if level >= original || output.is_muted() {
                return None;
            }
            Some(Ducked {
                output,
                original,
                last_read: original,
                last_set: original,
            })
        }

        fn fade(
            &self,
            ducked: &mut Ducked,
            to: f32,
            duration: Duration,
            session: Option<PauseSession>,
        ) -> Fade {
            let started = Instant::now();
            let Some(from) = ducked.read() else {
                return Fade::Lost;
            };
            let mut next_step = started + STEP;
            loop {
                let quitting = {
                    let mut state = self.state.lock();
                    self.changed.wait_while_until(
                        &mut state,
                        |state| state.session() == session && !state.quitting,
                        next_step,
                    );
                    if state.session() != session {
                        return Fade::Interrupted;
                    }
                    state.quitting
                };
                next_step = Instant::now() + STEP;
                if ducked.read().is_none() {
                    return Fade::Lost;
                }
                let progress = if quitting {
                    1.0
                } else {
                    (started.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0)
                };
                // Both platforms' volume scales already follow loudness, so easing the scale
                // itself sounds even.
                let eased = progress * progress * (3.0 - 2.0 * progress);
                if !ducked.set(from + (to - from) * eased) {
                    return Fade::Lost;
                }
                if progress >= 1.0 {
                    return Fade::Done;
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::coord::CancelFn;
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
        AudioObjectPropertyScope, AudioObjectPropertySelector, AudioObjectSetPropertyData,
        kAudioDevicePropertyMute, kAudioHardwareNoError, kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    };
    use serde::Deserialize;
    use std::process::Command;
    use std::ptr::NonNull;

    const MEDIA_REMOTE_SCRIPT: &str = r#"
ObjC.import('Foundation');

function unwrapString(value) {
    if (value === null || value === undefined) return "";
    try {
        const unwrapped = ObjC.unwrap(value);
        if (unwrapped === null || unwrapped === undefined) return "";
        return String(unwrapped);
    } catch (error) {
        return "";
    }
}

function playbackRate(infoDict) {
    if (!infoDict) return 0;
    const rateObj = infoDict.valueForKey('kMRMediaRemoteNowPlayingInfoPlaybackRate');
    if (!rateObj) return 0;
    try {
        const rate = Number(ObjC.unwrap(rateObj));
        return Number.isFinite(rate) ? rate : 0;
    } catch (error) {
        return 0;
    }
}

function loadMediaRemote() {
    const mediaRemote = $.NSBundle.bundleWithPath('/System/Library/PrivateFrameworks/MediaRemote.framework/');
    if (!mediaRemote) return false;
    const loader = mediaRemote.load;
    if (typeof loader === 'function') {
        if (!loader.call(mediaRemote)) return false;
    } else if (!loader) {
        return false;
    }
    ObjC.bindFunction('MRMediaRemoteSendCommand', ['bool', ['int', 'id']]);
    return true;
}

function nowPlayingIdentity() {
    try {
        const MRNowPlayingRequest = $.NSClassFromString('MRNowPlayingRequest');
        if (!MRNowPlayingRequest) return null;

        const playerPath = MRNowPlayingRequest.localNowPlayingPlayerPath;
        if (!playerPath) return null;
        const client = playerPath.client;
        if (!client) return null;

        const nowPlayingItem = MRNowPlayingRequest.localNowPlayingItem;
        const info = nowPlayingItem ? nowPlayingItem.nowPlayingInfo : null;

        return {
            bundleId: unwrapString(client.bundleIdentifier),
            displayName: unwrapString(client.displayName),
            rate: playbackRate(info)
        };
    } catch (error) {
        return null;
    }
}

function targetMatches(expectedBundleId, expectedName, currentBundleId, currentName) {
    if (expectedBundleId && currentBundleId) return expectedBundleId === currentBundleId;
    if (expectedName && currentName) return expectedName === currentName;
    return false;
}

function run(argv) {
    const action = argv.length > 0 ? String(argv[0]) : "";
    if (action !== "pause" && action !== "playing" && action !== "resume") return "";

    try {
        if (!loadMediaRemote()) return "";

        if (action === "pause" || action === "playing") {
            const identity = nowPlayingIdentity();
            if (!identity || (!identity.bundleId && !identity.displayName) || identity.rate <= 0) {
                return "";
            }

            if (action === "playing") {
                return "playing";
            }

            if (!$.MRMediaRemoteSendCommand(1, $.NSDictionary.alloc.init)) {
                return "";
            }

            return JSON.stringify({
                bundleId: identity.bundleId,
                displayName: identity.displayName
            });
        }

        const expectedBundleId = argv.length > 1 ? String(argv[1]) : "";
        const expectedName = argv.length > 2 ? String(argv[2]) : "";
        const identity = nowPlayingIdentity();

        if (!identity || !targetMatches(expectedBundleId, expectedName, identity.bundleId, identity.displayName)) {
            return "skip";
        }

        $.MRMediaRemoteSendCommand(0, $.NSDictionary.alloc.init);
        return "played";
    } catch (error) {
        return "";
    }
}

"#;

    #[derive(Deserialize)]
    struct PausePayload {
        #[serde(default, rename = "bundleId")]
        bundle_id: String,
        #[serde(default, rename = "displayName")]
        display_name: String,
    }

    pub(crate) struct PausedTarget {
        bundle_id: String,
        display_name: String,
    }

    impl PausedTarget {
        fn from_json(stdout: &str) -> Option<Self> {
            let payload: PausePayload = serde_json::from_str(stdout).ok()?;
            let bundle_id = payload.bundle_id.trim().to_string();
            let display_name = payload.display_name.trim().to_string();
            if bundle_id.is_empty() && display_name.is_empty() {
                return None;
            }

            Some(Self {
                bundle_id,
                display_name,
            })
        }
    }

    // kAudioHardwareServiceDeviceProperty_VirtualMainVolume, the scale the volume keys and
    // Control Center use. objc2-core-audio doesn't bind AudioToolbox's constants.
    const VIRTUAL_MAIN_VOLUME: AudioObjectPropertySelector = u32::from_be_bytes(*b"vmvc");

    // Above the rounding of a device with 16 steps, below one press of a volume key.
    pub(super) const VOLUME_TOLERANCE: f32 = 0.035;

    pub(super) struct Output(AudioObjectID);

    impl Output {
        pub(super) fn current() -> Option<Self> {
            read(
                kAudioObjectSystemObject as AudioObjectID,
                kAudioHardwarePropertyDefaultOutputDevice,
                kAudioObjectPropertyScopeGlobal,
                0,
            )
            .map(Self)
        }

        pub(super) fn volume(&self) -> Option<f32> {
            read(
                self.0,
                VIRTUAL_MAIN_VOLUME,
                kAudioObjectPropertyScopeOutput,
                0.0,
            )
        }

        pub(super) fn is_muted(&self) -> bool {
            read(
                self.0,
                kAudioDevicePropertyMute,
                kAudioObjectPropertyScopeOutput,
                0,
            ) == Some(1u32)
        }

        pub(super) fn set_volume(&self, volume: f32) -> bool {
            let address = address(VIRTUAL_MAIN_VOLUME, kAudioObjectPropertyScopeOutput);
            let status = unsafe {
                AudioObjectSetPropertyData(
                    self.0,
                    NonNull::from(&address),
                    0,
                    std::ptr::null(),
                    size_of::<f32>() as u32,
                    NonNull::from(&volume).cast(),
                )
            };
            status == kAudioHardwareNoError
        }
    }

    fn address(
        selector: AudioObjectPropertySelector,
        scope: AudioObjectPropertyScope,
    ) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: scope,
            mElement: kAudioObjectPropertyElementMain,
        }
    }

    fn read<T: Copy>(
        object: AudioObjectID,
        selector: AudioObjectPropertySelector,
        scope: AudioObjectPropertyScope,
        mut value: T,
    ) -> Option<T> {
        let address = address(selector, scope);
        let mut size = size_of::<T>() as u32;
        let status = unsafe {
            AudioObjectGetPropertyData(
                object,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
                NonNull::from(&mut value).cast(),
            )
        };
        (status == kAudioHardwareNoError).then_some(value)
    }

    pub(super) fn pause_now_playing() -> Option<PausedTarget> {
        let stdout = run_osascript(MEDIA_REMOTE_SCRIPT, &["pause"], &|| false)?;
        PausedTarget::from_json(&stdout)
    }

    pub(super) fn resume_target(target: &PausedTarget, should_cancel: CancelFn<'_>) -> bool {
        run_osascript(
            MEDIA_REMOTE_SCRIPT,
            &["resume", &target.bundle_id, &target.display_name],
            should_cancel,
        )
        .as_deref()
        .is_some_and(|result| result == "played")
    }

    pub(super) fn is_playing(should_cancel: CancelFn<'_>) -> bool {
        run_osascript(MEDIA_REMOTE_SCRIPT, &["playing"], should_cancel).is_some()
    }

    fn run_osascript(script: &str, args: &[&str], should_cancel: CancelFn<'_>) -> Option<String> {
        use std::io::Read;
        use std::time::{Duration, Instant};

        let mut command = Command::new("osascript");
        command
            .args(["-l", "JavaScript", "-e", script])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        for arg in args {
            command.arg(arg);
        }

        let mut child = command.spawn().ok()?;
        let deadline = Instant::now() + Duration::from_secs(3);

        loop {
            if should_cancel() {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }

            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return None;
                    }

                    let mut stdout = String::new();
                    child.stdout.take()?.read_to_string(&mut stdout).ok()?;
                    let stdout = stdout.trim().to_string();
                    if stdout.is_empty() {
                        return None;
                    }
                    return Some(stdout);
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => {
                    let _ = child.kill();
                    return None;
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::coord::CancelFn;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, CO_MTA_USAGE_COOKIE, CoCreateInstance, CoDecrementMTAUsage, CoIncrementMTAUsage,
    };
    use windows::core::GUID;

    pub(crate) type PausedTarget = String;

    // Below one press of a volume key, which moves it by 0.02.
    pub(super) const VOLUME_TOLERANCE: f32 = 0.015;

    // Fields drop in order, so COM outlives the interface.
    pub(super) struct Output {
        volume: IAudioEndpointVolume,
        _mta_usage: MtaUsage,
    }

    impl Output {
        pub(super) fn current() -> Option<Self> {
            let mta_usage = MtaUsage::new()?;
            let volume = unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)
                    .ok()?;
                device.Activate(CLSCTX_ALL, None).ok()?
            };
            Some(Self {
                volume,
                _mta_usage: mta_usage,
            })
        }

        pub(super) fn volume(&self) -> Option<f32> {
            unsafe { self.volume.GetMasterVolumeLevelScalar().ok() }
        }

        pub(super) fn is_muted(&self) -> bool {
            unsafe { self.volume.GetMute().is_ok_and(|muted| muted.as_bool()) }
        }

        pub(super) fn set_volume(&self, volume: f32) -> bool {
            unsafe {
                self.volume
                    .SetMasterVolumeLevelScalar(volume, std::ptr::null::<GUID>())
                    .is_ok()
            }
        }
    }

    fn with_current_session<T>(
        action: impl FnOnce(&GlobalSystemMediaTransportControlsSession) -> Option<T>,
    ) -> Option<T> {
        let _mta_usage = MtaUsage::new()?;
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()?
            .join()
            .ok()?;
        let session = manager.GetCurrentSession().ok()?;
        action(&session)
    }

    struct MtaUsage(CO_MTA_USAGE_COOKIE);

    impl MtaUsage {
        fn new() -> Option<Self> {
            unsafe { CoIncrementMTAUsage().ok().map(Self) }
        }
    }

    impl Drop for MtaUsage {
        fn drop(&mut self) {
            let _ = unsafe { CoDecrementMTAUsage(self.0) };
        }
    }

    pub(super) fn pause_now_playing() -> Option<String> {
        with_current_session(|session| {
            let playback = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
            if playback != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                return None;
            }

            let app_id = session.SourceAppUserModelId().ok()?.to_string_lossy();
            if session.TryPauseAsync().ok()?.join().ok()? {
                Some(app_id)
            } else {
                None
            }
        })
    }

    pub(super) fn is_playing(_should_cancel: CancelFn<'_>) -> bool {
        with_current_session(|session| {
            let playback = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
            Some(playback == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        })
        .unwrap_or(false)
    }

    pub(super) fn resume_target(expected_app_id: &String, _should_cancel: CancelFn<'_>) -> bool {
        with_current_session(|session| {
            let app_id = match session.SourceAppUserModelId() {
                Ok(value) => value.to_string_lossy(),
                Err(_) => return Some(false),
            };
            if app_id != *expected_app_id {
                return Some(false);
            }

            Some(
                session
                    .TryPlayAsync()
                    .and_then(|operation| operation.join())
                    .unwrap_or(false),
            )
        })
        .unwrap_or(false)
    }
}
