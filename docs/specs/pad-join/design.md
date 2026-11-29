# Joining the split screen from a gamepad

**Status:** built, 2026-11-29. Not tried yet with real gamepads.

## What it does

In gameplay, a gamepad that nobody plays with yet presses **X** (`GamepadButton::South`: ✕ on
PlayStation, A on Xbox), and a dialog asks what it will play:

- **Control Player 1**, while Player 1 has no gamepad (it is on the keyboard);
- **Add Player 2**, while the split screen has room (`MAX_LOCAL_PLAYERS`);
- **Cancel**, always.

So the first gamepad sees both choices. If it takes Player 1, the second gamepad sees only Add
Player 2. A gamepad that already has a player opens nothing, and when no choice is left, X opens
nothing either. **Select** on a gamepad that has a player gives it back, so it is unclaimed again.

In the menus, every gamepad moves through the buttons, as it does today.

## Why

Today every gamepad plays Player 1 from the moment it is plugged in (`Controls` reads every pad
`Without<GuestPad>`, `src/input.rs`). So the first button a second player tries (Start, or ○)
pauses the game, and the way to join (Select) shows nowhere on screen.

## Decisions

1. **A gamepad in gameplay is in one of three states, and two markers tell them apart:**
   `UnclaimedPad` (new, in `src/input.rs` next to `GuestPad`), `GuestPad` (today's), and neither
   for Player 1's. Player 1 gets no marker of its own: "a pad with no marker plays Player 1" is
   already what the menus and a game without a split screen rely on, so `Controls` only gains one
   more `Without<UnclaimedPad>`. Deleting the split screen deletes both markers, and the pads
   play Player 1 again as they do now.
2. **Unclaimed is a gameplay thing only.** Entering `Screen::Gameplay` marks every gamepad
   `UnclaimedPad`, and so does an observer on `Add<Gamepad>` (with `run_if(in_state(Screen::Gameplay))`)
   for a pad plugged in during it. Leaving gameplay takes both markers off, which extends today's
   `give_back_every_pad`. The pause menu and the overlays stay reachable from any gamepad:
   `ui/navigation.rs` reads every `Gamepad` directly, not through `Controls`.
3. **What that costs, accepted:** an unclaimed pad cannot pause (Start and ○ go through
   `Controls`), and that is the bug this fixes. A player alone with one gamepad presses X and
   picks Control Player 1 once per game.
4. **X opens the dialog.** `South` does nothing in gameplay today: only `press_focused_by_pad`
   (`ui/navigation.rs`) reads it, to press the focused button. Inside the dialog that same system
   already presses the focused choice, so the dialog needs no gamepad code of its own. It opens
   only in `Pause::Off` and only while no `Dialog` is open, so there is one question at a time.
5. **The choices come from a pure function** `pad_choices(first_has_pad, players) -> Vec<...>`,
   tested at the bottom of `split_screen.rs`. With no choice left, no dialog spawns.
6. **The dialog is its own bundle in `split_screen.rs`,** built the way `notice` is in
   `multiplayer.rs`: `floating_root(DIALOG_Z_INDEX)`, `Dialog`, `ClosesOnEsc`,
   `card(DIALOG_WIDTH_PX)`, `ui::button`. `ui::dialog()` asks Yes or No only, and with one user
   the bundle stays inside its feature (CONTRIBUTING, Splitting files). Each choice button carries
   a component naming what it does *and the pad that asked*, and one observer reads it off
   `activate.entity` (CONTRIBUTING, Bevy patterns). Cancel is `CloseDialog` alone.
   - Known corner: any gamepad's d-pad and X move and press the dialog's buttons, since
     navigation reads them all. The choice still goes to the pad that asked, because the button
     names it.
   - An unclaimed pad's ○ does not close the dialog (it is the pause action, through
     `Controls`). Cancel and the keyboard's Esc do.
7. **Select stops joining and only gives back.** A guest's pad leaves as today (its body
   despawns) and becomes `UnclaimedPad`. Player 1's pad becomes `UnclaimedPad` too, and Player 1
   is back on the keyboard alone. `JOIN_PAD_BUTTON` then names something it no longer does, so it
   is renamed in the step that changes it.
8. **The dialog does not pause the game:** in a split screen the other player keeps playing.
   It carries `ClosesOnEsc`, so `hold_cursor` frees the cursor while it is open.
9. **Text:** four keys in every `assets/locales/<code>/main.ftl`: `split-screen-question`,
   `split-screen-take-first-player`, `split-screen-add-player`, `split-screen-cancel`. "Add
   Player 2" is written out, since `MAX_LOCAL_PLAYERS` is 2. The day it grows, the number comes
   through `Translations::text_with`.

## Implementation order

One commit per step. Each step leaves the game playable.

1. **`feat: ask what a gamepad plays with X`:** X on a pad that is not a guest's opens the
   dialog with Add Player 2 (while there is room) and Cancel. Add runs today's spawn, moved out of
   `take_or_give_back_pads` into a helper of its own (a cut-and-paste move, Claude's). Select no
   longer joins and only takes a guest out. Adds `pad_choices` with the room alone and its tests,
   plus the keys for the question, adding and cancelling. Every other pad still plays Player 1 here.
2. **`feat: leave gamepads unclaimed until they choose`:** `UnclaimedPad`, given and taken
   as in decision 2. `Controls` ignores it. The dialog opens for unclaimed pads only and gains
   Control Player 1. `pad_choices` gains `first_has_pad`, with its tests. Select gives either kind
   of pad back as `UnclaimedPad`. `JOIN_PAD_BUTTON` is renamed. Adds the key for taking Player 1.
3. **`docs: describe joining from a gamepad`:** `README.md` (the Gamepads line: Start pauses
   only from a pad that plays), `docs/template.md` (the `split_screen.rs` line: X, not Select),
   `docs/flow.md` (the line on Start and B, and the dialog that opens over gameplay).

## What changed while building it

- **Step 1 renamed `JOIN_PAD_BUTTON`, not step 2.** Once Select stopped joining, the name was
  already wrong. It became `LEAVE_PAD_BUTTON`, beside a new `ASK_PAD_BUTTON` (X), and
  `take_or_give_back_pads` became `drop_leaving_guests`, beside `drop_guests_without_pad`, and
  `give_back_pads` in step 2, once it gives back the first player's gamepad too.
- **The question is asked in `PreUpdate`, after `InputSystems`, not in `Update`.** X is read
  twice: to ask, and by `press_focused_by_pad` to answer. A sync point in `Update` applies the
  commands of every system that ran before it, so an answer that closed the question could
  read, later in the same frame, as no question open, and the X asked again: Cancel would not
  close it. Asking before `Update` makes the order fixed.
- **Opening the question shows the focus** (`InputFocusVisible`), as a d-pad push does.
  Without it, the first X in the dialog pressed nothing until the d-pad was touched. Decision 4
  said the dialog needs no gamepad code; this one line is the exception.
- **The dialog parts in `ui.rs` keep their `// multiplayer` marker and gain a without line**
  marked `// split screen`: a game without multiplayer gets them back for the split screen, and
  a game without either loses both lines.
- **A gamepad plugged back in loses its old `GuestPad`.** Bevy keeps a gamepad's entity when it
  is unplugged and only takes `Gamepad` off it, so the marker of the guest it played stayed
  behind: `unclaim_new_pad` takes it off as it marks the pad unclaimed.
- **Known corner: an unclaimed pad's left stick does not move the focus in the question,** since
  `ui/navigation.rs` reads the sticks through `Controls`; its d-pad does, and the focus starts on
  the first answer.
