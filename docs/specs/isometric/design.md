# Isometric: a fixed camera above, the body facing its walk or its aim

Status: **built** 2026-11-29; `just run` still to try in the game.
Date: 2026-11-29
Bevy: 0.20.0
Roadmap: row 16 of `docs/roadmap/roadmap.md`, from its "as agreed" section; the walls and roofs
that hide the player from above become a row of their own, and the CLI's part stays in row 21
(the user's calls, 2026-11-29).

## Goal

A camera fixed above and behind the player at one angle, in perspective, as *Project Zomboid*'s
view drawn in 3D, or Diablo's and Hades'. WASD walks relative to the screen, W being up on it.
Walking, the body faces where it walks; aiming, with the right mouse button or L2, it faces the
cursor, or where the right stick points on a gamepad, as in *Zomboid*. F5 reaches it after third
person, the save keeps it, and a second player on the split screen sees the game the same way.

## Decided

| Question | Decision |
| --- | --- |
| The camera on the body | It stays the body's child, as `look.rs` spawns it, so it still drops, walks and despawns with the body. Every frame it is placed in the body's space so that in the world it never turns: its local rotation is the body's undone, then the fixed view; its place, the fixed offset turned the same way |
| The angle | `ISOMETRIC_YAW_DEG` across, `ISOMETRIC_TILT_DEG` down, `ISOMETRIC_DISTANCE_M` from the eyes, tuned in play. Bevy's own perspective, no projection of its own |
| Walking | `walk_player` walks where the **view** faces rather than where the body faces: the yaw of the body's rotation times the camera's. In first and third person the camera only tilts, so the two are the same yaw and nothing changes; in isometric it is the fixed yaw, so W is up on the screen. `player.rs` still names no camera |
| The look | A component in `look.rs`, unmarked since it names no camera: `FixedView`, "a camera the look never turns", which `IsometricView` requires. `look_around` and the split screen's guest look leave its camera alone, and `hold_cursor` leaves the cursor on screen while the game runs, so it can aim |
| Facing the walk | While walking and not aiming, the body turns at once to the way it walks, read off its velocity across the ground, so the first player and a guest face alike. Standing still, it keeps the way it last faced |
| Aiming | `aim`, a game action on the Game page: the right mouse button, and L2 on a gamepad (`register_pad`, `GamepadButton::LeftTrigger2`). Held, the body faces the right stick's direction on the screen when the stick is pushed past a dead zone, else the point under the cursor on the level plane through the body's middle (`Camera::viewport_to_world`, then `Ray3d::intersect_plane`). Read only in isometric |
| The split screen | The view is the game's: while the first player's camera is isometric, every guest's is too, placed the same way over its own body. A guest walks by its left stick on the screen, faces its walk, and aims with its own L2 and right stick |
| Leaving it | As `IsometricView` comes off a camera it placed, the camera's rotation goes back to level, so first or third person does not start looking sideways; the body keeps the way it faced |
| Photo mode, the prop editor | As in third person: placed only in `Pause::Off` and only while the camera hangs from the body |
| F5, the save | `CameraView::Isometric`, last in `CAMERA_VIEWS`: first → third → isometric → first |
| Markers | `// camera: isometric` on every line outside `isometric.rs` that names it, as `docs/specs/create-bevy-starter/design.md` set it; the marker joins `CONTRIBUTING.md`'s list, and `isometric`, `Isometric`, `IsometricView` its words |
| Text | One locale key, `action-aim`, in English, Brazilian Portuguese and Japanese |

## Out of scope

- Walls and roofs between the camera and the player (*Zomboid* cuts them away): a new roadmap
  row.
- The CLI's part: unticking "coming soon" and removing the camera by its marker (row 21, in its
  own repository).
- A smooth turn of the body, zoom, turning the camera.

## Structure

- `player.rs`: `walk_player` turned to the view's yaw; `mod isometric; // camera: isometric`.
- `player/look.rs`: `FixedView`, read by `look_around` and `hold_cursor`.
- `player/isometric.rs`: `IsometricView`, the camera placed, the body faced, `aim`.
- `player/camera_switch.rs`: `CameraView::Isometric`.
- `player/split_screen.rs`: the guest's walk on the view, its look leaving a `FixedView` alone,
  and in a `// camera: isometric` block, the view shared with the guests and their aim.

## Tests

- `player.rs`: the walk follows the view's yaw, not the body's.
- `isometric.rs`: the camera stays where it is in the world whatever the body faces; it sits
  above and behind the eyes; walking faces the walk, standing keeps the face; the stick pushed
  up faces away from the camera; a dead-zone push is no aim.
- `camera_switch.rs`: its tests already walk every view in `CAMERA_VIEWS`.

## Implementation order

1. **The walk follows the view** (`refactor:`). Nothing changes in the game.
2. **The isometric camera**, facing the walk: `IsometricView`, `FixedView`, F5, the guests'
   view, the markers.
3. **Aiming**: the right button and L2, the cursor and the right stick, the guests' too.
4. **Docs.** `README.md`, `docs/flow.md`, `docs/template.md`, `CONTRIBUTING.md`'s markers, the
   roadmap's row 16 and its new row for walls and roofs (`main`'s, merged down), this spec's
   status.

## What changed while building it

- **`FixedView` comes off in a system of its own, `free_the_look`**, not as the view comes off:
  a camera spawns with every camera's view on it and the switch keeps one in the same frame, and
  a removal an observer queued then could land after the view went back on, leaving it without
  the look held.
- **`IsometricView` remembers whether it placed the camera.** Levelling the camera as the view
  comes off would otherwise also level a camera just spawned, which loses the saved pitch.
- **`is_cursor_locked` takes `pointing`**, apart from a modal: photo mode's free camera still
  turns with the mouse over an isometric game, so only the running game frees the cursor.
- **The split screen imports `isometric` itself** (`use super::isometric::{self, IsometricView};`),
  so the line naming the file stays one line with its marker, as `rustfmt` would split a longer
  list of names.
- **The markers were tried**: a copy with `isometric.rs` and its marked lines gone, and one with
  only `isometric.rs` among the cameras, each pass clippy and the tests.
- **The CLI's part came along** (the user's call, after the build): `create-bevy-starter` 0.6.0
  offers Isometric among the cameras, with `ISOMETRIC` (`camera: isometric`, its file and its
  words) among the options it removes, and `just check-combos` makes every set of cameras.
