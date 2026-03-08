use bevy::prelude::*;

use crate::level::{
    can_place_goal, can_place_object, object_center, spawn_point_to_world, CourseState,
    EditorBrush, EditorState, ObjectKind,
};

pub struct CoursePlugin;

impl Plugin for CoursePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_environment)
            .add_systems(Update, (sync_course_visuals, sync_editor_preview));
    }
}

#[derive(Component)]
struct CourseVisual;

#[derive(Component)]
struct EditorPreview;

#[derive(Resource)]
struct CourseMeshes {
    platform: Handle<Mesh>,
    cube: Handle<Mesh>,
    beam_x: Handle<Mesh>,
    beam_z: Handle<Mesh>,
    pillar: Handle<Mesh>,
    hazard: Handle<Mesh>,
    bounce: Handle<Mesh>,
    goal: Handle<Mesh>,
    marker: Handle<Mesh>,
}

impl CourseMeshes {
    fn mesh_for_kind(&self, kind: ObjectKind) -> Handle<Mesh> {
        match kind {
            ObjectKind::Platform => self.platform.clone(),
            ObjectKind::Cube => self.cube.clone(),
            ObjectKind::BeamX => self.beam_x.clone(),
            ObjectKind::BeamZ => self.beam_z.clone(),
            ObjectKind::Pillar => self.pillar.clone(),
            ObjectKind::Hazard => self.hazard.clone(),
            ObjectKind::BouncePad => self.bounce.clone(),
            ObjectKind::Goal => self.goal.clone(),
        }
    }
}

#[derive(Resource)]
struct CourseMaterials {
    platform: Handle<StandardMaterial>,
    cube: Handle<StandardMaterial>,
    beam: Handle<StandardMaterial>,
    pillar: Handle<StandardMaterial>,
    hazard: Handle<StandardMaterial>,
    bounce: Handle<StandardMaterial>,
    goal: Handle<StandardMaterial>,
    start: Handle<StandardMaterial>,
    preview_valid: Handle<StandardMaterial>,
    preview_invalid: Handle<StandardMaterial>,
}

impl CourseMaterials {
    fn material_for_kind(&self, kind: ObjectKind) -> Handle<StandardMaterial> {
        match kind {
            ObjectKind::Platform => self.platform.clone(),
            ObjectKind::Cube => self.cube.clone(),
            ObjectKind::BeamX | ObjectKind::BeamZ => self.beam.clone(),
            ObjectKind::Pillar => self.pillar.clone(),
            ObjectKind::Hazard => self.hazard.clone(),
            ObjectKind::BouncePad => self.bounce.clone(),
            ObjectKind::Goal => self.goal.clone(),
        }
    }
}

fn setup_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn(AmbientLight {
        color: Color::WHITE,
        brightness: 420.0,
        ..default()
    });

    #[cfg(target_arch = "wasm32")]
    let dir_light = DirectionalLight {
        illuminance: 9000.0,
        shadows_enabled: false,
        ..default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let dir_light = DirectionalLight {
        illuminance: 9000.0,
        shadows_enabled: true,
        ..default()
    };
    commands.spawn((
        dir_light,
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.7, 0.0)),
    ));

    let abyss_mesh = meshes.add(Cuboid::new(300.0, 2.0, 300.0));
    let abyss_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.05, 0.07),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(abyss_mesh),
        MeshMaterial3d(abyss_material),
        Transform::from_xyz(0.0, -4.5, 0.0),
    ));

    let platform_mesh = meshes.add(Cuboid::new(4.5, 1.5, 4.5));
    let cube_mesh = meshes.add(Cuboid::new(1.5, 1.5, 1.5));
    let beam_x_mesh = meshes.add(Cuboid::new(4.5, 1.5, 1.5));
    let beam_z_mesh = meshes.add(Cuboid::new(1.5, 1.5, 4.5));
    let pillar_mesh = meshes.add(Cuboid::new(1.5, 4.5, 1.5));
    let goal_mesh = meshes.add(Cuboid::new(3.0, 1.5, 3.0));
    let marker_mesh = meshes.add(Sphere::new(0.45));

    commands.insert_resource(CourseMeshes {
        platform: platform_mesh,
        cube: cube_mesh.clone(),
        beam_x: beam_x_mesh,
        beam_z: beam_z_mesh,
        pillar: pillar_mesh,
        hazard: cube_mesh.clone(),
        bounce: cube_mesh,
        goal: goal_mesh,
        marker: marker_mesh,
    });

    commands.insert_resource(CourseMaterials {
        platform: materials.add(StandardMaterial {
            base_color: Color::srgb(0.81, 0.75, 0.62),
            perceptual_roughness: 0.92,
            ..default()
        }),
        cube: materials.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.72, 0.78),
            perceptual_roughness: 0.75,
            ..default()
        }),
        beam: materials.add(StandardMaterial {
            base_color: Color::srgb(0.56, 0.66, 0.83),
            metallic: 0.05,
            ..default()
        }),
        pillar: materials.add(StandardMaterial {
            base_color: Color::srgb(0.58, 0.48, 0.75),
            ..default()
        }),
        hazard: materials.add(StandardMaterial {
            base_color: Color::srgb(0.86, 0.18, 0.12),
            emissive: Color::srgb(0.35, 0.04, 0.02).into(),
            ..default()
        }),
        bounce: materials.add(StandardMaterial {
            base_color: Color::srgb(0.12, 0.72, 0.88),
            emissive: Color::srgb(0.08, 0.18, 0.22).into(),
            ..default()
        }),
        goal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.92, 0.46),
            emissive: Color::srgb(0.12, 0.38, 0.14).into(),
            ..default()
        }),
        start: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.94, 0.36),
            emissive: Color::srgb(0.3, 0.25, 0.04).into(),
            ..default()
        }),
        preview_valid: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.94, 0.36, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        preview_invalid: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.18, 0.18, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    });
}

fn sync_course_visuals(
    mut commands: Commands,
    course: Res<CourseState>,
    meshes: Res<CourseMeshes>,
    materials: Res<CourseMaterials>,
    visual_q: Query<Entity, With<CourseVisual>>,
) {
    if !course.is_changed() {
        return;
    }

    for entity in visual_q.iter() {
        commands.entity(entity).despawn();
    }

    for object in &course.objects {
        commands.spawn((
            Mesh3d(meshes.mesh_for_kind(object.kind)),
            MeshMaterial3d(materials.material_for_kind(object.kind)),
            Transform::from_translation(object_center(object.kind, object.cell)),
            CourseVisual,
        ));

        if object.kind.is_goal() {
            let goal_marker_pos =
                object_center(object.kind, object.cell) + Vec3::new(0.0, 1.75, 0.0);
            commands.spawn((
                Mesh3d(meshes.marker.clone()),
                MeshMaterial3d(materials.goal.clone()),
                Transform::from_translation(goal_marker_pos),
                CourseVisual,
            ));
        }
    }

    commands.spawn((
        Mesh3d(meshes.marker.clone()),
        MeshMaterial3d(materials.start.clone()),
        Transform::from_translation(spawn_point_to_world(course.start) + Vec3::new(0.0, 0.8, 0.0)),
        CourseVisual,
    ));
}

fn sync_editor_preview(
    mut commands: Commands,
    editor: Res<EditorState>,
    course: Res<CourseState>,
    meshes: Res<CourseMeshes>,
    materials: Res<CourseMaterials>,
    mut preview_q: Query<
        (
            Entity,
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Transform,
        ),
        With<EditorPreview>,
    >,
) {
    if !editor.active {
        for (entity, _, _, _) in preview_q.iter_mut() {
            commands.entity(entity).despawn();
        }
        return;
    }

    let Some(hovered) = editor.hovered else {
        for (entity, _, _, _) in preview_q.iter_mut() {
            commands.entity(entity).despawn();
        }
        return;
    };

    let (mesh, transform, is_valid) = match editor.selected {
        EditorBrush::Start => (
            meshes.marker.clone(),
            Transform::from_translation(spawn_point_to_world(hovered) + Vec3::new(0.0, 0.8, 0.0)),
            true,
        ),
        EditorBrush::Object(kind) => {
            let valid = if kind.is_goal() {
                can_place_goal(&course, hovered)
            } else {
                can_place_object(&course, kind, hovered)
            };
            (
                meshes.mesh_for_kind(kind),
                Transform::from_translation(object_center(kind, hovered)),
                valid,
            )
        }
    };
    let preview_material = if is_valid {
        materials.preview_valid.clone()
    } else {
        materials.preview_invalid.clone()
    };

    if let Ok((_, mut current_mesh, mut current_mat, mut current_transform)) =
        preview_q.single_mut()
    {
        current_mesh.0 = mesh;
        current_mat.0 = preview_material;
        *current_transform = transform;
        return;
    }

    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(preview_material),
        transform,
        EditorPreview,
    ));
}
