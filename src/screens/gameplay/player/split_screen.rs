use avian3d::prelude::LinearVelocity;
use bevy::camera::Viewport;
use bevy::input::InputSystems;
use bevy::input_focus::InputFocusVisible;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy::window::PrimaryWindow;

use super::isometric::{self, IsometricView}; // camera: isometric
use super::look::{EYE_OFFSET_M, FixedView, look_delta_px, turn_view};
use super::{Player, capsule_body, view_yaw, walk_velocity};
use crate::input::{GuestPad, UnclaimedPad};
use crate::screens::gameplay::playroom::{PLAYROOM_CAMERA_ORDER, PlayroomCamera, PlayroomView};
use crate::screens::{Pause, Screen};
use crate::ui::{self, ButtonKind};

// ==== Config =================================================================

// ---- players on one PC ------------------------------------------------------
// two: with three or four views the level went dark in all of them on the first try
// (2026-11-24), lit by the sky alone, as if the sun's shadows covered everything; the layouts
// for three and four (`views_of`) are ready for the day that is found
const MAX_LOCAL_PLAYERS: usize = 2;
// the button a gamepad asks what it plays with: no action of the game takes it, and in the
// question it already presses the focused answer (`ui/navigation.rs`)
const ASK_PAD_BUTTON: GamepadButton = GamepadButton::South;
// the button a gamepad gives back the player it plays with: one no action of the game takes
const LEAVE_PAD_BUTTON: GamepadButton = GamepadButton::Select;
// how far apart the players start, each to the right of the one before, so none overlap
const GUEST_SPAWN_OFFSET_M: f32 = 1.2;

// ==== Plugin =================================================================

/// A split screen: while the game runs, a gamepad plays nobody until X on it asks what it will
/// play: Control Player 1, while the first player is on the keyboard alone, or Add Player 2,
/// one more player on this PC, up to `MAX_LOCAL_PLAYERS`. Select on that gamepad gives its
/// player back, and it plays nobody again. Each other player has a body like the first
/// player's, walks and looks around with its gamepad's sticks, and sees through a view of its
/// own, the window cut top and bottom (`views_of`). The others are not saved: they are the
/// first player's guests, gone as gameplay ends.
// multiplayer: begin
/// Nor are they sent to a shared game.
// multiplayer: end
/// A game without a split screen deletes this file and everything marked `split screen`.
pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            (give_back_pads, drop_guests_without_pad)
                .chain()
                .run_if(in_state(Pause::Off)),
            (walk_guests, look_around_as_guests).run_if(in_state(Pause::Off)),
            lay_out_views,
        )
            .chain()
            .run_if(in_state(Screen::Gameplay)),
    );
    // before Update, where the same X presses the focused answer: a sync point there applies
    // every system's commands, so an answer that closed the question could read, later in that
    // frame, as no question open, and the X would ask again
    app.add_systems(
        PreUpdate,
        ask_what_pads_play
            .after(InputSystems)
            .run_if(in_state(Screen::Gameplay))
            .run_if(in_state(Pause::Off)),
    );
    app.add_systems(OnEnter(Screen::Gameplay), unclaim_every_pad);
    app.add_observer(unclaim_new_pad.run_if(in_state(Screen::Gameplay)));
    app.add_observer(answer_pad_question.run_if(in_state(Screen::Gameplay)));
    app.add_systems(OnExit(Screen::Gameplay), give_back_every_pad);
    // camera: isometric: begin
    app.add_systems(
        Update,
        (
            share_isometric_view,
            // the aim wins over the walk's turn, as the first player's does
            aim_as_guests
                .after(isometric::face_the_walk)
                .run_if(in_state(Pause::Off)),
        )
            .run_if(in_state(Screen::Gameplay)),
    );
    // camera: isometric: end
}

// ==== Components =============================================================

/// Another player on this PC, its body: the gamepad it plays with, the camera it sees
/// through, and its seat, the order it joined in, which orders the views.
#[derive(Component)]
struct Guest {
    pad: Entity,
    camera: Entity,
    seat: u32,
}

/// Marks the camera another player on this PC sees through.
#[derive(Component)]
struct GuestCamera;

/// What a gamepad can be given to play: one answer of the question it asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PadChoice {
    TakeFirstPlayer,
    AddPlayer,
}

impl PadChoice {
    /// Returns the translation key of the answer's button.
    fn label(self) -> &'static str {
        match self {
            Self::TakeFirstPlayer => "split-screen-take-first-player",
            Self::AddPlayer => "split-screen-add-player",
        }
    }
}

/// Marks an answer's button: what it gives, and the gamepad that asked, which gets it whichever
/// gamepad presses the button.
#[derive(Component)]
struct PadAnswer {
    choice: PadChoice,
    pad: Entity,
}

// ==== Systems ================================================================

/// Leaves every gamepad playing nobody as gameplay starts, until each chooses with X.
fn unclaim_every_pad(mut commands: Commands, pads: Query<Entity, With<Gamepad>>) {
    for pad in &pads {
        commands.entity(pad).insert(UnclaimedPad);
    }
}

/// Leaves a gamepad plugged in during gameplay playing nobody. One plugged back in is the same
/// entity it was, and loses the guest it may have played before it was unplugged.
fn unclaim_new_pad(add: On<Add<Gamepad>>, mut commands: Commands) {
    commands
        .entity(add.entity)
        .remove::<GuestPad>()
        .insert(UnclaimedPad);
}

/// Asks the first gamepad whose X was just pressed, among those that play nobody, what it will
/// play: one question at a time, and none when there is nothing to choose.
fn ask_what_pads_play(
    mut commands: Commands,
    pads: Query<(Entity, &Gamepad), With<UnclaimedPad>>,
    first_pads: Query<(), (With<Gamepad>, Without<GuestPad>, Without<UnclaimedPad>)>,
    guests: Query<(), With<Guest>>,
    dialogs: Query<(), With<ui::Dialog>>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    if !dialogs.is_empty() {
        return;
    }
    let Some((pad, _)) = pads
        .iter()
        .find(|(_, gamepad)| gamepad.just_pressed(ASK_PAD_BUTTON))
    else {
        return;
    };
    let choices = pad_choices(!first_pads.is_empty(), guests.iter().count() + 1);
    if choices.is_empty() {
        return;
    }
    commands.spawn(pad_question(pad, choices));
    // asked from a gamepad, so the focus shows as a d-pad push shows it: navigation moves it to
    // the first answer only while shown, and until then X would press nothing
    focus_visible.0 = true;
}

/// Gives the gamepad that asked what its pressed answer says, while it still plays nobody and
/// the answer is still one it could choose.
fn answer_pad_question(
    activate: On<Activate>,
    mut commands: Commands,
    answers: Query<&PadAnswer>,
    pads: Query<(), (With<Gamepad>, With<UnclaimedPad>)>,
    first_pads: Query<(), (With<Gamepad>, Without<GuestPad>, Without<UnclaimedPad>)>,
    guests: Query<&Guest>,
    player: Single<&Transform, With<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(answer) = answers.get(activate.entity) else {
        return;
    };
    // unplugged since it asked, or what it chose taken by another
    let choices = pad_choices(!first_pads.is_empty(), guests.iter().count() + 1);
    if !pads.contains(answer.pad) || !choices.contains(&answer.choice) {
        return;
    }
    match answer.choice {
        PadChoice::TakeFirstPlayer => {
            commands.entity(answer.pad).remove::<UnclaimedPad>();
            info!("a gamepad took the first player");
        }
        PadChoice::AddPlayer => {
            let seat = guests.iter().map(|guest| guest.seat).max().unwrap_or(0) + 1;
            spawn_guest(
                &mut commands,
                answer.pad,
                seat,
                &player,
                &mut meshes,
                &mut materials,
            );
        }
    }
}

/// Gives back the player of each gamepad whose Select was just pressed, leaving the gamepad
/// playing nobody: a guest leaves the split screen, and the first player is on the keyboard
/// alone again.
fn give_back_pads(
    mut commands: Commands,
    pads: Query<(Entity, &Gamepad), Without<UnclaimedPad>>,
    guests: Query<(Entity, &Guest)>,
) {
    for (pad, gamepad) in &pads {
        if !gamepad.just_pressed(LEAVE_PAD_BUTTON) {
            continue;
        }
        for (body, _) in guests.iter().filter(|(_, guest)| guest.pad == pad) {
            commands.entity(body).despawn();
            info!("a player left the split screen");
        }
        commands
            .entity(pad)
            .remove::<GuestPad>()
            .insert(UnclaimedPad);
    }
}

/// Takes out the players whose gamepad was unplugged.
fn drop_guests_without_pad(
    mut commands: Commands,
    guests: Query<(Entity, &Guest)>,
    pads: Query<(), With<Gamepad>>,
) {
    for (body, guest) in &guests {
        if !pads.contains(guest.pad) {
            commands.entity(body).despawn();
        }
    }
}

/// Walks each other player by its gamepad's left stick, as the first player walks: where its
/// view faces.
fn walk_guests(
    mut guests: Query<(&Guest, &Transform, &mut LinearVelocity)>,
    cameras: Query<&Transform, (With<GuestCamera>, Without<Guest>)>,
    pads: Query<&Gamepad>,
) {
    for (guest, transform, mut velocity) in &mut guests {
        let Ok(camera) = cameras.get(guest.camera) else {
            continue;
        };
        let stick = pads.get(guest.pad).map_or(Vec2::ZERO, Gamepad::left_stick);
        let walk = walk_velocity(stick, view_yaw(transform.rotation, camera.rotation));
        velocity.x = walk.x;
        velocity.z = walk.z;
    }
}

/// Turns each other player's view by its gamepad's right stick, as the first player's turns,
/// unless it is a view that keeps its own angle.
fn look_around_as_guests(
    time: Res<Time>,
    mut guests: Query<(&Guest, &mut Transform)>,
    mut cameras: Query<&mut Transform, (With<GuestCamera>, Without<Guest>, Without<FixedView>)>,
    pads: Query<&Gamepad>,
) {
    for (guest, mut body) in &mut guests {
        let Ok(mut camera) = cameras.get_mut(guest.camera) else {
            continue;
        };
        let stick = pads.get(guest.pad).map_or(Vec2::ZERO, Gamepad::right_stick);
        let delta = look_delta_px(Vec2::ZERO, stick, time.delta_secs());
        turn_view(&mut body, &mut camera, delta);
    }
}

/// Gives the first player and each other one their part of the window, in the order they
/// joined; the first player alone has the whole of it. Only the view drawn first clears the
/// window: the views share one image, and each that clears it clears all of it, the views
/// drawn before included (`playroom.rs` found the same of the UI cameras). The last to join
/// has the lowest order, so it draws first. Writes only a view that changed.
fn lay_out_views(
    window: Single<&Window, With<PrimaryWindow>>,
    mut first: Single<&mut Camera, With<PlayroomCamera>>,
    guests: Query<&Guest>,
    mut cameras: Query<&mut Camera, (With<GuestCamera>, Without<PlayroomCamera>)>,
) {
    let mut seated: Vec<&Guest> = guests.iter().collect();
    seated.sort_by_key(|guest| guest.seat);
    let size = window.physical_size();
    let views = views_of(seated.len() + 1, size);
    // the first player alone keeps the whole window, which `None` is
    let first_view = views.first().filter(|_| !seated.is_empty()).cloned();
    set_view(&mut first, first_view, seated.is_empty());
    let last_seat = seated.last().map(|guest| guest.seat);
    for (guest, view) in seated.iter().zip(views.iter().skip(1)) {
        if let Ok(mut camera) = cameras.get_mut(guest.camera) {
            set_view(
                &mut camera,
                Some(view.clone()),
                Some(guest.seat) == last_seat,
            );
        }
    }
}

// camera: isometric: begin
/// Puts every other player's camera in the isometric view while the first player's is in it,
/// and takes it off when it is not: the view is the game's, not each player's. The isometric
/// view (`isometric.rs`) then places it over the guest's own body.
fn share_isometric_view(
    mut commands: Commands,
    first: Single<Has<IsometricView>, With<PlayroomCamera>>,
    cameras: Query<(Entity, Has<IsometricView>), With<GuestCamera>>,
) {
    let isometric = *first;
    for (camera, already) in &cameras {
        if already == isometric {
            continue;
        }
        let mut camera = commands.entity(camera);
        if isometric {
            camera.insert(IsometricView::default());
        } else {
            camera.remove::<IsometricView>();
        }
    }
}

/// Turns each other player seen from above to where its right stick points while it holds its
/// L2, as the first player aims, and hangs its camera back at the view's angle after the turn.
/// A guest has no cursor: the stick is its only aim.
fn aim_as_guests(
    mut guests: Query<(&Guest, &mut Transform)>,
    mut cameras: Query<&mut Transform, (With<IsometricView>, Without<Guest>)>,
    pads: Query<&Gamepad>,
) {
    for (guest, mut body) in &mut guests {
        let (Ok(pad), Ok(mut camera)) = (pads.get(guest.pad), cameras.get_mut(guest.camera)) else {
            continue;
        };
        if !pad.pressed(isometric::AIM_PAD_BUTTON) {
            continue;
        }
        let Some(turn) = isometric::stick_aim(pad.right_stick()).and_then(isometric::facing) else {
            continue;
        };
        body.rotation = turn;
        *camera = isometric::placed(turn);
    }
}
// camera: isometric: end

/// Gives every gamepad back to the first player as gameplay ends, its guests gone with it, so
/// all of them move through the menus.
fn give_back_every_pad(
    mut commands: Commands,
    pads: Query<Entity, Or<(With<GuestPad>, With<UnclaimedPad>)>>,
) {
    for pad in &pads {
        commands.entity(pad).remove::<(GuestPad, UnclaimedPad)>();
    }
}

// ==== Helpers ================================================================

/// Brings in another player on this PC for `pad`, in `seat`, beside the first player standing
/// at `player`: its body, and the camera it sees through.
fn spawn_guest(
    commands: &mut Commands,
    pad: Entity,
    seat: u32,
    player: &Transform,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let at = player.translation + player.right() * GUEST_SPAWN_OFFSET_M * seat as f32;
    let body = commands
        .spawn((
            capsule_body(meshes, materials),
            Transform::from_translation(at).with_rotation(player.rotation),
            DespawnOnExit(Screen::Gameplay),
        ))
        .id();
    let camera = commands
        .spawn((
            PlayroomView,
            GuestCamera,
            // below the first player's, one each, so no two views draw in the same order
            Camera {
                order: PLAYROOM_CAMERA_ORDER - seat as isize,
                ..default()
            },
            Transform::from_xyz(0.0, EYE_OFFSET_M, 0.0),
            ChildOf(body),
        ))
        .id();
    commands.entity(body).insert(Guest { pad, camera, seat });
    commands
        .entity(pad)
        .remove::<UnclaimedPad>()
        .insert(GuestPad);
    info!("a player joined the split screen");
}

/// Returns the question `pad` asks, ready to spawn over the game: a button for each of
/// `choices`, each naming `pad`, and Cancel. Built like `ui::dialog`, which asks Yes or No only.
fn pad_question(pad: Entity, choices: Vec<PadChoice>) -> impl Bundle {
    let answers = choices.into_iter().map(move |choice| {
        (
            ui::button(choice.label(), ButtonKind::Primary),
            ui::CloseDialog,
            PadAnswer { choice, pad },
        )
    });
    (
        ui::floating_root(ui::DIALOG_Z_INDEX),
        ui::Dialog,
        ui::ClosesOnEsc,
        DespawnOnExit(Screen::Gameplay),
        children![(
            ui::card(ui::DIALOG_WIDTH_PX),
            children![
                (
                    ui::label("split-screen-question"),
                    TextLayout::justify(Justify::Center)
                ),
                (
                    // a column, since the day Control Player 1 joins three are too wide for a row
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(ui::BUTTON_GAP_PX),
                        ..default()
                    },
                    Children::spawn((
                        SpawnIter(answers),
                        Spawn((
                            ui::button("split-screen-cancel", ButtonKind::Quiet),
                            ui::CloseDialog,
                        )),
                    )),
                ),
            ],
        )],
    )
}

/// Returns what a gamepad that plays nobody can choose, with `players` playing on this PC and
/// the first player on a gamepad already or not: the first player while it has none, and a
/// player of its own while the split screen has room.
fn pad_choices(first_has_pad: bool, players: usize) -> Vec<PadChoice> {
    let mut choices = Vec::new();
    if !first_has_pad {
        choices.push(PadChoice::TakeFirstPlayer);
    }
    if players < MAX_LOCAL_PLAYERS {
        choices.push(PadChoice::AddPlayer);
    }
    choices
}

/// Puts `camera` on `view`, `None` being the whole window, clearing the window first or not as
/// `clears` says, unless it is so already, since writing the same would still mark the camera
/// changed.
fn set_view(camera: &mut Camera, view: Option<Viewport>, clears: bool) {
    let same = match (&camera.viewport, &view) {
        (None, None) => true,
        (Some(now), Some(next)) => {
            now.physical_position == next.physical_position
                && now.physical_size == next.physical_size
        }
        _ => false,
    };
    if !same {
        camera.viewport = view;
    }
    let clearing = !matches!(camera.clear_color, ClearColorConfig::None);
    if clearing != clears {
        camera.clear_color = if clears {
            ClearColorConfig::Default
        } else {
            ClearColorConfig::None
        };
    }
}

/// Returns the views of `players` players on a window of `size` pixels, in seat order: two
/// share it top and bottom, a third takes the bottom half's right, and four have a quarter
/// each. The first player keeps the top or the top left.
fn views_of(players: usize, size: UVec2) -> Vec<Viewport> {
    let half = size / 2;
    let view = |x: u32, y: u32, width: u32, height: u32| Viewport {
        physical_position: UVec2::new(x, y),
        physical_size: UVec2::new(width, height).max(UVec2::ONE),
        ..default()
    };
    match players {
        0 | 1 => vec![view(0, 0, size.x, size.y)],
        2 => vec![
            view(0, 0, size.x, half.y),
            view(0, half.y, size.x, size.y - half.y),
        ],
        3 => vec![
            view(0, 0, size.x, half.y),
            view(0, half.y, half.x, size.y - half.y),
            view(half.x, half.y, size.x - half.x, size.y - half.y),
        ],
        _ => vec![
            view(0, 0, half.x, half.y),
            view(half.x, 0, size.x - half.x, half.y),
            view(0, half.y, half.x, size.y - half.y),
            view(half.x, half.y, size.x - half.x, size.y - half.y),
        ],
    }
}

// ==== Tests ==================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: UVec2 = UVec2::new(1280, 721);
    // every layout `views_of` has, beyond the players a game lets in today
    const LAID_OUT_PLAYERS: usize = 4;

    /// Returns the area each view covers.
    fn areas(views: &[Viewport]) -> u32 {
        views
            .iter()
            .map(|view| view.physical_size.x * view.physical_size.y)
            .sum()
    }

    #[test]
    fn the_views_cover_the_window_once_whatever_the_players() {
        for players in 1..=LAID_OUT_PLAYERS {
            let views = views_of(players, WINDOW);
            assert_eq!(views.len(), players);
            assert_eq!(areas(&views), WINDOW.x * WINDOW.y);
        }
    }

    #[test]
    fn two_players_share_the_window_top_and_bottom() {
        let views = views_of(2, WINDOW);
        assert_eq!(views[0].physical_position, UVec2::ZERO);
        assert_eq!(views[0].physical_size.x, WINDOW.x);
        assert_eq!(views[1].physical_position.y, views[0].physical_size.y);
    }

    #[test]
    fn the_first_gamepad_can_take_player_1_or_add_a_player() {
        assert_eq!(
            pad_choices(false, MAX_LOCAL_PLAYERS - 1),
            vec![PadChoice::TakeFirstPlayer, PadChoice::AddPlayer]
        );
    }

    #[test]
    fn once_player_1_has_a_gamepad_the_next_can_only_add_a_player() {
        assert_eq!(
            pad_choices(true, MAX_LOCAL_PLAYERS - 1),
            vec![PadChoice::AddPlayer]
        );
    }

    #[test]
    fn a_full_split_screen_still_lets_a_gamepad_take_player_1() {
        assert_eq!(
            pad_choices(false, MAX_LOCAL_PLAYERS),
            vec![PadChoice::TakeFirstPlayer]
        );
    }

    #[test]
    fn a_gamepad_has_nothing_to_choose_once_every_player_has_one() {
        assert!(pad_choices(true, MAX_LOCAL_PLAYERS).is_empty());
    }

    #[test]
    fn a_view_never_has_no_size_on_a_window_shrunk_to_nothing() {
        for view in views_of(LAID_OUT_PLAYERS, UVec2::ZERO) {
            assert!(view.physical_size.x > 0 && view.physical_size.y > 0);
        }
    }
}
