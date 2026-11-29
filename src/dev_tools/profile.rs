use bevy::log::BoxedLayer;
use bevy::log::tracing_subscriber::Registry;
use bevy::log::tracing_subscriber::fmt::FormattedFields;
use bevy::log::tracing_subscriber::fmt::format::DefaultFields;
use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use tracing_chrome::{ChromeLayerBuilder, EventOrSpan, FlushGuard};

// ==== Config =================================================================

// the file the trace is written to, set by `just profile`: the same variable Bevy's own
// `trace_chrome` reads
const TRACE_CHROME_ENV: &str = "TRACE_CHROME";

// ==== Chrome Layer ===========================================================

/// Builds the layer that records every span into a Chrome trace, for `main.rs` to hand to
/// `LogPlugin::custom_layer`, and keeps the guard that writes the rest of it out as the app
/// ends. Bevy's `trace_chrome` builds the same layer with every option at its default: this
/// one leaves out the source locations, nearly half of every event's bytes, which Perfetto
/// never shows.
pub(crate) fn chrome_layer(app: &mut App) -> Option<BoxedLayer> {
    let mut builder = ChromeLayerBuilder::<Registry>::new()
        .include_locations(false)
        .name_fn(Box::new(name_event_or_span));
    if let Ok(path) = std::env::var(TRACE_CHROME_ENV) {
        builder = builder.file(path);
    }
    let (layer, guard) = builder.build();
    app.insert_resource(ChromeGuard(SyncCell::new(guard)));
    Some(Box::new(layer))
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
