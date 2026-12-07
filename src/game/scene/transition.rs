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

pub const PLAYER_START_TARGET: &str = "PlayerStart";

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        resolve_trigger_relationships
            .run_if(any_with_component::<UnresolvedTargetMarker>)
            .in_set(AppSystems::Update),
    );
    app.add_systems(
        Update,
        handle_room_transitions
            .in_set(AppSystems::Update)
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );
}

#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct TriggerTargetName(pub String);

#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
#[require(Transform, Visibility)]
#[component(immutable)]
pub struct TransitionTriggerTarget;

#[derive(Component, Debug, Clone)]
#[component(immutable)]
pub struct UnresolvedTargetMarker(pub String);

#[derive(Component, Debug, Clone, Copy, Reflect, FromTemplate)]
#[reflect(Component)]
#[require(
    Sensor,
    ActiveEvents::COLLISION_EVENTS,
    CollisionGroups::new(TRIGGER, PLAYER),
    SolverGroups::new(TRIGGER, Group::NONE)
)]
pub struct TransitionTrigger(#[entities] pub Entity);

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
        player_transform.translation =
            target_gt.translation().with_z(player_transform.translation.z);
        player_velocity.linear = Vec2::ZERO;
    }
}

fn resolve_trigger_relationships(
    mut commands: Commands,
    unresolved_query: Query<(Entity, &UnresolvedTargetMarker)>,
    targets_query: Query<
        (Entity, &Name),
        (
            With<TransitionTriggerTarget>,
            Without<UnresolvedTargetMarker>,
        ),
    >,
) {
    for (trigger_entity, unresolved) in &unresolved_query {
        for (target_entity, target_name) in &targets_query {
            if target_name.as_str() == unresolved.0.as_str() {
                commands
                    .entity(trigger_entity)
                    .insert(TransitionTrigger(target_entity))
                    .remove::<UnresolvedTargetMarker>();
                break;
            }
        }
    }
}
