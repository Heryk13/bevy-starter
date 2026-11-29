use bevy::log::BoxedLayer;
use bevy::log::tracing::Event;
use bevy::log::tracing::span::{Attributes, Id, Record};
use bevy::log::tracing_subscriber::fmt::FormattedFields;
use bevy::log::tracing_subscriber::fmt::format::DefaultFields;
use bevy::log::tracing_subscriber::layer::Context;
use bevy::log::tracing_subscriber::{Layer, Registry};
use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracing_chrome::{ChromeLayer, ChromeLayerBuilder, EventOrSpan, FlushGuard};

use crate::screens::Screen;

// ==== Config =================================================================

// the file the trace is written to, set by `just profile`: the same variable Bevy's own
// `trace_chrome` reads
const TRACE_CHROME_ENV: &str = "TRACE_CHROME";

// set by `just profile` to how many seconds of play the trace records before the game
// closes. The trace grows by tens of MB a second, faster than its file is written, and what
// is not written yet waits in memory: a run of minutes filled the RAM and the disk as the game
// closed. Without it, the trace records from the game's start to its end
const TRACE_SECS_ENV: &str = "TRACE_SECS";

// ==== Plugin =================================================================

/// Records the trace only from the moment a game is entered, for `TRACE_SECS_ENV` seconds,
/// then hides the window and closes the game while the rest of the trace is written. The
/// loading and the menu stay out of it, and the trace stays small enough to write at once.
pub(super) fn plugin(app: &mut App) {
    let Some(secs) = std::env::var(TRACE_SECS_ENV)
        .ok()
        .and_then(|secs| secs.parse().ok())
    else {
        RECORDING.store(true, Ordering::Relaxed);
        return;
    };
    app.insert_resource(TraceLength(Duration::from_secs(secs)));
    app.add_systems(OnEnter(Screen::Gameplay), start_recording);
    app.add_systems(
        Update,
        stop_recording_at_trace_end.run_if(resource_exists::<TraceEnd>),
    );
}

// ==== Chrome Layer ===========================================================

/// Builds the layer that records every span into a Chrome trace, for `main.rs` to hand to
/// `LogPlugin::custom_layer`, and keeps the guard that writes the rest of it out as the app
/// ends. Bevy's `trace_chrome` builds the same layer with every option at its default: this
/// one leaves out the source locations, nearly half of every event's bytes, which Perfetto
/// never shows, and records only while `RECORDING` is set.
pub(crate) fn chrome_layer(app: &mut App) -> Option<BoxedLayer> {
    let mut builder = ChromeLayerBuilder::<Registry>::new()
        .include_locations(false)
        .name_fn(Box::new(name_event_or_span));
    if let Ok(path) = std::env::var(TRACE_CHROME_ENV) {
        builder = builder.file(path);
    }
    let (layer, guard) = builder.build();
    app.insert_resource(ChromeGuard(SyncCell::new(guard)));
    Some(Box::new(Gated(layer)))
}

// ---- gate: the chrome layer, writing only while recording -------------------

// whether the trace records. A static and not a resource, the one exception to state living
// in the world: the layer is built before the world has any, and tracing calls it from every
// thread, outside any system
static RECORDING: AtomicBool = AtomicBool::new(false);

/// The chrome layer behind a gate: hands it entering and leaving a span, and events, only
/// while `RECORDING` is set. Not a per-layer filter, which tracing asks once as a span is
/// made: Bevy makes each system's span once, as the system is built, so a filter turned on
/// later would never record a system. Hands on only the calls `ChromeLayer` implements, the
/// rest are the trait's defaults on both.
struct Gated(ChromeLayer<Registry>);

impl Layer<Registry> for Gated {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, Registry>) {
        self.0.on_new_span(attrs, id, ctx);
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, Registry>) {
        self.0.on_record(id, values, ctx);
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, Registry>) {
        if RECORDING.load(Ordering::Relaxed) {
            self.0.on_event(event, ctx);
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, Registry>) {
        if RECORDING.load(Ordering::Relaxed) {
            self.0.on_enter(id, ctx);
        }
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, Registry>) {
        if RECORDING.load(Ordering::Relaxed) {
            self.0.on_exit(id, ctx);
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, Registry>) {
        self.0.on_close(id, ctx);
    }
}

// ==== Resources ==============================================================

/// Keeps the trace's writer for the app's life: dropped as the app ends, it writes out what
/// is left and closes the file. In a `SyncCell` because the guard is not `Sync`, as Bevy
/// keeps its own.
#[expect(
    dead_code,
    reason = "never read, only kept alive until the app ends and drops it"
)]
#[derive(Resource)]
struct ChromeGuard(SyncCell<FlushGuard>);

/// How long the trace records once a game is entered.
#[derive(Resource)]
struct TraceLength(Duration);

/// When the trace stops recording, in `Time<Real>`: set as a game is entered.
#[derive(Resource)]
struct TraceEnd(Duration);

// ==== Systems ================================================================

/// Starts recording as a game is entered, the first time only: going back to the menu and
/// into a game again keeps the end already set.
fn start_recording(length: Res<TraceLength>, time: Res<Time<Real>>, mut commands: Commands) {
    if RECORDING.swap(true, Ordering::Relaxed) {
        return;
    }
    commands.insert_resource(TraceEnd(time.elapsed() + length.0));
}

/// Stops recording once the trace's end has passed, hides the window and closes the game:
/// what the trace's writer still has to write, it writes with no frozen window on screen.
/// Counts `Time<Real>`, so the pause menu, which freezes the game's clock, does not stretch
/// the trace.
fn stop_recording_at_trace_end(
    end: Res<TraceEnd>,
    time: Res<Time<Real>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    if time.elapsed() < end.0 {
        return;
    }
    RECORDING.store(false, Ordering::Relaxed);
    window.visible = false;
    let path = std::env::var(TRACE_CHROME_ENV)
        .unwrap_or_else(|_| "a trace-*.json in the working folder".into());
    info!("writing the trace to {path}, the game closes once it is written");
    commands.remove_resource::<TraceEnd>();
    commands.write_message(AppExit::Success);
}

// ==== Helpers ================================================================

/// Names an event or a span in the trace as Bevy's own chrome layer does: a span after the
/// fields it was made with, so a system's reads `system: name="..."` and not just `system`.
fn name_event_or_span(event_or_span: &EventOrSpan<'_, '_, Registry>) -> String {
    match event_or_span {
        EventOrSpan::Event(event) => event.metadata().name().into(),
        EventOrSpan::Span(span) => {
            match span.extensions().get::<FormattedFields<DefaultFields>>() {
                Some(fields) => format!("{}: {}", span.metadata().name(), fields.fields.as_str()),
                None => span.metadata().name().into(),
            }
        }
    }
}
