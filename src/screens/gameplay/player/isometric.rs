use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;

use super::look::{EYE_OFFSET_M, FixedView};
use super::walk_player;
use crate::screens::gameplay::playroom::PlayroomCamera;
use crate::screens::{Pause, Screen};

// ==== Config =================================================================

// ---- the view: one angle, never turned, as Project Zomboid's drawn in 3D ----
// across, from the level's own axes, so the level's walls run diagonally on the screen
const ISOMETRIC_YAW_DEG: f32 = 45.0;
// down from level, steep enough to see over a low wall, low enough to see faces
const ISOMETRIC_TILT_DEG: f32 = 50.0;
// from the eyes, along the view: Bevy's own perspective, so farther things get smaller
const ISOMETRIC_DISTANCE_M: f32 = 12.0;

// ---- facing the walk --------------------------------------------------------
// under this speed across the ground a body is standing still, and keeps the way it faced
const FACE_WALK_MIN_SPEED_M_PER_S: f32 = 0.1;

// ---- derived from the view --------------------------------------------------
const ISOMETRIC_YAW_RAD: f32 = ISOMETRIC_YAW_DEG.to_radians();
const ISOMETRIC_TILT_RAD: f32 = ISOMETRIC_TILT_DEG.to_radians();

// ==== Plugin =================================================================

/// Shows the player from above and behind at one angle, in perspective, as *Project Zomboid*'s
/// view drawn in 3D: the camera never turns, so the walk keys follow the screen, and the body
/// turns to the way it walks. The camera still hangs from the body, which `look.rs` hangs it
/// from, and is placed every frame so that the body's turn is undone on it. A game that keeps
/// another camera deletes this file and every line marked `// camera: isometric`.
pub(super) fn plugin(app: &mut App) {
    app.add_observer(view_isometric.run_if(in_state(Screen::Gameplay)));
    app.add_observer(level_the_camera);
    app.add_systems(
        Update,
        (
            free_the_look,
            // the walk the body faces is the one the walk just set
            face_the_walk
                .after(walk_player)
                // photo mode's free camera moves it on the body, out of the running game
                .run_if(in_state(Pause::Off)),
        ),
    );
}

// ==== Components =============================================================

/// Marks a camera while it looks from above at one angle, and whether it was placed there
/// yet.
#[derive(Component, Default)]
#[require(FixedView)]
pub(crate) struct IsometricView {
    placed: bool,
}

// ==== Systems ================================================================

/// Puts the camera in the isometric view as it spawns.
// camera: switch: begin
/// With other cameras in the game, the switch (`camera_switch.rs`) then keeps only the saved
/// one's view.
// camera: switch: end
fn view_isometric(add: On<Add<PlayroomCamera>>, mut commands: Commands) {
    commands.entity(add.entity).insert(IsometricView::default());
}

/// Puts the camera back at the eyes, level, as the isometric view comes off it, so the next
/// view does not start looking sideways from the angle this one left. Only a camera this
/// view placed: one just spawned has every camera's view put on it and all but one taken off
/// in its first frame, and must keep the pitch it was saved with.
fn level_the_camera(
    remove: On<Remove<IsometricView>>,
    mut cameras: Query<(&IsometricView, &mut Transform)>,
) {
    let Ok((view, mut transform)) = cameras.get_mut(remove.entity) else {
        return;
    };
    if view.placed {
        *transform = Transform::from_xyz(0.0, EYE_OFFSET_M, 0.0);
    }
}

/// Gives the look back to a camera the isometric view came off. `FixedView` came on with the
/// view, and goes here rather than as the view comes off: a camera spawns with every view and
/// keeps one in the same frame, and a removal queued then could land after the view went back
/// on.
fn free_the_look(
    mut commands: Commands,
    cameras: Query<Entity, (With<FixedView>, Without<IsometricView>)>,
) {
    for camera in &cameras {
        commands.entity(camera).remove::<FixedView>();
    }
}

/// Turns each body seen from above to the way it walks, at once, and hangs its camera back at
/// the view's one angle, since the camera turns with the body it hangs from. A body standing
/// still keeps the way it faced. The way it walks is read off its velocity, so every body seen
/// this way faces alike, whatever walks it. Only while the camera hangs from a body: the prop
/// editor lifts it off.
pub(super) fn face_the_walk(
    mut bodies: Query<(&mut Transform, &LinearVelocity)>,
    mut cameras: Query<(&ChildOf, &mut Transform, &mut IsometricView), Without<LinearVelocity>>,
) {
    for (parent, mut camera, mut view) in &mut cameras {
        let Ok((mut body, velocity)) = bodies.get_mut(parent.parent()) else {
            continue;
        };
        let across = Vec3::new(velocity.x, 0.0, velocity.z);
        if across.length() > FACE_WALK_MIN_SPEED_M_PER_S
            && let Some(turn) = facing(across)
        {
            body.rotation = turn;
        }
        *camera = placed(body.rotation);
        if !view.placed {
            view.placed = true;
        }
    }
}

// ==== Helpers ================================================================

/// Returns the view's one angle in the world: turned across by the yaw, tilted down by the
/// tilt.
fn view_rotation() -> Quat {
    Quat::from_rotation_y(ISOMETRIC_YAW_RAD) * Quat::from_rotation_x(-ISOMETRIC_TILT_RAD)
}

/// Returns where the camera hangs on a body turned by `body` so that in the world it keeps
/// the view's one angle: `ISOMETRIC_DISTANCE_M` behind the eyes along the view, the body's
/// turn undone on both its place and its rotation.
pub(super) fn placed(body: Quat) -> Transform {
    let view = view_rotation();
    let undone = body.inverse();
    let from_eyes = view * Vec3::new(0.0, 0.0, ISOMETRIC_DISTANCE_M);
    Transform::from_translation(Vec3::new(0.0, EYE_OFFSET_M, 0.0) + undone * from_eyes)
        .with_rotation(undone * view)
}

/// Returns the turn of a body facing `direction` across the ground, its height left out, or
/// none for a direction with nothing across it. A body faces -Z, as everything in Bevy.
pub(super) fn facing(direction: Vec3) -> Option<Quat> {
    let across = Vec2::new(direction.x, direction.z).try_normalize()?;
    Some(Quat::from_rotation_y((-across.x).atan2(-across.y)))
}

// ==== Tests ==================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-4;

    /// Returns where a camera hung on a body turned by `body` is in the world, from the body's
    /// middle, and how it is turned.
    fn in_the_world(body: Quat) -> (Vec3, Quat) {
        let camera = placed(body);
        (body * camera.translation, body * camera.rotation)
    }

    #[test]
    fn the_camera_keeps_its_place_and_angle_whatever_the_body_faces() {
        let (place, angle) = in_the_world(Quat::IDENTITY);
        for turn in [0.7, 2.0, -1.3] {
            let (other_place, other_angle) = in_the_world(Quat::from_rotation_y(turn));
            assert!(other_place.abs_diff_eq(place, TOLERANCE));
            // by where it looks and which way is up for it, since an angle between two
            // rotations is an arccosine, which near zero is far less exact than the rotations
            for axis in [Vec3::NEG_Z, Vec3::Y] {
                assert!((other_angle * axis).abs_diff_eq(angle * axis, TOLERANCE));
            }
        }
    }

    #[test]
    fn the_camera_sits_above_the_eyes_and_looks_down_at_them() {
        let (place, angle) = in_the_world(Quat::IDENTITY);
        assert!(place.y > EYE_OFFSET_M);
        let to_eyes = (Vec3::new(0.0, EYE_OFFSET_M, 0.0) - place).normalize();
        assert!((angle * Vec3::NEG_Z).abs_diff_eq(to_eyes, TOLERANCE));
    }

    #[test]
    fn a_body_faces_the_way_it_is_given() {
        for direction in [Vec3::NEG_Z, Vec3::X, Vec3::new(-1.0, 0.0, 1.0)] {
            let turn = facing(direction).unwrap();
            assert!((turn * Vec3::NEG_Z).abs_diff_eq(direction.normalize(), TOLERANCE));
        }
    }

    #[test]
    fn a_direction_straight_up_faces_nowhere() {
        assert!(facing(Vec3::Y).is_none());
    }
}
