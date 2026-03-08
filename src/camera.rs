use bevy::prelude::*;
use bevy::render::camera::CameraRenderGraph;
use bevy::ui::IsDefaultUiCamera;
use bevy_core_pipeline::core_3d::graph::Core3d;

use crate::level::{EditorState, CELL_SIZE};
use crate::player::Player;
use crate::AppState;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraController>()
            .add_systems(Startup, setup_camera)
            .add_systems(
                Update,
                (follow_player, editor_camera_controls).run_if(in_state(AppState::Playing)),
            );
    }
}

const FOLLOW_OFFSET: Vec3 = Vec3::new(0.0, 6.0, 12.0);
const EDITOR_OFFSET: Vec3 = Vec3::new(-16.0, 14.0, 16.0);
const EDITOR_PAN_SPEED: f32 = 16.0;
const EDITOR_RISE_SPEED: f32 = 12.0;
const ORBIT_SENSITIVITY: f32 = 0.01;
const ORBIT_PITCH_MIN: f32 = 0.2;
const ORBIT_PITCH_MAX: f32 = 1.25;

#[derive(Component)]
struct GameCamera;

#[derive(Resource)]
struct CameraController {
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_distance: f32,
    orbit_drag_cursor: Option<Vec2>,
    editor_drag_cursor: Option<Vec2>,
}

impl Default for CameraController {
    fn default() -> Self {
        let orbit_distance = FOLLOW_OFFSET.length();
        let horizontal = Vec2::new(FOLLOW_OFFSET.x, FOLLOW_OFFSET.z).length();
        Self {
            orbit_yaw: FOLLOW_OFFSET.x.atan2(FOLLOW_OFFSET.z),
            orbit_pitch: FOLLOW_OFFSET.y.atan2(horizontal),
            orbit_distance,
            orbit_drag_cursor: None,
            editor_drag_cursor: None,
        }
    }
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        CameraRenderGraph::new(Core3d),
        Msaa::Off,
        IsDefaultUiCamera,
        GameCamera,
        Transform::from_xyz(0.0, 8.0, 18.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn follow_player(
    editor: Res<EditorState>,
    mouse: Res<ButtonInput<MouseButton>>,
    window_q: Query<&Window>,
    player_q: Query<&Transform, With<Player>>,
    mut controller: ResMut<CameraController>,
    mut camera_q: Query<&mut Transform, (With<GameCamera>, Without<Player>)>,
    time: Res<Time>,
) {
    if editor.active {
        controller.orbit_drag_cursor = None;
        return;
    }

    let Ok(player_transform) = player_q.single() else {
        return;
    };
    let Ok(mut camera_transform) = camera_q.single_mut() else {
        return;
    };

    update_orbit_drag(&mouse, &window_q, &mut controller);

    let desired_position =
        player_transform.translation + orbit_offset(&controller, controller.orbit_distance);
    let look_target = player_transform.translation + Vec3::new(0.0, 1.4, 0.0);
    let blend = (7.0 * time.delta_secs()).min(1.0);

    camera_transform.translation = camera_transform.translation.lerp(desired_position, blend);
    camera_transform.look_at(look_target, Vec3::Y);
}

fn editor_camera_controls(
    mut editor: ResMut<EditorState>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window_q: Query<&Window>,
    mut controller: ResMut<CameraController>,
    mut camera_q: Query<(&Camera, &GlobalTransform, &mut Transform), With<GameCamera>>,
    time: Res<Time>,
) {
    if !editor.active {
        controller.editor_drag_cursor = None;
        return;
    }

    let Ok((camera, camera_global, mut camera_transform)) = camera_q.single_mut() else {
        return;
    };

    let dt = time.delta_secs();
    if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
        editor.focus.x -= EDITOR_PAN_SPEED * dt;
    }
    if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
        editor.focus.x += EDITOR_PAN_SPEED * dt;
    }
    if keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp) {
        editor.focus.z -= EDITOR_PAN_SPEED * dt;
    }
    if keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown) {
        editor.focus.z += EDITOR_PAN_SPEED * dt;
    }
    if keyboard.pressed(KeyCode::KeyR) {
        editor.focus.y += EDITOR_RISE_SPEED * dt;
    }
    if keyboard.pressed(KeyCode::KeyF) {
        editor.focus.y -= EDITOR_RISE_SPEED * dt;
    }

    update_editor_drag(
        &mouse,
        &window_q,
        camera,
        camera_global,
        &mut controller,
        &mut editor,
    );

    editor.focus.y = editor.focus.y.clamp(1.0, 48.0);
    camera_transform.translation = editor.focus + EDITOR_OFFSET;
    camera_transform.look_at(editor.focus, Vec3::Y);
}

fn update_orbit_drag(
    mouse: &ButtonInput<MouseButton>,
    window_q: &Query<&Window>,
    controller: &mut CameraController,
) {
    if !mouse.pressed(MouseButton::Right) {
        controller.orbit_drag_cursor = None;
        return;
    }

    let Ok(window) = window_q.single() else {
        controller.orbit_drag_cursor = None;
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        controller.orbit_drag_cursor = None;
        return;
    };

    if let Some(prev_cursor) = controller.orbit_drag_cursor {
        let delta = cursor - prev_cursor;
        controller.orbit_yaw -= delta.x * ORBIT_SENSITIVITY;
        controller.orbit_pitch = (controller.orbit_pitch + delta.y * ORBIT_SENSITIVITY)
            .clamp(ORBIT_PITCH_MIN, ORBIT_PITCH_MAX);
    }
    controller.orbit_drag_cursor = Some(cursor);
}

fn update_editor_drag(
    mouse: &ButtonInput<MouseButton>,
    window_q: &Query<&Window>,
    camera: &Camera,
    camera_global: &GlobalTransform,
    controller: &mut CameraController,
    editor: &mut EditorState,
) {
    if !mouse.pressed(MouseButton::Right) {
        controller.editor_drag_cursor = None;
        return;
    }

    let Ok(window) = window_q.single() else {
        controller.editor_drag_cursor = None;
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        controller.editor_drag_cursor = None;
        return;
    };

    if let Some(prev_cursor) = controller.editor_drag_cursor {
        let plane_y = editor.active_layer as f32 * CELL_SIZE;
        if let (Some(prev_world), Some(curr_world)) = (
            cursor_to_plane(camera, camera_global, prev_cursor, plane_y),
            cursor_to_plane(camera, camera_global, cursor, plane_y),
        ) {
            let delta = prev_world - curr_world;
            editor.focus.x += delta.x;
            editor.focus.z += delta.z;
        }
    }
    controller.editor_drag_cursor = Some(cursor);
}

fn orbit_offset(controller: &CameraController, distance: f32) -> Vec3 {
    let horizontal = distance * controller.orbit_pitch.cos();
    Vec3::new(
        controller.orbit_yaw.sin() * horizontal,
        distance * controller.orbit_pitch.sin(),
        controller.orbit_yaw.cos() * horizontal,
    )
}

fn cursor_to_plane(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    cursor: Vec2,
    y: f32,
) -> Option<Vec3> {
    let ray = camera.viewport_to_world(camera_transform, cursor).ok()?;
    let direction = ray.direction.as_vec3();
    if direction.y.abs() < f32::EPSILON {
        return None;
    }
    let t = (y - ray.origin.y) / direction.y;
    if t < 0.0 {
        return None;
    }
    Some(ray.origin + direction * t)
}

