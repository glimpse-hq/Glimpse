//! A made-up recording for `glimpse dev live`: no audio is captured and nothing is saved.

use super::*;
use std::sync::atomic::AtomicU64;

static FEED: AtomicU64 = AtomicU64::new(0);

const TURNS: &[(Option<u32>, &str)] = &[
    (
        None,
        "Thanks for joining. I want to go through the launch list first and then talk about pricing.",
    ),
    (
        Some(1),
        "Sounds good. The Windows build is ready, and the only thing left is the store page. I sent the new screenshots this morning.",
    ),
    (
        None,
        "Great, I saw those. The second one still shows the old settings screen, so we should swap it before it goes out.",
    ),
    (
        Some(2),
        "I can do that today. Do we want the dark version or the light one? Most people seem to use dark, but the light one reads better at small sizes.",
    ),
    (Some(1), "Light, I think."),
    (
        None,
        "Light works for me. Let's also make sure the caption matches what's on screen, because last time it didn't and a few people wrote in about it.",
    ),
];

fn elapsed(minutes: u64) -> SessionClock {
    let mut clock = SessionClock::new();
    clock.started = Instant::now()
        .checked_sub(Duration::from_secs(minutes * 60 + 42))
        .unwrap_or(clock.started);
    clock
}

/// Starts or changes the pretend recording.
pub(crate) fn set(app: &AppHandle<AppRuntime>, scene: &str) -> Result<(), String> {
    let state = app.state::<AppState>();
    let shared = &state.recording().shared;
    let feed = FEED.fetch_add(1, Ordering::SeqCst) + 1;
    let start = |minutes| {
        shared.reset(false);
        shared.live.begin(true, true);
        *shared.sources.lock() = AudioSources {
            microphone: Some("Microphone".into()),
            system_audio: Some(vec!["Zoom".into()]),
        };
        *shared.clock.lock() = Some(Arc::new(elapsed(minutes)));
        *shared.started_at.lock() = Some(Local::now());
        shared
            .microphone_sound
            .store(SOUND_HEARD, Ordering::Relaxed);
        shared.system_sound.store(SOUND_HEARD, Ordering::Relaxed);
        *shared.status.lock() = Status::Recording;
        start_state_emitter(app.clone(), Arc::clone(shared));
    };
    let bookmark = |id: &str, at_ms, label: Option<&str>| {
        shared.bookmarks.lock().push(Bookmark {
            id: id.into(),
            at_ms,
            label: label.map(Into::into),
        });
    };
    let levels = |microphone: f32, system: f32| {
        shared
            .microphone_level
            .store(microphone.to_bits(), Ordering::Relaxed);
        shared
            .system_level
            .store(system.to_bits(), Ordering::Relaxed);
    };
    match scene {
        "empty" => start(0),
        "short" => {
            start(1);
            say_turns(shared, TURNS.len());
            bookmark("one", 15_000, Some("Swap the second screenshot"));
            bookmark("two", 42_000, None);
            levels(0.6, 0.8);
        }
        "long" => {
            start(214);
            say_turns(shared, 1_500);
            bookmark("one", 60_000, Some("Pricing"));
            levels(0.6, 0.8);
        }
        "paused" => {
            if let Some(clock) = shared.clock.lock().as_ref() {
                clock.pause();
            }
            *shared.status.lock() = Status::Paused;
        }
        "silent" => shared.microphone_sound.store(SOUND_NONE, Ordering::Relaxed),
        "catching-up" => shared.live.dev_status(live::LiveStatus::CatchingUp),
        "unavailable" => shared.live.dev_status(live::LiveStatus::Unavailable),
        "stream" => {
            let shared = Arc::clone(shared);
            std::thread::spawn(move || stream(&shared, feed));
        }
        "still" => levels(0.0, 0.0),
        "end" => shared.reset(false),
        other => return Err(format!("Unknown live scene `{other}`.")),
    }
    if matches!(scene, "empty" | "short" | "long") {
        shared.live.dev_status(live::LiveStatus::Live);
    }
    shared.live.publish(true);
    emit_state(app, shared);
    Ok(())
}

fn say_turns(shared: &Shared, count: usize) {
    let mut at = 0;
    for index in 0..count {
        let (voice, text) = TURNS[index % TURNS.len()];
        for sentence in text.split_inclusive(". ") {
            let length = 400 * sentence.split(' ').count() as u64;
            shared
                .live
                .dev_say(voice, at, at + length, sentence.trim(), true);
            at += length;
        }
    }
}

// Speaks the turns again at about 150 words a minute, updating the open window every second
// and the meters every tick, like a real call.
fn stream(shared: &Shared, feed: u64) {
    let mut at = shared.state().elapsed_ms;
    for tick in 0u64.. {
        let (voice, text) = TURNS[(tick / 8) as usize % TURNS.len()];
        let step = tick % 8;
        let words: Vec<&str> = text.split(' ').collect();
        let count = (words.len() * (step as usize + 1)).div_ceil(8);
        let end = at + step * 1_000 + 900;
        shared
            .live
            .dev_say(voice, at, end, &words[..count].join(" "), step == 7);
        if step == 7 {
            at = end + 100;
        }
        shared.live.publish(false);
        for beat in 0..10u64 {
            if FEED.load(Ordering::SeqCst) != feed {
                return;
            }
            let level = 0.55 + 0.4 * ((tick * 10 + beat) as f32 * 0.9).sin();
            let (microphone, system) = if voice.is_none() {
                (level, 0.1)
            } else {
                (0.1, level)
            };
            shared
                .microphone_level
                .store(microphone.to_bits(), Ordering::Relaxed);
            shared
                .system_level
                .store(system.to_bits(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
