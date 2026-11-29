use avian3d::prelude::{
    Collider, ColliderConstructorHierarchyReady, LinearVelocity, LockedAxes, RigidBody,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "dev")]
use crate::dev_tools::prop_editor::PropEditor;
#[cfg(feature = "dev")]
use crate::dev_tools::speed::{SpeedMultiplier, Speedometer};
use crate::input::{Action, ActionName, Binding, Controls, Page, register_action};
use crate::multiplayer::NetworkedBody; // multiplayer
use crate::save::Session;
use crate::screens::gameplay::map::Prop;
use crate::screens::gameplay::playroom::PlayroomCamera;
use crate::screens::{Pause, Screen};

pub(crate) mod camera_switch; // camera: switch
mod first_person; // camera: first-person
mod isometric; // camera: isometric
// every camera's: the camera on the body, the mouse look and the cursor
mod look;
mod others; // multiplayer
mod split_screen; // split screen
mod third_person; // camera: third-person

// ==== Config =================================================================

// ---- body: a capsule about a person's size ----------------------------------
// half a shoulder width
const PLAYER_RADIUS_M: f32 = 0.3;
// from the soles to the top of the head, hemispheres included
const PLAYER_HEIGHT_M: f32 = 1.8;

// ---- walk -------------------------------------------------------------------
// a brisk jog rather than a real walk (1.4), picked in play, where a real walk felt slow
// on a screen; per second rather than per frame, since avian moves the body by its
// velocity and keeps it the same at any frame rate
const PLAYER_WALK_SPEED_M_PER_S: f32 = 4.4;

// ---- walk actions: what the player rebinds on the Controls page -------------
pub(crate) const MOVE_FORWARD: ActionName = ActionName("move_forward");
pub(crate) const MOVE_BACK: ActionName = ActionName("move_back");
pub(crate) const MOVE_LEFT: ActionName = ActionName("move_left");
pub(crate) const MOVE_RIGHT: ActionName = ActionName("move_right");
// each with the key it starts on and the translation key of its label, in the order the
// page lists them
const WALK_ACTIONS: [(ActionName, KeyCode, &str); 4] = [
    (MOVE_FORWARD, KeyCode::KeyW, "action-move-forward"),
    (MOVE_BACK, KeyCode::KeyS, "action-move-back"),
    (MOVE_LEFT, KeyCode::KeyA, "action-move-left"),
    (MOVE_RIGHT, KeyCode::KeyD, "action-move-right"),
];

// ---- spawn: where a new game starts -----------------------------------------
// how far above the floor the soles start, so the body is seen to drop and land, and
// a floor a little above the origin never swallows it
const PLAYER_SPAWN_DROP_M: f32 = 0.5;

// ---- derived from the body --------------------------------------------------
// the capsule's middle without its two hemispheres, the length Collider::capsule and
// Capsule3d::new both take: the height minus a radius at each end
const PLAYER_SEGMENT_LENGTH_M: f32 = PLAYER_HEIGHT_M - PLAYER_RADIUS_M * 2.0;
// where the capsule's centre starts: half its height puts the soles on the floor, and the
// drop lifts them off it
const PLAYER_SPAWN_HEIGHT_M: f32 = PLAYER_HEIGHT_M / 2.0 + PLAYER_SPAWN_DROP_M;
// the centre of the map, among the ramps, jumps and stairs: a constant rather than the
// glb's spawn node, so renaming a node in Blender never moves it
const PLAYER_SPAWN_POINT: Vec3 = Vec3::new(0.0, PLAYER_SPAWN_HEIGHT_M, 0.0);

// ==== Plugin =================================================================

pub(super) fn plugin(app: &mut App) {
    for (name, key, label) in WALK_ACTIONS {
        register_action(
            app,
            Action {
                name,
                default: Binding::Key(key),
                page: Page::Game,
                label: Some(label),
            },
        );
    }
    app.add_observer(spawn_player.run_if(in_state(Screen::Gameplay)));
    app.add_plugins(look::plugin);
    app.add_plugins(first_person::plugin); // camera: first-person
    app.add_plugins(third_person::plugin); // camera: third-person
    app.add_plugins(isometric::plugin); // camera: isometric
    app.add_plugins(camera_switch::plugin); // camera: switch
    app.add_plugins(others::plugin); // multiplayer
    app.add_plugins(split_screen::plugin); // split screen
    // walk_player reads the yaw that the look (`look.rs`) writes, with no order between them:
    // a turn read one frame late is a few milliseconds no one can feel. record_player_state
    // has no order either: against the look for the same reason, and against the autosave,
    // which reads the session it writes, since a save a frame behind is a few centimetres
    // off. Both only in Pause::Off: a save loaded from the pause menu replaces the session
    // while the screen is still Gameplay, and recording then would write the body that is
    // about to go over the position just loaded
    let walk = walk_player.run_if(in_state(Pause::Off));
    // the prop editor's free camera takes the walk keys, a dev tool's, so not in a release build
    #[cfg(feature = "dev")]
    let walk = walk.run_if(not(in_state(PropEditor::On)));
    app.add_systems(
        Update,
        (walk, record_player_state.run_if(in_state(Pause::Off))),
    );
}

// ==== Save ===================================================================

/// Where the player stands and looks, the part of `GameData` a save keeps of them. Velocity
/// is left out, so a loaded game starts standing still.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct PlayerState {
    pub(crate) position: Vec3,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
}

// written by hand, since a derived default would put the body at the origin, half sunk in
// the floor; both a new game and a save from before this field start here
impl Default for PlayerState {
    fn default() -> Self {
        Self {
            position: PLAYER_SPAWN_POINT,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

// ==== Components =============================================================

/// Marks the player's body, the one entity the camera, walking and the save act on, and in
/// dev builds the fly tool.
#[derive(Component)]
pub(crate) struct Player;

// ==== Systems ================================================================

/// Spawns the player where the session left them, the spawn point in a new game, once the
/// playroom's colliders are ready, since a dynamic body spawned before them falls through
/// the floor on the first physics step. A prop's colliders being ready is not the level's.
fn spawn_player(
    ready: On<ColliderConstructorHierarchyReady>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    session: Res<Session>,
    props: Query<(), With<Prop>>,
) {
    if props.contains(ready.entity) {
        return;
    }
    let body = (
        capsule_body(&mut meshes, &mut materials),
        Transform::from_translation(session.game.player.position)
            .with_rotation(Quat::from_rotation_y(session.game.player.yaw)),
        Player,
        NetworkedBody, // multiplayer
        DespawnOnExit(Screen::Gameplay),
    );
    // on speed's capsule (F8), a dev tool's, so not in a release build
    #[cfg(feature = "dev")]
    let body = (body, Speedometer { unit: "m/s" });
    commands.spawn(body);
}

/// Walks the player where the view faces, by the four walk actions, which start on W, S, A
/// and D. Only the velocity across the ground is set, so letting go stops the body at once,
/// and its height is left to gravity.
pub(crate) fn walk_player(
    controls: Controls,
    body: Single<(&Transform, &mut LinearVelocity), With<Player>>,
    camera: Single<&Transform, (With<PlayroomCamera>, Without<Player>)>,
    #[cfg(feature = "dev")] multiplier: Res<SpeedMultiplier>,
) {
    let (transform, mut velocity) = body.into_inner();
    let facing = view_yaw(transform.rotation, camera.rotation);
    let walk = walk_velocity(walk_input(&controls), facing);
    // speed's capsule (F8) steps it, a dev tool's, so a release build walks at 1×
    #[cfg(feature = "dev")]
    let walk = walk * multiplier.0;
    velocity.x = walk.x;
    velocity.z = walk.z;
}

/// Copies where the player stands and looks into the session every frame, so whatever
/// saves next, the pause menu or the autosave, writes where they are now. The yaw is the
/// body's turn and the pitch the camera's tilt, since the camera is the body's child and
/// only tilts.
fn record_player_state(
    body: Single<&Transform, With<Player>>,
    camera: Single<&Transform, (With<PlayroomCamera>, Without<Player>)>,
    mut session: ResMut<Session>,
) {
    let body = body.into_inner();
    session.game.player.pitch = camera.into_inner().rotation.to_euler(EulerRot::YXZ).1;
    session.game.player.yaw = body.rotation.to_euler(EulerRot::YXZ).0;
    session.game.player.position = body.translation;
}

// ==== Helpers ================================================================

/// Returns a body the size of a person that walks with physics: a capsule that falls, is
/// pushed and pushes, and never tips over.
fn capsule_body(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> impl Bundle {
    (
        RigidBody::Dynamic,
        Collider::capsule(PLAYER_RADIUS_M, PLAYER_SEGMENT_LENGTH_M),
        LockedAxes::ROTATION_LOCKED,
        Mesh3d(meshes.add(Capsule3d::new(PLAYER_RADIUS_M, PLAYER_SEGMENT_LENGTH_M))),
        MeshMaterial3d(materials.add(StandardMaterial::default())),
    )
}

/// Returns what the four walk actions and the left sticks ask for: right and forward, one per
/// key held, each against its opposite, plus how far a stick is pushed. Fly and photo mode's
/// free camera read the same.
pub(crate) fn walk_input(controls: &Controls) -> Vec2 {
    let axis = |positive, negative| {
        f32::from(u8::from(controls.pressed(positive)))
            - f32::from(u8::from(controls.pressed(negative)))
    };
    let keys = Vec2::new(axis(MOVE_RIGHT, MOVE_LEFT), axis(MOVE_FORWARD, MOVE_BACK));
    keys + controls.stick(Gamepad::left_stick)
}

/// Returns the turn across of where a view faces, a camera turned by `camera` on a body turned
/// by `body`, its tilt left out so the walk stays on the ground. A camera that only tilts, as
/// in first and third person, faces where the body does; one that undoes the body's turn faces
/// the same way whatever the body does, so the walk keys follow the screen.
fn view_yaw(body: Quat, camera: Quat) -> Quat {
    Quat::from_rotation_y((body * camera).to_euler(EulerRot::YXZ).0)
}

/// Returns the velocity the keys ask for, on the ground and turned to where the view faces:
/// `input` is right and forward, held to one long first so a diagonal is no faster than
/// straight ahead while a stick pushed halfway walks at half the speed, and forward is -Z, as
/// everywhere in Bevy.
fn walk_velocity(input: Vec2, rotation: Quat) -> Vec3 {
    let direction = input.clamp_length_max(1.0);
    let local = Vec3::new(direction.x, 0.0, -direction.y);
    rotation * local * PLAYER_WALK_SPEED_M_PER_S
}

// ==== Tests ==================================================================

#[cfg(test)]
mod tests {
    use super::camera_switch::CameraView; // camera: switch
    use super::*;
    use crate::save::GameData;

    const TOLERANCE: f32 = 1e-5;

    #[test]
    fn nothing_pressed_stands_still() {
        assert!(walk_velocity(Vec2::ZERO, Quat::IDENTITY).abs_diff_eq(Vec3::ZERO, TOLERANCE));
    }

    #[test]
    fn forward_walks_straight_ahead() {
        let expected = Vec3::new(0.0, 0.0, -PLAYER_WALK_SPEED_M_PER_S);
        assert!(
            walk_velocity(Vec2::new(0.0, 1.0), Quat::IDENTITY).abs_diff_eq(expected, TOLERANCE)
        );
    }

    #[test]
    fn a_diagonal_walks_as_fast_as_straight_ahead() {
        let straight = walk_velocity(Vec2::new(0.0, 1.0), Quat::IDENTITY);
        let diagonal = walk_velocity(Vec2::new(1.0, 1.0), Quat::IDENTITY);
        assert!((diagonal.length() - straight.length()).abs() < TOLERANCE);
    }

    #[test]
    fn a_stick_pushed_halfway_walks_at_half_the_speed() {
        let half = walk_velocity(Vec2::new(0.0, 0.5), Quat::IDENTITY);
        assert!((half.length() - PLAYER_WALK_SPEED_M_PER_S / 2.0).abs() < TOLERANCE);
    }

    #[test]
    fn forward_follows_where_the_body_faces() {
        // a quarter turn to the left: a positive turn about Y is anticlockwise seen from above
        let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let expected = Vec3::new(-PLAYER_WALK_SPEED_M_PER_S, 0.0, 0.0);
        assert!(walk_velocity(Vec2::new(0.0, 1.0), rotation).abs_diff_eq(expected, TOLERANCE));
    }

    #[test]
    fn the_walk_follows_the_view_and_not_its_tilt() {
        let body = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let tilted = Quat::from_rotation_x(-0.5);
        assert!(view_yaw(body, tilted).abs_diff_eq(body, TOLERANCE));
    }

    #[test]
    fn a_view_that_undoes_the_body_turn_keeps_the_walk_on_the_screen() {
        let body = Quat::from_rotation_y(1.2);
        let screen = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(-0.8);
        let facing = view_yaw(body, body.inverse() * screen);
        assert!(facing.abs_diff_eq(Quat::from_rotation_y(0.4), TOLERANCE));
    }

    #[test]
    fn game_data_reads_back_from_ron_unchanged() {
        let game_data = GameData {
            player: PlayerState {
                position: Vec3::new(1.0, 2.0, 3.0),
                yaw: 1.0,
                pitch: 0.5,
            },
            map: None,
            camera: CameraView::default(), // camera: switch
            world_id: 0,                   // multiplayer
        };
        let ron_text = ron::to_string(&game_data).unwrap();
        let read_back: GameData = ron::from_str(&ron_text).unwrap();
        assert!(
            game_data
                .player
                .position
                .abs_diff_eq(read_back.player.position, TOLERANCE)
        );
        assert!((game_data.player.yaw - read_back.player.yaw).abs() < TOLERANCE);
        assert!((game_data.player.pitch - read_back.player.pitch).abs() < TOLERANCE);
    }

    #[test]
    fn save_without_a_player_loads_at_the_spawn() {
        let ron_text = r#"
        (
            // no player field
        )
        "#;
        let read_back: GameData = ron::from_str(ron_text).unwrap();
        assert!(
            read_back
                .player
                .position
                .abs_diff_eq(PLAYER_SPAWN_POINT, TOLERANCE)
        );
        assert!(read_back.player.yaw.abs() < TOLERANCE);
        assert!(read_back.player.pitch.abs() < TOLERANCE);
    }
}
