use bevy::prelude::*;

use crate::level::{
    can_place_goal, can_place_object, find_object_index_at_cell, CourseObject, CourseState,
    EditorBrush, EditorState, ObjectKind, SaveStatus, CELL_SIZE,
};
use crate::player::{player_input, Player};
use crate::AppState;

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Playing), activate_editor_if_flagged)
            .add_systems(
                Update,
                (
                    editor_toggle,
                    editor_layer_input.run_if(editor_active),
                    editor_select_brush.run_if(editor_active),
                    editor_hover.run_if(editor_active),
                    editor_apply_brush.run_if(editor_active),
                )
                    .chain()
                    .before(player_input)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn editor_active(editor: Res<EditorState>) -> bool {
    editor.active
}

fn activate_editor_if_flagged(mut editor: ResMut<EditorState>) {
    if editor.open_on_enter {
        editor.active = true;
        editor.open_on_enter = false;
        editor.active_layer = 0;
        editor.hovered = None;
    }
}

fn editor_toggle(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut editor: ResMut<EditorState>,
    player_q: Query<&Transform, With<Player>>,
) {
    if !keyboard.just_pressed(KeyCode::Tab) {
        return;
    }

    editor.active = !editor.active;
    editor.hovered = None;

    if editor.active {
        if let Ok(player) = player_q.single() {
            editor.focus = player.translation;
            editor.active_layer = (player.translation.y / CELL_SIZE).floor() as i32;
        }
    }
}

fn editor_layer_input(keyboard: Res<ButtonInput<KeyCode>>, mut editor: ResMut<EditorState>) {
    if keyboard.just_pressed(KeyCode::PageUp) {
        editor.active_layer += 1;
    }
    if keyboard.just_pressed(KeyCode::PageDown) {
        editor.active_layer = (editor.active_layer - 1).max(0);
    }
}

fn editor_select_brush(keyboard: Res<ButtonInput<KeyCode>>, mut editor: ResMut<EditorState>) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        editor.selected = EditorBrush::Object(ObjectKind::Platform);
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        editor.selected = EditorBrush::Object(ObjectKind::Cube);
    } else if keyboard.just_pressed(KeyCode::Digit3) {
        editor.selected = EditorBrush::Object(ObjectKind::BeamX);
    } else if keyboard.just_pressed(KeyCode::Digit4) {
        editor.selected = EditorBrush::Object(ObjectKind::BeamZ);
    } else if keyboard.just_pressed(KeyCode::Digit5) {
        editor.selected = EditorBrush::Object(ObjectKind::Pillar);
    } else if keyboard.just_pressed(KeyCode::Digit6) {
        editor.selected = EditorBrush::Object(ObjectKind::Hazard);
    } else if keyboard.just_pressed(KeyCode::Digit7) {
        editor.selected = EditorBrush::Object(ObjectKind::BouncePad);
    } else if keyboard.just_pressed(KeyCode::Digit8) {
        editor.selected = EditorBrush::Object(ObjectKind::Goal);
    } else if keyboard.just_pressed(KeyCode::Digit9) {
        editor.selected = EditorBrush::Start;
    }
}

fn editor_hover(
    mut editor: ResMut<EditorState>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    window_q: Query<&Window>,
) {
    let hovered = (|| {
        let window = window_q.single().ok()?;
        let cursor = window.cursor_position()?;
        let (camera, camera_transform) = camera_q.single().ok()?;
        let point = cursor_to_layer(
            camera,
            camera_transform,
            cursor,
            editor.active_layer as f32 * CELL_SIZE,
        )?;
        Some(IVec3::new(
            (point.x / CELL_SIZE).floor() as i32,
            editor.active_layer,
            (point.z / CELL_SIZE).floor() as i32,
        ))
    })();

    editor.hovered = hovered;
}

fn editor_apply_brush(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut course: ResMut<CourseState>,
    editor: Res<EditorState>,
    mut save_status: ResMut<SaveStatus>,
) {
    let Some(hovered) = editor.hovered else {
        return;
    };

    if mouse.just_pressed(MouseButton::Left) {
        match editor.selected {
            EditorBrush::Start => {
                course.start = hovered;
                save_status.message = Some("Updated spawn point".to_string());
                save_status.timer = 1.5;
            }
            EditorBrush::Object(kind) => {
                let can_place = if kind.is_goal() {
                    can_place_goal(&course, hovered)
                } else {
                    can_place_object(&course, kind, hovered)
                };

                if !can_place {
                    save_status.message =
                        Some("Blocked: that space is already occupied".to_string());
                    save_status.timer = 2.0;
                    return;
                }

                if kind.is_goal() {
                    course.objects.retain(|object| !object.kind.is_goal());
                }
                course.objects.push(CourseObject {
                    kind,
                    cell: hovered,
                });
            }
        }
    }

    if keyboard.just_pressed(KeyCode::Delete)
        || keyboard.just_pressed(KeyCode::Backspace)
        || mouse.just_pressed(MouseButton::Middle)
    {
        if let Some(index) = find_object_index_at_cell(&course, hovered) {
            course.objects.remove(index);
        }
    }
}

fn cursor_to_layer(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    cursor: Vec2,
    y: f32,
) -> Option<Vec3> {
    let ray = camera.viewport_to_world(camera_transform, cursor).ok()?;
    let direction = ray.direction.as_vec3();
    if direction.y == 0.0 {
        return None;
    }
    let t = (y - ray.origin.y) / direction.y;
    if t < 0.0 {
        return None;
    }
    Some(ray.origin + direction * t)
}
