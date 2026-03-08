use bevy::prelude::*;
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;

use crate::AppState;

#[cfg(target_arch = "wasm32")]
pub const GAME_SLUG: &str = "platformer";
pub const CELL_SIZE: f32 = 1.5;

pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CurrentLevel>()
            .insert_resource(CourseState::starter_course())
            .insert_resource(EditorState::default())
            .init_resource::<SaveStatus>()
            .add_systems(OnEnter(AppState::Playing), load_current_level_on_enter)
            .add_systems(Update, tick_save_status)
            .add_systems(
                Update,
                (save_level, load_level).run_if(in_state(AppState::Playing)),
            );
    }
}

#[derive(Resource, Default)]
pub struct CurrentLevel {
    pub slot: usize,
    pub fresh_start: bool,
    #[cfg(target_arch = "wasm32")]
    pub api_id: Option<String>,
}

#[derive(Resource, Default)]
pub struct SaveStatus {
    pub message: Option<String>,
    pub timer: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ObjectKind {
    Platform,
    Cube,
    BeamX,
    BeamZ,
    Pillar,
    Hazard,
    BouncePad,
    Goal,
}

impl ObjectKind {
    pub fn label(self) -> &'static str {
        match self {
            ObjectKind::Platform => "Platform 3x3",
            ObjectKind::Cube => "Cube 1x1",
            ObjectKind::BeamX => "Beam X",
            ObjectKind::BeamZ => "Beam Z",
            ObjectKind::Pillar => "Pillar",
            ObjectKind::Hazard => "Hazard",
            ObjectKind::BouncePad => "Bounce Pad",
            ObjectKind::Goal => "Goal",
        }
    }

    pub fn size_cells(self) -> IVec3 {
        match self {
            ObjectKind::Platform => IVec3::new(3, 1, 3),
            ObjectKind::Cube => IVec3::new(1, 1, 1),
            ObjectKind::BeamX => IVec3::new(3, 1, 1),
            ObjectKind::BeamZ => IVec3::new(1, 1, 3),
            ObjectKind::Pillar => IVec3::new(1, 3, 1),
            ObjectKind::Hazard => IVec3::new(1, 1, 1),
            ObjectKind::BouncePad => IVec3::new(1, 1, 1),
            ObjectKind::Goal => IVec3::new(2, 1, 2),
        }
    }

    pub fn is_goal(self) -> bool {
        matches!(self, ObjectKind::Goal)
    }

    pub fn is_hazard(self) -> bool {
        matches!(self, ObjectKind::Hazard)
    }

    pub fn is_bounce(self) -> bool {
        matches!(self, ObjectKind::BouncePad)
    }

    pub fn is_solid(self) -> bool {
        true
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CourseObjectData {
    pub kind: ObjectKind,
    pub cell: [i32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LevelData {
    pub start: [i32; 3],
    pub objects: Vec<CourseObjectData>,
}

#[derive(Clone, Debug)]
pub struct CourseObject {
    pub kind: ObjectKind,
    pub cell: IVec3,
}

#[derive(Resource, Clone, Debug)]
pub struct CourseState {
    pub start: IVec3,
    pub objects: Vec<CourseObject>,
}

impl CourseState {
    pub fn starter_course() -> Self {
        Self {
            start: IVec3::new(0, 1, 1),
            objects: vec![
                CourseObject {
                    kind: ObjectKind::Platform,
                    cell: IVec3::new(-1, 0, 0),
                },
                CourseObject {
                    kind: ObjectKind::Platform,
                    cell: IVec3::new(4, 0, -1),
                },
                CourseObject {
                    kind: ObjectKind::Cube,
                    cell: IVec3::new(9, 1, -2),
                },
                CourseObject {
                    kind: ObjectKind::BeamZ,
                    cell: IVec3::new(11, 2, -5),
                },
                CourseObject {
                    kind: ObjectKind::Hazard,
                    cell: IVec3::new(8, 0, -6),
                },
                CourseObject {
                    kind: ObjectKind::Cube,
                    cell: IVec3::new(11, 3, -9),
                },
                CourseObject {
                    kind: ObjectKind::BouncePad,
                    cell: IVec3::new(13, 3, -12),
                },
                CourseObject {
                    kind: ObjectKind::Platform,
                    cell: IVec3::new(12, 6, -15),
                },
                CourseObject {
                    kind: ObjectKind::Goal,
                    cell: IVec3::new(12, 7, -18),
                },
            ],
        }
    }

    pub fn from_level_data(data: &LevelData) -> Self {
        Self {
            start: IVec3::new(data.start[0], data.start[1], data.start[2]),
            objects: data
                .objects
                .iter()
                .map(|item| CourseObject {
                    kind: item.kind,
                    cell: IVec3::new(item.cell[0], item.cell[1], item.cell[2]),
                })
                .collect(),
        }
    }

    pub fn to_level_data(&self) -> LevelData {
        LevelData {
            start: [self.start.x, self.start.y, self.start.z],
            objects: self
                .objects
                .iter()
                .map(|item| CourseObjectData {
                    kind: item.kind,
                    cell: [item.cell.x, item.cell.y, item.cell.z],
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorBrush {
    Object(ObjectKind),
    Start,
}

impl EditorBrush {
    pub fn label(self) -> &'static str {
        match self {
            EditorBrush::Object(kind) => kind.label(),
            EditorBrush::Start => "Spawn Point",
        }
    }
}

#[derive(Resource)]
pub struct EditorState {
    pub active: bool,
    pub selected: EditorBrush,
    pub hovered: Option<IVec3>,
    pub active_layer: i32,
    pub open_on_enter: bool,
    pub focus: Vec3,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            active: false,
            selected: EditorBrush::Object(ObjectKind::Platform),
            hovered: None,
            active_layer: 0,
            open_on_enter: false,
            focus: Vec3::new(0.0, 4.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn intersects(self, other: Aabb) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }
}

pub fn grid_min_to_world(cell: IVec3) -> Vec3 {
    Vec3::new(
        cell.x as f32 * CELL_SIZE,
        cell.y as f32 * CELL_SIZE,
        cell.z as f32 * CELL_SIZE,
    )
}

pub fn object_size_world(kind: ObjectKind) -> Vec3 {
    kind.size_cells().as_vec3() * CELL_SIZE
}

pub fn object_center(kind: ObjectKind, cell: IVec3) -> Vec3 {
    grid_min_to_world(cell) + object_size_world(kind) * 0.5
}

pub fn spawn_point_to_world(spawn: IVec3) -> Vec3 {
    Vec3::new(
        (spawn.x as f32 + 0.5) * CELL_SIZE,
        spawn.y as f32 * CELL_SIZE,
        (spawn.z as f32 + 0.5) * CELL_SIZE,
    )
}

pub fn object_aabb(kind: ObjectKind, cell: IVec3) -> Aabb {
    let min = grid_min_to_world(cell);
    let max = min + object_size_world(kind);
    Aabb { min, max }
}

pub fn object_contains_cell(object: &CourseObject, cell: IVec3) -> bool {
    let size = object.kind.size_cells();
    cell.x >= object.cell.x
        && cell.x < object.cell.x + size.x
        && cell.y >= object.cell.y
        && cell.y < object.cell.y + size.y
        && cell.z >= object.cell.z
        && cell.z < object.cell.z + size.z
}

pub fn find_object_index_at_cell(course: &CourseState, cell: IVec3) -> Option<usize> {
    course
        .objects
        .iter()
        .position(|object| object_contains_cell(object, cell))
}

pub fn can_place_object(course: &CourseState, kind: ObjectKind, cell: IVec3) -> bool {
    can_place_object_in_iter(course.objects.iter(), kind, cell)
}

fn can_place_object_in_iter<'a>(
    objects: impl IntoIterator<Item = &'a CourseObject>,
    kind: ObjectKind,
    cell: IVec3,
) -> bool {
    let new_aabb = object_aabb(kind, cell);
    objects
        .into_iter()
        .all(|object| !new_aabb.intersects(object_aabb(object.kind, object.cell)))
}

pub fn can_place_goal(course: &CourseState, cell: IVec3) -> bool {
    let objects = course
        .objects
        .iter()
        .filter(|object| !object.kind.is_goal());
    can_place_object_in_iter(objects, ObjectKind::Goal, cell)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn level_filename(slot: usize) -> String {
    format!("level_{slot}.ron")
}

fn tick_save_status(time: Res<Time>, mut save_status: ResMut<SaveStatus>) {
    if save_status.message.is_none() {
        return;
    }
    save_status.timer -= time.delta_secs();
    if save_status.timer <= 0.0 {
        save_status.message = None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_current_level_on_enter(
    current_level: Res<CurrentLevel>,
    mut course: ResMut<CourseState>,
    mut save_status: ResMut<SaveStatus>,
) {
    if !current_level.fresh_start {
        return;
    }
    if current_level.slot == 0 {
        *course = CourseState::starter_course();
        return;
    }

    let filename = level_filename(current_level.slot);
    let Ok(contents) = fs::read_to_string(&filename) else {
        *course = CourseState::starter_course();
        save_status.message = Some(format!("Created starter layout for {filename}"));
        save_status.timer = 3.0;
        return;
    };

    let Ok(data) = ron::from_str::<LevelData>(&contents) else {
        *course = CourseState::starter_course();
        save_status.message = Some(format!("Failed to parse {filename}"));
        save_status.timer = 4.0;
        return;
    };

    *course = CourseState::from_level_data(&data);
    save_status.message = Some(format!("Loaded {filename}"));
    save_status.timer = 2.5;
}

#[cfg(target_arch = "wasm32")]
fn load_current_level_on_enter(
    mut commands: Commands,
    current_level: Res<CurrentLevel>,
    mut course: ResMut<CourseState>,
    config: Res<crate::networking::ApiConfig>,
) {
    if !current_level.fresh_start {
        return;
    }

    if let Some(ref id) = current_level.api_id {
        crate::networking::fetch_level(&mut commands, &config, id);
        crate::networking::fire_play_count(&config, id);
    } else {
        *course = CourseState::starter_course();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_level(
    keyboard: Res<ButtonInput<KeyCode>>,
    course: Res<CourseState>,
    current_level: Res<CurrentLevel>,
    editor: Res<EditorState>,
    mut save_status: ResMut<SaveStatus>,
) {
    if !editor.active || !keyboard.just_pressed(KeyCode::F5) {
        return;
    }

    let filename = level_filename(current_level.slot.max(1));
    let data = course.to_level_data();
    match ron::to_string(&data) {
        Ok(ron_data) => match fs::write(&filename, ron_data) {
            Ok(_) => {
                save_status.message = Some(format!("Saved {filename}"));
                save_status.timer = 2.0;
            }
            Err(error) => {
                save_status.message = Some(format!("Save failed: {error}"));
                save_status.timer = 4.0;
            }
        },
        Err(error) => {
            save_status.message = Some(format!("Serialize failed: {error}"));
            save_status.timer = 4.0;
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn save_level(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    course: Res<CourseState>,
    current_level: Res<CurrentLevel>,
    editor: Res<EditorState>,
    config: Res<crate::networking::ApiConfig>,
    username: Res<crate::networking::Username>,
    mut save_status: ResMut<SaveStatus>,
) {
    if !editor.active || !keyboard.just_pressed(KeyCode::F5) {
        return;
    }

    match ron::to_string(&course.to_level_data()) {
        Ok(ron_data) => {
            save_status.message = Some("Saving...".to_string());
            save_status.timer = 10.0;
            crate::networking::save_level_to_api(
                &mut commands,
                &config,
                current_level.api_id.as_deref(),
                &ron_data,
                &username.0,
            );
        }
        Err(error) => {
            save_status.message = Some(format!("Serialize failed: {error}"));
            save_status.timer = 4.0;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_level(
    keyboard: Res<ButtonInput<KeyCode>>,
    current_level: Res<CurrentLevel>,
    mut course: ResMut<CourseState>,
    mut save_status: ResMut<SaveStatus>,
) {
    if !keyboard.just_pressed(KeyCode::F9) {
        return;
    }

    let filename = level_filename(current_level.slot.max(1));
    let Ok(contents) = fs::read_to_string(&filename) else {
        save_status.message = Some(format!("No {filename} found"));
        save_status.timer = 3.0;
        return;
    };

    let Ok(data) = ron::from_str::<LevelData>(&contents) else {
        save_status.message = Some(format!("Failed to parse {filename}"));
        save_status.timer = 4.0;
        return;
    };

    *course = CourseState::from_level_data(&data);
    save_status.message = Some(format!("Reloaded {filename}"));
    save_status.timer = 2.0;
}

#[cfg(target_arch = "wasm32")]
fn load_level(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    current_level: Res<CurrentLevel>,
    config: Res<crate::networking::ApiConfig>,
) {
    if !keyboard.just_pressed(KeyCode::F9) {
        return;
    }

    let Some(ref id) = current_level.api_id else {
        return;
    };
    crate::networking::fetch_level(&mut commands, &config, id);
}
