# Profile window: design

**Status**: built 2026-11-30 on `main`.

`just profile` records how long every system takes, into a Chrome trace read at
[ui.perfetto.dev](https://ui.perfetto.dev). In a game made from `3d/player` it froze the
window as the game closed, for minutes, and once filled the RAM and the disk and took the PC
down. This spec makes it record only a few seconds of play, small enough to write at once,
with nothing to install.

It belongs on `main`: every file it names is there (`src/main.rs`, `src/dev_tools/`, the
`justfile`, `README.md`), and every branch below has the same `just profile`.

## What was measured

A 5 second run of `cargo run --features bevy/trace_chrome` in that game, on the station
(2026-11-30):

| What | Measured |
|---|---|
| File | 339 MB for 5.4 s since the game started: about 62 MB a second |
| What fills it | 93 % system spans (`bevy_ecs::system::function_system`): every system, run conditions included (`in_state`, `resource_exists`), opens and closes a span every frame, about 1 270 a frame. `system_commands` are a fifth of them |
| Bytes an event | about 340, nearly half of it `.file` and `.line`, the source path, which Perfetto does not use |
| Wall time | 25 s for 5 s of game, some 17 s of it after the game had stopped |

**Why the window freezes**: `tracing-chrome` sends every event down a channel to one thread
that builds a JSON object for it and writes it. That thread writes some 18 MB a second; the
game makes 62. What it cannot write yet waits in memory, and when the game closes, the
`FlushGuard` Bevy keeps waits for all of it before the process ends: the window stays on
screen, frozen, the whole time. A 20 s run, with the menu and the loading before it, is
over 1.5 GB: minutes of frozen window and gigabytes of RAM.

**Why closing the game after a set time is not enough**: the game tried it first, a
`TRACE_SECS` counted from the start. It closed the game in time, but it records the loading
and the menu too, and closing is when the wait begins. Leaving spans out with `RUST_LOG`
(the query batches, the executor, the transform passes) cut the file, but hid spans worth
reading.

## Decisions

### Record only a window of play, not the whole run

The trace records from the moment the game enters `Screen::Gameplay` for `TRACE_SECS`
seconds (5 by default, some 300 frames, plenty for a frame's cost), then stops, and the game
closes. The loading and the menu are not in it. 5 s at the measured rate, with the
locations left out (below), is some 200 MB, which the writer catches up on in seconds.

Turned down: a shorter `TRACE_SECS` counted from the start. The menu takes as long as the
player stays on it, so no number fits.

### Our own chrome layer, not Bevy's `trace_chrome`

Bevy's `trace_chrome` feature builds its chrome layer itself, with every option at its
default and its `FlushGuard` private: nothing can turn the recording on and off, nor leave
the locations out. So `just profile` turns on `bevy/trace` alone, which makes the spans, and
the game adds its own layer through `LogPlugin::custom_layer`:

- `tracing_chrome::ChromeLayerBuilder`, writing to the file `TRACE_CHROME` names, as Bevy's
  does, with `.include_locations(false)`: some 35 % fewer bytes.
- The same `name_fn` as Bevy's (`bevy_log`'s `lib.rs`), so a system's span is named after the
  system (`system: name="..."`), read from the span's `FormattedFields<DefaultFields>`.
- Its `FlushGuard` kept alive for the app's life in a resource, in a `SyncCell` as Bevy keeps
  its own; dropped as the app ends, which writes out the rest.

A Cargo feature of the game's, `profile = ["dev", "bevy/trace", "dep:tracing-chrome"]`, with
`tracing-chrome` an optional dependency at the version `bevy_log` 0.20 uses (`0.7`), so a
normal build has neither. It turns on `dev` because the layer lives in `dev_tools/`.
`tracing-subscriber`, which the layer needs, comes through `bevy::log::tracing_subscriber`,
no dependency of its own.

### A gate round the layer, not a filter

The obvious way to turn a layer on and off, a per-layer `FilterFn` reading a flag, does not
work for systems: tracing asks a layer's filter once, when a span is made, and Bevy makes
each system's span once, as the system is built, then only enters and leaves it every run.
Made before the recording starts, a system's span would never be recorded.

So the layer is wrapped in one of ours, `Gated<L>`, a `Layer` that hands every call on to
the chrome layer, except `on_enter`, `on_exit` and `on_event`, which it hands on only while a
`static RECORDING: AtomicBool` is set. In `tracing-chrome`'s threaded style, its default,
those three are the only ones that write anything (`on_new_span`, `on_record` and
`on_close` do nothing without `include_args`). A span entered before the recording starts and
left after has an end without a start, which Perfetto draws as best it can; one entered
before it stops has a start without an end. A few in 300 frames.

### Closing: hide the window first

When the window of play is over, `RECORDING` goes off, the primary window's `visible` goes
`false`, a line is logged saying the trace is being written and where, and `AppExit` is
sent. What the writer still has to write is written with no frozen window on screen, and
the terminal says what is happening. `just profile` prints the path once the game is gone,
as now.

### Where it lives: `src/dev_tools/profile.rs`

A dev tool with no key of its own, named after the recipe and the feature that turn it on:
the layer, the gate, the window of play and the closing. `src/main.rs` sets `custom_layer`
behind `#[cfg(feature = "profile")]`, the one line outside it.

### The `justfile` and `README.md`

`just profile secs="5"` runs `cargo run --features profile` and sets `TRACE_CHROME` and
`TRACE_SECS`. The `README.md` says the trace starts once a game is entered and lasts `secs`
seconds, and lists the `profile` feature.

## Implementation order

One commit per step.

1. **Our own chrome layer.** The `profile` feature and the `tracing-chrome` dependency, the
   layer in `custom_layer` with the locations left out and Bevy's span names, its guard
   kept; `just profile` builds with `--features profile`. Recording still runs from start to
   end, as now. *Seen*: a trace that opens in Perfetto as before, about a third smaller.
2. **Record only a window of play.** `Gated` and `RECORDING`, on at `OnEnter(Screen::Gameplay)`,
   off after `TRACE_SECS` of `Time<Real>`; the window hidden before `AppExit`; `TRACE_SECS`
   defaults to 5; `README.md`. *Seen*: the menu and the loading untraced, the window gone at
   once at the end, the trace written in seconds.

## What changed while building it

- `Gated` wraps `ChromeLayer<Registry>` itself, not any `L`: it hands on only the six calls
  `ChromeLayer` implements, and the trait's defaults stand for the rest on both sides.
- The 5 second default is written once, in the `justfile` (`secs="5"`). Run without
  `TRACE_SECS` (`cargo run --features profile`), the trace records from the start to the end,
  as Bevy's does.
