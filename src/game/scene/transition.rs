use bevy::prelude::*;
use bevy_rapier2d::{prelude::*, rapier::geometry::CollisionEventFlags};

use crate::{
    AppSystems, PausableSystems,
    game::{
        GameSystems,
        collision_groups::{PLAYER, TRIGGER},
        player::Player,
    },
};

#[derive(Component, Debug, Clone, Copy, Reflect, FromTemplate)]
#[reflect(Component)]
#[require(
    Sensor,
    ActiveEvents::COLLISION_EVENTS,
    CollisionGroups::new(TRIGGER, PLAYER),
    SolverGroups::new(TRIGGER, Group::NONE)
)]
pub struct TransitionTrigger(#[entities] pub Entity);

#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct TriggerTargetName(pub String);

#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
#[require(Transform, Visibility)]
pub struct TransitionTriggerTarget;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        handle_room_transitions
            .in_set(AppSystems::Update)
            .in_set(PausableSystems)
            .in_set(GameSystems),
    );
}

fn handle_room_transitions(
    mut collision_events: MessageReader<CollisionEvent>,
    trigger_query: Query<&TransitionTrigger>,
    target_query: Query<&GlobalTransform, With<TransitionTriggerTarget>>,
    mut player_query: Query<(&mut Transform, &mut Velocity), With<Player>>,
) {
    for collision_event in collision_events.read() {
        let CollisionEvent::Started(entity1, entity2, flags) = collision_event else {
            continue;
        };
        if !flags.contains(CollisionEventFlags::SENSOR) {
            continue;
        }
        let (&TransitionTrigger(target_entity), potential_player) =
            if let Ok(trigger) = trigger_query.get(*entity1) {
                (trigger, *entity2)
            } else if let Ok(trigger) = trigger_query.get(*entity2) {
                (trigger, *entity1)
            } else {
                continue;
            };
        let Ok((mut player_transform, mut player_velocity)) =
            player_query.get_mut(potential_player)
        else {
            continue;
        };
        let Ok(target_gt) = target_query.get(target_entity) else {
            continue;
        };
        player_transform.translation = target_gt
            .translation()
            .with_z(player_transform.translation.z);
        player_velocity.linear = Vec2::ZERO;
    }
}
