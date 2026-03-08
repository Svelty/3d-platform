use bevy::prelude::*;

use crate::level::{CurrentLevel, EditorState, SaveStatus};
use crate::player::CompletionState;
use crate::AppState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, manage_hud.run_if(in_state(AppState::Playing)))
            .add_systems(OnExit(AppState::Playing), despawn_hud);
    }
}

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct HudText;

fn manage_hud(
    mut commands: Commands,
    editor: Res<EditorState>,
    save_status: Res<SaveStatus>,
    completion: Res<CompletionState>,
    current_level: Res<CurrentLevel>,
    root_q: Query<Entity, With<HudRoot>>,
    mut text_q: Query<&mut Text, With<HudText>>,
) {
    let mut text = if editor.active {
        format!(
            "-- EDITOR MODE --\nLevel: {}  Layer: {}  Brush: {}\n[1-8] Objects  [9] Spawn  [LMB] Place  [Del/MMB] Remove\n[RMB Drag] Move Camera  [WASD] Pan  [R/F] Raise/Lower  [PgUp/PgDn] Layer\n[F5] Save  [F9] Load  [Tab] Exit",
            current_level.slot.max(1),
            editor.active_layer,
            editor.selected.label(),
        )
    } else {
        "[WASD] Move  [Space] Jump  [RMB Drag] Orbit  [R] Respawn  [Tab] Editor  [Esc] Menu"
            .to_string()
    };

    if completion.finished {
        text.push_str("\nLEVEL CLEAR");
    }
    if let Some(message) = &save_status.message {
        text.push('\n');
        text.push_str(message);
    }

    if root_q.single().is_ok() {
        if let Ok(mut hud_text) = text_q.single_mut() {
            hud_text.0 = text;
        }
        return;
    }

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                max_width: Val::Px(520.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            HudRoot,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(text),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(Color::WHITE),
                HudText,
            ));
        });
}

fn despawn_hud(mut commands: Commands, root_q: Query<Entity, With<HudRoot>>) {
    for entity in root_q.iter() {
        commands.entity(entity).despawn();
    }
}
