use bevy::prelude::*;
use crossbeam_channel::Receiver;
use gloo_net::http::Request;
use serde::{Deserialize, Serialize};

use crate::level::{CourseState, CurrentLevel, LevelData, SaveStatus, GAME_SLUG};
use crate::menu::MenuRoot;
use crate::AppState;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ApiLevelSummary {
    pub id: String,
    pub game: String,
    pub name: String,
    pub author: String,
    pub play_count: i32,
    pub featured: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ApiLevel {
    pub id: String,
    pub game: String,
    pub name: String,
    pub author: String,
    pub data: String,
    pub play_count: i32,
    pub featured: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
struct CreateLevelRequest<'a> {
    pub game: &'a str,
    pub name: &'a str,
    pub author: &'a str,
    pub data: &'a str,
}

#[derive(Serialize)]
struct UpdateLevelRequest<'a> {
    pub data: &'a str,
}

#[derive(Resource)]
pub struct ApiConfig {
    pub base_url: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        let origin = web_sys::window()
            .and_then(|window| window.location().origin().ok())
            .unwrap_or_else(|| "http://localhost:8080".to_string());
        Self { base_url: origin }
    }
}

#[derive(Resource)]
pub struct Username(pub String);

impl Default for Username {
    fn default() -> Self {
        let name = web_sys::window()
            .and_then(|window| window.location().search().ok())
            .and_then(|search| {
                web_sys::UrlSearchParams::new_with_str(&search)
                    .ok()
                    .and_then(|params| params.get("username"))
            })
            .unwrap_or_else(|| "Anonymous".to_string());
        Self(name)
    }
}

#[derive(Resource, Default)]
pub struct InitialLevel(pub Option<String>);

impl InitialLevel {
    fn from_url() -> Self {
        let level_id = web_sys::window()
            .and_then(|window| window.location().search().ok())
            .and_then(|search| {
                web_sys::UrlSearchParams::new_with_str(&search)
                    .ok()
                    .and_then(|params| params.get("level"))
            });
        Self(level_id)
    }
}

#[derive(Resource, Default, Clone, PartialEq)]
pub enum MenuLevelList {
    #[default]
    Loading,
    Loaded(Vec<ApiLevelSummary>),
    Error(String),
}

impl PartialEq for ApiLevelSummary {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Resource)]
pub struct PendingLevelList(pub Receiver<Result<Vec<ApiLevelSummary>, String>>);

#[derive(Resource)]
pub struct PendingLevelLoad(pub Receiver<Result<ApiLevel, String>>);

#[derive(Resource)]
pub struct PendingLevelSave(pub Receiver<Result<ApiLevel, String>>);

pub fn fetch_level_list(commands: &mut Commands, config: &ApiConfig) {
    let url = format!("{}/api/levels?game={}", config.base_url, GAME_SLUG);
    let (tx, rx) = crossbeam_channel::unbounded();
    commands.insert_resource(PendingLevelList(rx));
    commands.insert_resource(MenuLevelList::Loading);

    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let response = Request::get(&url)
                .send()
                .await
                .map_err(|error| format!("fetch error: {error}"))?;
            if !response.ok() {
                return Err(format!("HTTP {}", response.status()));
            }
            response
                .json::<Vec<ApiLevelSummary>>()
                .await
                .map_err(|error| format!("parse error: {error}"))
        }
        .await;
        let _ = tx.send(result);
    });
}

pub fn fetch_level(commands: &mut Commands, config: &ApiConfig, id: &str) {
    let url = format!("{}/api/levels/{}", config.base_url, id);
    let (tx, rx) = crossbeam_channel::unbounded();
    commands.insert_resource(PendingLevelLoad(rx));

    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let response = Request::get(&url)
                .send()
                .await
                .map_err(|error| format!("fetch error: {error}"))?;
            if !response.ok() {
                return Err(format!("HTTP {}", response.status()));
            }
            response
                .json::<ApiLevel>()
                .await
                .map_err(|error| format!("parse error: {error}"))
        }
        .await;
        let _ = tx.send(result);
    });
}

pub fn save_level_to_api(
    commands: &mut Commands,
    config: &ApiConfig,
    api_id: Option<&str>,
    ron_data: &str,
    username: &str,
) {
    let (tx, rx) = crossbeam_channel::unbounded();
    commands.insert_resource(PendingLevelSave(rx));

    let base_url = config.base_url.clone();
    let data = ron_data.to_string();
    let level_id = api_id.map(|id| id.to_string());
    let author = username.to_string();

    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let response = if let Some(id) = &level_id {
                let body = UpdateLevelRequest { data: &data };
                let json = serde_json::to_string(&body)
                    .map_err(|error| format!("serialize error: {error}"))?;
                Request::put(&format!("{}/api/levels/{}", base_url, id))
                    .header("Content-Type", "application/json")
                    .body(json)
                    .map_err(|error| format!("request error: {error}"))?
                    .send()
                    .await
                    .map_err(|error| format!("fetch error: {error}"))?
            } else {
                let body = CreateLevelRequest {
                    game: GAME_SLUG,
                    name: "Untitled Platformer",
                    author: &author,
                    data: &data,
                };
                let json = serde_json::to_string(&body)
                    .map_err(|error| format!("serialize error: {error}"))?;
                Request::post(&format!("{}/api/levels", base_url))
                    .header("Content-Type", "application/json")
                    .body(json)
                    .map_err(|error| format!("request error: {error}"))?
                    .send()
                    .await
                    .map_err(|error| format!("fetch error: {error}"))?
            };

            if !response.ok() {
                return Err(format!("HTTP {}", response.status()));
            }
            response
                .json::<ApiLevel>()
                .await
                .map_err(|error| format!("parse error: {error}"))
        }
        .await;
        let _ = tx.send(result);
    });
}

pub fn fire_play_count(config: &ApiConfig, id: &str) {
    let url = format!("{}/api/levels/{}/play", config.base_url, id);
    wasm_bindgen_futures::spawn_local(async move {
        let _ = Request::post(&url).send().await;
    });
}

fn poll_level_list(mut commands: Commands, pending: Option<Res<PendingLevelList>>) {
    let Some(pending) = pending else {
        return;
    };
    let Ok(result) = pending.0.try_recv() else {
        return;
    };
    commands.remove_resource::<PendingLevelList>();

    match result {
        Ok(levels) => {
            commands.insert_resource(MenuLevelList::Loaded(levels));
        }
        Err(error) => {
            commands.insert_resource(MenuLevelList::Error(error));
        }
    }
}

fn poll_level_load(
    mut commands: Commands,
    pending: Option<Res<PendingLevelLoad>>,
    mut course: ResMut<CourseState>,
    mut current_level: ResMut<CurrentLevel>,
) {
    let Some(pending) = pending else {
        return;
    };
    let Ok(result) = pending.0.try_recv() else {
        return;
    };
    commands.remove_resource::<PendingLevelLoad>();

    match result {
        Ok(api_level) => {
            current_level.api_id = Some(api_level.id);
            if let Ok(data) = ron::from_str::<LevelData>(&api_level.data) {
                *course = CourseState::from_level_data(&data);
            }
        }
        Err(error) => {
            error!("{error}");
        }
    }
}

fn poll_save_result(
    mut commands: Commands,
    pending: Option<Res<PendingLevelSave>>,
    mut current_level: ResMut<CurrentLevel>,
    mut save_status: ResMut<SaveStatus>,
) {
    let Some(pending) = pending else {
        return;
    };
    let Ok(result) = pending.0.try_recv() else {
        return;
    };
    commands.remove_resource::<PendingLevelSave>();

    match result {
        Ok(api_level) => {
            current_level.api_id = Some(api_level.id);
            save_status.message = Some("Saved!".to_string());
            save_status.timer = 2.0;
        }
        Err(error) => {
            save_status.message = Some(format!("Save failed: {error}"));
            save_status.timer = 4.0;
        }
    }
}

fn rebuild_menu_on_list_change(
    mut commands: Commands,
    list: Res<MenuLevelList>,
    root_q: Query<Entity, With<MenuRoot>>,
    current_level: Res<CurrentLevel>,
) {
    if !list.is_changed() {
        return;
    }

    for entity in root_q.iter() {
        commands.entity(entity).despawn();
    }
    crate::menu::spawn_menu_wasm(&mut commands, &current_level, &list);
}

fn on_enter_menu_fetch(mut commands: Commands, config: Res<ApiConfig>) {
    fetch_level_list(&mut commands, &config);
}

pub struct NetworkingPlugin;

impl Plugin for NetworkingPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(InitialLevel::from_url())
            .init_resource::<ApiConfig>()
            .init_resource::<Username>()
            .init_resource::<MenuLevelList>()
            .add_systems(OnEnter(AppState::Menu), on_enter_menu_fetch)
            .add_systems(
                Update,
                (
                    poll_level_list,
                    poll_level_load,
                    poll_save_result,
                    rebuild_menu_on_list_change.run_if(in_state(AppState::Menu)),
                ),
            );
    }
}
