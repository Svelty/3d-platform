use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

mod camera;
mod course;
mod editor;
mod hud;
mod level;
mod menu;
#[cfg(target_arch = "wasm32")]
mod networking;
mod player;

use camera::CameraPlugin;
use course::CoursePlugin;
use editor::EditorPlugin;
use hud::HudPlugin;
use level::LevelPlugin;
use menu::MenuPlugin;
use player::PlayerPlugin;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Menu,
    Playing,
}

fn main() {
    let mut app = App::new();

    app.insert_resource(ClearColor(Color::srgb(0.06, 0.08, 0.12)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "3D Platformer".into(),
                resolution: (1280u32, 720u32).into(),
                fit_canvas_to_parent: true,
                canvas: Some("#bevy".to_string()),
                ..default()
            }),
            ..default()
        }))
        .init_state::<AppState>()
        .add_plugins((
            CameraPlugin,
            CoursePlugin,
            LevelPlugin,
            PlayerPlugin,
            EditorPlugin,
            HudPlugin,
            MenuPlugin,
        ));

    #[cfg(target_arch = "wasm32")]
    app.add_plugins(networking::NetworkingPlugin);

    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, toggle_fullscreen);

    app.run();
}

#[cfg(not(target_arch = "wasm32"))]
fn toggle_fullscreen(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<&mut Window, With<PrimaryWindow>>,
) {
    if keyboard.just_pressed(KeyCode::F11) {
        let Ok(mut window) = query.single_mut() else {
            return;
        };
        window.mode = match window.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}
