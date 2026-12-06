use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    AppSystems, PausableSystems,
    game::{
        GameSystems,
        ghost::Ghost,
        player::Player,
        scene::{
            CurrentMansionLoad, RoomId, RootMarker, Wall,
            serialization::{
                GhostSpawnerConfig, MansionConfig, RoomConfig, TriggerConfig, TriggerTargetConfig,
                WallConfig,
            },
            transition::{TransitionTrigger, TransitionTriggerTarget, TriggerTargetName},
        },
    },
};

#[derive(Component, Debug, Clone)]
#[component(immutable)]
pub struct UpdateRoomGeometryMarker;

#[derive(Component, Debug, Clone)]
#[component(immutable)]
pub struct UnresolvedTargetMarker(pub String);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            update_room_geometry.run_if(any_with_component::<UpdateRoomGeometryMarker>),
            resolve_trigger_relationships.run_if(any_with_component::<UnresolvedTargetMarker>),
            handle_hot_reload,
        )
            .chain()
            .in_set(AppSystems::Update)
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );
}

fn update_room_geometry(
    mut commands: Commands,
    room_assets: Res<Assets<RoomConfig>>,
    update_rooms: Query<(Entity, &RoomId), With<UpdateRoomGeometryMarker>>,
    children_query: Query<&Children>,
    wall_query: Query<(), With<Wall>>,
    trigger_query: Query<(), With<TransitionTrigger>>,
    target_query: Query<(), With<TransitionTriggerTarget>>,
    ghost_query: Query<(), With<Ghost>>,
) {
    for (entity, &id) in update_rooms {
        let Some(config) = room_assets.get(*id) else {
            continue;
        };

        commands
            .entity(entity)
            .remove::<UpdateRoomGeometryMarker>()
            .insert_if_neq(Transform::from_translation(config.translation.extend(0.0)));

        sync_walls(
            &mut commands,
            entity,
            &config.walls,
            &children_query,
            wall_query,
        );
        sync_triggers(
            &mut commands,
            entity,
            &config.triggers,
            &children_query,
            trigger_query,
        );
        sync_trigger_targets(
            &mut commands,
            entity,
            &config.trigger_targets,
            &children_query,
            target_query,
        );
        sync_ghosts(
            &mut commands,
            entity,
            &config.ghost_spawners,
            &children_query,
            ghost_query,
        );
    }
}

fn collect_matching_children<F: bevy::ecs::query::QueryFilter>(
    container: Entity,
    children_query: &Query<&Children>,
    marker_query: Query<(), F>,
) -> Result<Vec<Entity>> {
    Ok(children_query
        .get(container)?
        .iter()
        .filter(|&child| marker_query.contains(child))
        .collect())
}

fn sync_walls(
    commands: &mut Commands,
    container: Entity,
    wall_configs: &[WallConfig],
    children_query: &Query<&Children>,
    wall_query: Query<(), With<Wall>>,
) {
    let Ok(existing) = collect_matching_children(container, children_query, wall_query) else {
        return;
    };
    for &extra in existing.iter().skip(wall_configs.len()) {
        commands.entity(extra).despawn();
    }

    for (i, cfg) in wall_configs.iter().enumerate() {
        let transform = Transform::from_translation(cfg.position.extend(0.0));
        let collider = Collider::cuboid(cfg.half_extents.x, cfg.half_extents.y);

        if let Some(&entity) = existing.get(i) {
            commands
                .entity(entity)
                .insert_if_neq(transform)
                .insert(collider);
        } else {
            commands.entity(container).with_children(|parent| {
                parent.spawn((Wall, collider, transform));
            });
        }
    }
}

fn sync_triggers(
    commands: &mut Commands,
    container: Entity,
    trigger_configs: &[TriggerConfig],
    children_query: &Query<&Children>,
    trigger_query: Query<(), With<TransitionTrigger>>,
) {
    let Ok(existing) = collect_matching_children(container, children_query, trigger_query) else {
        return;
    };
    for &extra in existing.iter().skip(trigger_configs.len()) {
        commands.entity(extra).despawn();
    }

    for (i, cfg) in trigger_configs.iter().enumerate() {
        let transform = Transform::from_translation(cfg.position.extend(0.0));
        let collider = Collider::cuboid(cfg.half_extents.x, cfg.half_extents.y);

        if let Some(&entity) = existing.get(i) {
            commands.entity(entity).insert_if_neq(transform).insert((
                Name::new(cfg.name.clone()),
                TriggerTargetName(cfg.target_name.clone()),
                UnresolvedTargetMarker(cfg.target_name.clone()),
                collider,
            ));
        } else {
            commands.entity(container).with_children(|parent| {
                parent.spawn((
                    Name::new(cfg.name.clone()),
                    TransitionTrigger(Entity::PLACEHOLDER),
                    TriggerTargetName(cfg.target_name.clone()),
                    UnresolvedTargetMarker(cfg.target_name.clone()),
                    collider,
                    transform,
                ));
            });
        }
    }
}

fn sync_trigger_targets(
    commands: &mut Commands,
    container: Entity,
    target_configs: &[TriggerTargetConfig],
    children_query: &Query<&Children>,
    target_query: Query<(), With<TransitionTriggerTarget>>,
) {
    let Ok(existing) = collect_matching_children(container, children_query, target_query) else {
        return;
    };
    for &extra in existing.iter().skip(target_configs.len()) {
        commands.entity(extra).despawn();
    }

    for (i, cfg) in target_configs.iter().enumerate() {
        let transform = Transform::from_translation(cfg.position.extend(0.0));
        if let Some(&entity) = existing.get(i) {
            commands
                .entity(entity)
                .insert_if_neq(transform)
                .insert(Name::new(cfg.name.clone()));
        } else {
            commands.entity(container).with_children(|parent| {
                parent.spawn((
                    Name::new(cfg.name.clone()),
                    TransitionTriggerTarget,
                    transform,
                ));
            });
        }
    }
}

fn sync_ghosts(
    commands: &mut Commands,
    container: Entity,
    spawner_configs: &[GhostSpawnerConfig],
    children_query: &Query<&Children>,
    ghost_query: Query<(), With<Ghost>>,
) {
    let Ok(existing) = collect_matching_children(container, children_query, ghost_query) else {
        return;
    };
    for &extra in existing.iter().skip(spawner_configs.len()) {
        commands.entity(extra).despawn();
    }

    for (i, cfg) in spawner_configs.iter().enumerate() {
        let transform = Transform::from_translation(cfg.position.extend(1.0));
        let mut waypoints = cfg.waypoints.clone();
        if waypoints.is_empty() {
            waypoints.push(cfg.position);
        }

        if let Some(&entity) = existing.get(i) {
            commands
                .entity(entity)
                .insert(transform)
                .insert(Ghost::with_waypoints(cfg.position, waypoints));
        } else {
            commands.entity(container).with_children(|parent| {
                parent.spawn((Ghost::with_waypoints(cfg.position, waypoints), transform));
            });
        }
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

fn handle_hot_reload(
    mut commands: Commands,
    mut state: ResMut<CurrentMansionLoad>,
    mut mansion_events: MessageReader<AssetEvent<MansionConfig>>,
    mut room_events: MessageReader<AssetEvent<RoomConfig>>,
    rooms_query: Query<(Entity, &RoomId)>,
    target_query: Query<(), With<TransitionTriggerTarget>>,
    mut transition_triggers: Query<(Entity, &mut TransitionTrigger)>,
) {
    let mansion_modified = mansion_events.read().any(
        |event| matches!(event, AssetEvent::Modified { id } if *id == state.mansion_handle.id()),
    );
    if mansion_modified {
        reload_mansion(&mut commands, &mut state);
        return;
    }

    let modified_rooms = mark_modified_rooms(&mut commands, &state, &mut room_events, &rooms_query);
    if modified_rooms > 0 {
        reset_broken_triggers(target_query, &mut transition_triggers);
    }
}

fn reload_mansion(commands: &mut Commands, state: &mut CurrentMansionLoad) {
    state.room_handles.clear();
    if let Some(root) = state.spawned_root.take() {
        commands.entity(root).despawn();
    }

    let new_root = commands.spawn(RootMarker).with_child(Player).id();
    state.spawned_root = Some(new_root);
}

fn mark_modified_rooms(
    commands: &mut Commands,
    state: &CurrentMansionLoad,
    room_events: &mut MessageReader<AssetEvent<RoomConfig>>,
    rooms_query: &Query<(Entity, &RoomId)>,
) -> usize {
    let mut count = 0;

    for event in room_events.read() {
        let AssetEvent::Modified { id } = event else {
            continue;
        };
        if !state.room_handles.iter().any(|h| h.id() == *id) {
            continue;
        }
        for (entity, room_id) in rooms_query {
            if **room_id == *id {
                commands.entity(entity).insert(UpdateRoomGeometryMarker);
                count += 1;
            }
        }
    }

    count
}

fn reset_broken_triggers(
    targets_query: Query<(), With<TransitionTriggerTarget>>,
    transition_triggers: &mut Query<(Entity, &mut TransitionTrigger)>,
) {
    for (_, mut trigger) in transition_triggers {
        if targets_query.get(trigger.0).is_err() {
            trigger.0 = Entity::PLACEHOLDER;
        }
    }
}
