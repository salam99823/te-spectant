use std::cmp::Ordering;

use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    AppSystems, MainCamera, PausableSystems,
    game::{FixedGameSystems, GameSystems},
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        apply_movement.in_set(FixedGameSystems).in_set(PausableSystems),
    );
    app.add_systems(
        Update,
        camera_follow_system
            .in_set(AppSystems::Update)
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
#[reflect(Component)]
#[component(immutable)]
pub struct CameraFollowTarget;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
#[reflect(Component)]
pub enum FacingDirection {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

impl FacingDirection {
    pub fn from_vec2(dir: Vec2) -> Self {
        match (dir.x.total_cmp(&0.0), dir.y.total_cmp(&0.0)) {
            (_, Ordering::Less) => Self::Down,
            (_, Ordering::Greater) => Self::Up,
            (Ordering::Less, _) => Self::Left,
            (Ordering::Greater, _) => Self::Right,
            _ => Self::Down,
        }
    }

    pub fn atlas_row_offset(self) -> usize {
        match self {
            Self::Down => 0,
            Self::Left => 3,
            Self::Right => 6,
            Self::Up => 9,
        }
    }
}

#[derive(Component, Reflect)]
#[reflect(Component)]
#[require(
    Velocity,
    ExternalForce,
    FacingDirection,
    LockedAxes::ROTATION_LOCKED_Z,
    Damping {
        linear_damping: 4.0,
        angular_damping: 0.0
    }
)]
pub struct MovementController {
    pub intent: Vec2,
    pub max_speed: f32,
    pub acceleration: f32,
}

impl Default for MovementController {
    fn default() -> Self {
        Self {
            intent: Vec2::ZERO,
            max_speed: 300.0,
            acceleration: 2000.0,
        }
    }
}

pub(crate) fn reset_camera_position(mut camera: Single<&mut Transform, With<MainCamera>>) {
    camera.translation.x = 0.0;
    camera.translation.y = 0.0;
}

fn apply_movement(
    time: Res<Time>,
    mut movement_query: Query<(
        &MovementController,
        &Velocity,
        &ReadMassProperties,
        &mut ExternalForce,
    )>,
) {
    for (controller, velocity, mass_properties, mut external_force) in &mut movement_query {
        let desired_velocity = controller.intent * controller.max_speed;
        let velocity_diff = desired_velocity - velocity.linear;
        if velocity_diff.length_squared() < 500. {
            external_force.force = Vec2::ZERO;
            continue;
        }
        let acceleration =
            (velocity_diff / time.delta_secs()).clamp_length_max(controller.acceleration);
        external_force.force = acceleration * mass_properties.get().mass;
    }
}

pub fn camera_follow_system(
    time: Res<Time>,
    target_transform: Query<&GlobalTransform, With<CameraFollowTarget>>,
    mut camera_query: Query<&mut Transform, (With<MainCamera>, Without<CameraFollowTarget>)>,
) {
    if let (Ok(target), Ok(mut camera_transform)) = (
        target_transform.single().map(|t| t.translation().xy()),
        camera_query.single_mut(),
    ) {
        let current = camera_transform.translation.xy();
        if current.distance(target) > 10.0 {
            let lerped = Vec2::lerp(current, target, 1.0 - (-4.0 * time.delta_secs()).exp());
            camera_transform.translation = lerped.extend(camera_transform.translation.z);
        }
    }
}
