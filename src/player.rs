use bevy::prelude::*;

use crate::level::{object_aabb, spawn_point_to_world, CourseState, EditorState, SaveStatus};
use crate::AppState;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CompletionState>()
            .add_systems(Startup, setup_player)
            .add_systems(OnEnter(AppState::Playing), reset_player_on_enter)
            .add_systems(
                Update,
                (
                    handle_restart,
                    player_input,
                    apply_gravity,
                    move_player,
                    consume_buffered_jump,
                    handle_special_collisions,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

const MOVE_SPEED: f32 = 8.5;
const GROUND_ACCEL: f32 = 48.0;
const AIR_ACCEL: f32 = 22.0;
const GROUND_FRICTION: f32 = 42.0;
const GRAVITY: f32 = 24.0;
const JUMP_SPEED: f32 = 9.25;
const BOUNCE_SPEED: f32 = 12.5;
const TERMINAL_VELOCITY: f32 = -28.0;
const PLAYER_HALF_EXTENTS: Vec3 = Vec3::new(0.40, 0.85, 0.40);
const RESOLVE_EPSILON: f32 = 0.001;
const FALL_LIMIT_Y: f32 = -24.0;
const COYOTE_TIME: f32 = 0.12;
const JUMP_BUFFER_TIME: f32 = 0.12;
const TURN_SPEED: f32 = 14.0;

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct Velocity(pub Vec3);

#[derive(Component)]
pub struct Grounded(pub bool);

#[derive(Component)]
pub struct Facing(pub Vec3);

#[derive(Component, Default)]
pub struct JumpState {
    coyote_timer: f32,
    buffer_timer: f32,
}

#[derive(Resource, Default)]
pub struct CompletionState {
    pub finished: bool,
}

fn setup_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.55, 0.26),
        perceptual_roughness: 0.8,
        ..default()
    });
    let nose_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.98, 0.95, 0.35),
        emissive: Color::srgb(0.25, 0.22, 0.05).into(),
        ..default()
    });

    commands
        .spawn((
            Mesh3d(meshes.add(Capsule3d::new(0.35, 0.9))),
            MeshMaterial3d(body_material),
            Transform::from_translation(Vec3::new(0.0, 3.0, 0.0)),
            Player,
            Velocity(Vec3::ZERO),
            Grounded(false),
            Facing(Vec3::NEG_Z),
            JumpState::default(),
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(meshes.add(Cone::new(0.12, 0.38))),
                MeshMaterial3d(nose_material),
                Transform {
                    translation: Vec3::new(0.0, 0.15, -0.55),
                    rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                    ..default()
                },
            ));
        });
}

fn reset_player_on_enter(
    current_level: Res<crate::level::CurrentLevel>,
    course: Res<CourseState>,
    mut player_q: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Grounded,
            &mut Facing,
            &mut JumpState,
        ),
        With<Player>,
    >,
    mut completion: ResMut<CompletionState>,
) {
    if !current_level.fresh_start {
        return;
    }

    let Ok((mut transform, mut velocity, mut grounded, mut facing, mut jump_state)) =
        player_q.single_mut()
    else {
        return;
    };
    respawn_player(
        &mut transform,
        &mut velocity,
        &mut grounded,
        &mut facing,
        &mut jump_state,
        course.start,
        &mut completion,
    );
}

pub fn player_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    editor: Res<EditorState>,
    completion: Res<CompletionState>,
    camera_q: Query<&Transform, (With<Camera3d>, Without<Player>)>,
    mut player_q: Query<(&mut Velocity, &mut Grounded, &mut Facing, &mut JumpState), With<Player>>,
) {
    if editor.active || completion.finished {
        return;
    }

    let Ok(camera_transform) = camera_q.single() else {
        return;
    };
    let Ok((mut velocity, mut grounded, mut facing, mut jump_state)) = player_q.single_mut() else {
        return;
    };

    let dt = time.delta_secs();
    jump_state.buffer_timer = (jump_state.buffer_timer - dt).max(0.0);
    if keyboard.just_pressed(KeyCode::Space) {
        jump_state.buffer_timer = JUMP_BUFFER_TIME;
    }

    let mut input = Vec2::ZERO;
    if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
        input.x -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
        input.x += 1.0;
    }
    if keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp) {
        input.y += 1.0;
    }
    if keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown) {
        input.y -= 1.0;
    }

    let mut camera_forward = camera_transform.forward().as_vec3();
    camera_forward.y = 0.0;
    camera_forward = camera_forward.normalize_or_zero();

    let mut camera_right = camera_transform.right().as_vec3();
    camera_right.y = 0.0;
    camera_right = camera_right.normalize_or_zero();

    let desired_direction = (camera_right * input.x + camera_forward * input.y).normalize_or_zero();
    let desired_velocity = desired_direction * MOVE_SPEED;
    let accel = if grounded.0 { GROUND_ACCEL } else { AIR_ACCEL };
    velocity.0.x = approach(velocity.0.x, desired_velocity.x, accel * dt);
    velocity.0.z = approach(velocity.0.z, desired_velocity.z, accel * dt);

    if input == Vec2::ZERO && grounded.0 {
        velocity.0.x = approach(velocity.0.x, 0.0, GROUND_FRICTION * dt);
        velocity.0.z = approach(velocity.0.z, 0.0, GROUND_FRICTION * dt);
    }

    if input != Vec2::ZERO && camera_forward.length_squared() > 0.0 {
        facing.0 = camera_forward;
    }

    try_start_jump(&mut velocity, &mut grounded, &mut jump_state);
}

fn apply_gravity(
    time: Res<Time>,
    editor: Res<EditorState>,
    completion: Res<CompletionState>,
    mut player_q: Query<(&mut Velocity, &Grounded), With<Player>>,
) {
    if editor.active || completion.finished {
        return;
    }

    let Ok((mut velocity, grounded)) = player_q.single_mut() else {
        return;
    };
    if grounded.0 {
        return;
    }

    velocity.0.y = (velocity.0.y - GRAVITY * time.delta_secs()).max(TERMINAL_VELOCITY);
}

fn move_player(
    time: Res<Time>,
    editor: Res<EditorState>,
    completion: Res<CompletionState>,
    course: Res<CourseState>,
    mut player_q: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Grounded,
            &Facing,
            &mut JumpState,
        ),
        With<Player>,
    >,
) {
    if editor.active || completion.finished {
        return;
    }

    let Ok((mut transform, mut velocity, mut grounded, facing, mut jump_state)) =
        player_q.single_mut()
    else {
        return;
    };

    let dt = time.delta_secs();
    let mut pos = transform.translation;

    pos.x += velocity.0.x * dt;
    resolve_axis_x(&mut pos, &mut velocity.0, &course);

    grounded.0 = false;
    pos.y += velocity.0.y * dt;
    resolve_axis_y(&mut pos, &mut velocity.0, &course, &mut grounded.0);

    pos.z += velocity.0.z * dt;
    resolve_axis_z(&mut pos, &mut velocity.0, &course);

    transform.translation = pos;
    orient_player(&mut transform, facing.0, dt);

    if grounded.0 {
        jump_state.coyote_timer = COYOTE_TIME;
    } else {
        jump_state.coyote_timer = (jump_state.coyote_timer - dt).max(0.0);
    }
}

fn consume_buffered_jump(
    editor: Res<EditorState>,
    completion: Res<CompletionState>,
    mut player_q: Query<(&mut Velocity, &mut Grounded, &mut JumpState), With<Player>>,
) {
    if editor.active || completion.finished {
        return;
    }

    let Ok((mut velocity, mut grounded, mut jump_state)) = player_q.single_mut() else {
        return;
    };
    try_start_jump(&mut velocity, &mut grounded, &mut jump_state);
}

fn handle_special_collisions(
    keyboard: Res<ButtonInput<KeyCode>>,
    course: Res<CourseState>,
    editor: Res<EditorState>,
    mut save_status: ResMut<SaveStatus>,
    mut completion: ResMut<CompletionState>,
    mut player_q: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Grounded,
            &mut Facing,
            &mut JumpState,
        ),
        With<Player>,
    >,
) {
    if editor.active {
        return;
    }

    let Ok((mut transform, mut velocity, mut grounded, mut facing, mut jump_state)) =
        player_q.single_mut()
    else {
        return;
    };

    if keyboard.just_pressed(KeyCode::KeyR) {
        respawn_player(
            &mut transform,
            &mut velocity,
            &mut grounded,
            &mut facing,
            &mut jump_state,
            course.start,
            &mut completion,
        );
        save_status.message = Some("Respawned at start".to_string());
        save_status.timer = 1.5;
        return;
    }

    if transform.translation.y < FALL_LIMIT_Y {
        respawn_player(
            &mut transform,
            &mut velocity,
            &mut grounded,
            &mut facing,
            &mut jump_state,
            course.start,
            &mut completion,
        );
        save_status.message = Some("Missed the course. Respawned.".to_string());
        save_status.timer = 2.0;
        return;
    }

    let player_box = player_aabb(transform.translation);
    for object in &course.objects {
        let object_box = object_aabb(object.kind, object.cell);
        if !player_box.intersects(object_box) {
            continue;
        }

        if object.kind.is_hazard() {
            respawn_player(
                &mut transform,
                &mut velocity,
                &mut grounded,
                &mut facing,
                &mut jump_state,
                course.start,
                &mut completion,
            );
            save_status.message = Some("Hazard hit. Respawned.".to_string());
            save_status.timer = 2.0;
            return;
        }

        if object.kind.is_goal() && !completion.finished {
            completion.finished = true;
            velocity.0 = Vec3::ZERO;
            grounded.0 = true;
            jump_state.buffer_timer = 0.0;
            jump_state.coyote_timer = 0.0;
            save_status.message =
                Some("Level clear! Press R to run it again or Esc for menu.".to_string());
            save_status.timer = 6.0;
            return;
        }
    }
}

fn handle_restart(
    keyboard: Res<ButtonInput<KeyCode>>,
    course: Res<CourseState>,
    editor: Res<EditorState>,
    mut completion: ResMut<CompletionState>,
    mut player_q: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Grounded,
            &mut Facing,
            &mut JumpState,
        ),
        With<Player>,
    >,
) {
    if editor.active || !completion.finished || !keyboard.just_pressed(KeyCode::KeyR) {
        return;
    }

    let Ok((mut transform, mut velocity, mut grounded, mut facing, mut jump_state)) =
        player_q.single_mut()
    else {
        return;
    };
    respawn_player(
        &mut transform,
        &mut velocity,
        &mut grounded,
        &mut facing,
        &mut jump_state,
        course.start,
        &mut completion,
    );
}

fn try_start_jump(velocity: &mut Velocity, grounded: &mut Grounded, jump_state: &mut JumpState) {
    if jump_state.buffer_timer <= 0.0 {
        return;
    }
    if !grounded.0 && jump_state.coyote_timer <= 0.0 {
        return;
    }

    grounded.0 = false;
    velocity.0.y = JUMP_SPEED;
    jump_state.buffer_timer = 0.0;
    jump_state.coyote_timer = 0.0;
}

fn orient_player(transform: &mut Transform, facing: Vec3, dt: f32) {
    let horizontal_facing = Vec3::new(facing.x, 0.0, facing.z).normalize_or_zero();
    if horizontal_facing.length_squared() <= 0.01 {
        return;
    }

    let target_rotation = Quat::from_rotation_arc(Vec3::NEG_Z, horizontal_facing);
    transform.rotation = transform
        .rotation
        .slerp(target_rotation, (TURN_SPEED * dt).min(1.0));
}

fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= max_delta {
        target
    } else {
        current + delta.signum() * max_delta
    }
}

fn player_aabb(position: Vec3) -> crate::level::Aabb {
    crate::level::Aabb {
        min: position - PLAYER_HALF_EXTENTS,
        max: position + PLAYER_HALF_EXTENTS,
    }
}

fn resolve_axis_x(position: &mut Vec3, velocity: &mut Vec3, course: &CourseState) {
    for object in &course.objects {
        if !object.kind.is_solid() {
            continue;
        }
        let object_box = object_aabb(object.kind, object.cell);
        let player_box = player_aabb(*position);
        if !player_box.intersects(object_box) {
            continue;
        }

        if velocity.x > 0.0 {
            position.x = object_box.min.x - PLAYER_HALF_EXTENTS.x - RESOLVE_EPSILON;
        } else if velocity.x < 0.0 {
            position.x = object_box.max.x + PLAYER_HALF_EXTENTS.x + RESOLVE_EPSILON;
        }
        velocity.x = 0.0;
    }
}

fn resolve_axis_y(
    position: &mut Vec3,
    velocity: &mut Vec3,
    course: &CourseState,
    grounded: &mut bool,
) {
    for object in &course.objects {
        if !object.kind.is_solid() {
            continue;
        }
        let object_box = object_aabb(object.kind, object.cell);
        let player_box = player_aabb(*position);
        if !player_box.intersects(object_box) {
            continue;
        }

        if velocity.y > 0.0 {
            position.y = object_box.min.y - PLAYER_HALF_EXTENTS.y - RESOLVE_EPSILON;
            velocity.y = 0.0;
            continue;
        }

        if velocity.y <= 0.0 {
            position.y = object_box.max.y + PLAYER_HALF_EXTENTS.y + RESOLVE_EPSILON;
            if object.kind.is_bounce() {
                velocity.y = BOUNCE_SPEED;
                *grounded = false;
            } else {
                velocity.y = 0.0;
                *grounded = true;
            }
        }
    }
}

fn resolve_axis_z(position: &mut Vec3, velocity: &mut Vec3, course: &CourseState) {
    for object in &course.objects {
        if !object.kind.is_solid() {
            continue;
        }
        let object_box = object_aabb(object.kind, object.cell);
        let player_box = player_aabb(*position);
        if !player_box.intersects(object_box) {
            continue;
        }

        if velocity.z > 0.0 {
            position.z = object_box.min.z - PLAYER_HALF_EXTENTS.z - RESOLVE_EPSILON;
        } else if velocity.z < 0.0 {
            position.z = object_box.max.z + PLAYER_HALF_EXTENTS.z + RESOLVE_EPSILON;
        }
        velocity.z = 0.0;
    }
}

fn respawn_player(
    transform: &mut Transform,
    velocity: &mut Velocity,
    grounded: &mut Grounded,
    facing: &mut Facing,
    jump_state: &mut JumpState,
    start: IVec3,
    completion: &mut CompletionState,
) {
    transform.translation =
        spawn_point_to_world(start) + Vec3::new(0.0, PLAYER_HALF_EXTENTS.y + 0.05, 0.0);
    transform.rotation = Quat::IDENTITY;
    velocity.0 = Vec3::ZERO;
    grounded.0 = false;
    facing.0 = Vec3::NEG_Z;
    jump_state.coyote_timer = 0.0;
    jump_state.buffer_timer = 0.0;
    completion.finished = false;
}
