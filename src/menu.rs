#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
use crate::level::level_filename;
use crate::level::{CurrentLevel, EditorState};
use crate::AppState;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), spawn_menu)
            .add_systems(OnExit(AppState::Menu), despawn_menu)
            .add_systems(
                Update,
                (
                    menu_button_interaction.run_if(in_state(AppState::Menu)),
                    return_to_menu_on_esc.run_if(in_state(AppState::Playing)),
                ),
            );
    }
}

#[derive(Component)]
pub struct MenuRoot;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
enum MenuButton {
    Resume,
    PlayLevel(usize),
    NewLevel(usize),
}

#[cfg(not(target_arch = "wasm32"))]
fn scan_level_slots() -> Vec<usize> {
    let mut slots = vec![];
    let mut slot = 1usize;
    while Path::new(&level_filename(slot)).exists() {
        slots.push(slot);
        slot += 1;
    }
    slots
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_menu(mut commands: Commands, current_level: Res<CurrentLevel>) {
    let slots = scan_level_slots();
    let next_slot = slots.last().map(|slot| slot + 1).unwrap_or(1);
    let active_slot = current_level.slot;

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.95)),
            MenuRoot,
        ))
        .with_children(|parent| {
            spawn_title(parent);

            if active_slot > 0 {
                spawn_button(
                    parent,
                    &format!("Resume Level {active_slot}"),
                    Color::srgb(0.13, 0.28, 0.15),
                    Color::srgb(0.35, 0.7, 0.38),
                    MenuButton::Resume,
                );
            }

            for &slot in &slots {
                spawn_button(
                    parent,
                    &format!("Play Level {slot}"),
                    Color::srgb(0.18, 0.20, 0.27),
                    Color::srgb(0.42, 0.46, 0.58),
                    MenuButton::PlayLevel(slot),
                );
            }

            spawn_button(
                parent,
                &format!("New Level (slot {next_slot})"),
                Color::srgb(0.18, 0.20, 0.27),
                Color::srgb(0.42, 0.46, 0.58),
                MenuButton::NewLevel(next_slot),
            );
        });
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::type_complexity)]
fn menu_button_interaction(
    mut buttons: Query<
        (
            &Interaction,
            &MenuButton,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut current_level: ResMut<CurrentLevel>,
    mut editor: ResMut<EditorState>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for (interaction, button, mut background, mut border) in buttons.iter_mut() {
        match interaction {
            Interaction::Hovered => {
                *background = BackgroundColor(Color::srgb(0.28, 0.31, 0.40));
                *border = BorderColor::all(Color::srgb(0.78, 0.82, 0.92));
            }
            Interaction::None => {
                *background = BackgroundColor(Color::srgb(0.18, 0.20, 0.27));
                *border = BorderColor::all(Color::srgb(0.42, 0.46, 0.58));
            }
            Interaction::Pressed => match button {
                MenuButton::Resume => {
                    current_level.fresh_start = false;
                    next_state.set(AppState::Playing);
                }
                MenuButton::PlayLevel(slot) => {
                    current_level.slot = *slot;
                    current_level.fresh_start = true;
                    next_state.set(AppState::Playing);
                }
                MenuButton::NewLevel(slot) => {
                    current_level.slot = *slot;
                    current_level.fresh_start = true;
                    editor.open_on_enter = true;
                    next_state.set(AppState::Playing);
                }
            },
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Component)]
enum MenuButton {
    Resume,
    PlayLevel(String),
    NewLevel,
}

#[cfg(target_arch = "wasm32")]
fn spawn_menu(
    mut commands: Commands,
    mut current_level: ResMut<CurrentLevel>,
    list: Res<crate::networking::MenuLevelList>,
    mut initial_level: ResMut<crate::networking::InitialLevel>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if let Some(level_id) = initial_level.0.take() {
        current_level.api_id = Some(level_id);
        current_level.fresh_start = true;
        next_state.set(AppState::Playing);
        return;
    }
    spawn_menu_wasm(&mut commands, &current_level, &list);
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_menu_wasm(
    commands: &mut Commands,
    current_level: &CurrentLevel,
    list: &crate::networking::MenuLevelList,
) {
    use crate::networking::MenuLevelList;

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.95)),
            MenuRoot,
        ))
        .with_children(|parent| {
            spawn_title(parent);

            if current_level.api_id.is_some() {
                spawn_button(
                    parent,
                    "Resume",
                    Color::srgb(0.13, 0.28, 0.15),
                    Color::srgb(0.35, 0.7, 0.38),
                    MenuButton::Resume,
                );
            }

            match list {
                MenuLevelList::Loading => {
                    parent.spawn((
                        Text::new("Loading levels..."),
                        TextFont {
                            font_size: 18.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.72, 0.74, 0.80)),
                    ));
                }
                MenuLevelList::Error(error) => {
                    parent.spawn((
                        Text::new(format!("Error: {error}")),
                        TextFont {
                            font_size: 18.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.9, 0.36, 0.36)),
                    ));
                }
                MenuLevelList::Loaded(levels) => {
                    for level in levels {
                        let label = format!("{} (by {})", level.name, level.author);
                        spawn_button(
                            parent,
                            &label,
                            Color::srgb(0.18, 0.20, 0.27),
                            Color::srgb(0.42, 0.46, 0.58),
                            MenuButton::PlayLevel(level.id.clone()),
                        );
                    }
                }
            }

            spawn_button(
                parent,
                "New Level",
                Color::srgb(0.18, 0.20, 0.27),
                Color::srgb(0.42, 0.46, 0.58),
                MenuButton::NewLevel,
            );
        });
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::type_complexity)]
fn menu_button_interaction(
    mut buttons: Query<
        (
            &Interaction,
            &MenuButton,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut current_level: ResMut<CurrentLevel>,
    mut editor: ResMut<EditorState>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for (interaction, button, mut background, mut border) in buttons.iter_mut() {
        match interaction {
            Interaction::Hovered => {
                *background = BackgroundColor(Color::srgb(0.28, 0.31, 0.40));
                *border = BorderColor::all(Color::srgb(0.78, 0.82, 0.92));
            }
            Interaction::None => {
                *background = BackgroundColor(Color::srgb(0.18, 0.20, 0.27));
                *border = BorderColor::all(Color::srgb(0.42, 0.46, 0.58));
            }
            Interaction::Pressed => match button {
                MenuButton::Resume => {
                    current_level.fresh_start = false;
                    next_state.set(AppState::Playing);
                }
                MenuButton::PlayLevel(id) => {
                    current_level.api_id = Some(id.clone());
                    current_level.fresh_start = true;
                    next_state.set(AppState::Playing);
                }
                MenuButton::NewLevel => {
                    current_level.api_id = None;
                    current_level.fresh_start = true;
                    editor.open_on_enter = true;
                    next_state.set(AppState::Playing);
                }
            },
        }
    }
}

fn spawn_title(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Text::new("3D PLATFORMER"),
        TextFont {
            font_size: 52.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            margin: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
    ));
    parent.spawn((
        Text::new("Build and run your own obby-style levels"),
        TextFont {
            font_size: 18.0,
            ..default()
        },
        TextColor(Color::srgb(0.70, 0.72, 0.80)),
        Node {
            margin: UiRect::bottom(Val::Px(22.0)),
            ..default()
        },
    ));
}

fn spawn_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    bg: Color,
    border: Color,
    button: MenuButton,
) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(300.0),
                height: Val::Px(54.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            button,
        ))
        .with_children(|child| {
            child.spawn((
                Text::new(label),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}

fn despawn_menu(mut commands: Commands, root_q: Query<Entity, With<MenuRoot>>) {
    for entity in root_q.iter() {
        commands.entity(entity).despawn();
    }
}

fn return_to_menu_on_esc(
    keyboard: Res<ButtonInput<KeyCode>>,
    editor: Res<EditorState>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if editor.active {
        return;
    }
    if keyboard.just_pressed(KeyCode::Escape) {
        next_state.set(AppState::Menu);
    }
}
