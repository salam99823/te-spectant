use std::fs;

use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    dev_tools::scene_editor::{EditorState, EditorStatus},
    game::{
        ghost::Ghost,
        scene::{
            RoomHandle, Wall,
            deserialization::{
                GhostSpawnerConfig, RoomConfig, TriggerConfig, TriggerTargetConfig, WallConfig,
            },
            transition::{TransitionTrigger, TransitionTriggerTarget, TriggerTargetName},
        },
    },
};

pub(super) fn save_rooms_to_ron(
    mut state: ResMut<EditorState>,
    mut room_assets: ResMut<Assets<RoomConfig>>,
    asset_server: Res<AssetServer>,
    rooms_q: Query<(&RoomHandle, &Children)>,
    walls_q: Query<(&Transform, &Collider), With<Wall>>,
    triggers_q: Query<(&Name, &Transform, &Collider, &TriggerTargetName), With<TransitionTrigger>>,
    targets_q: Query<(&Name, &Transform), With<TransitionTriggerTarget>>,
    ghosts_q: Query<(&Transform, &Ghost)>,
) {
    let pretty = ron::ser::PrettyConfig::new()
        .depth_limit(3)
        .separate_tuple_members(true)
        .enumerate_arrays(false);
    let mut saved_count = 0;
    for (room, children) in &rooms_q {
        let Some(asset_path) = asset_server.get_path(room.id()) else {
            continue;
        };
        let Some(mut config) = room_assets.get_mut(room.id()) else {
            continue;
        };
        config.walls = children
            .iter()
            .filter_map(|child| walls_q.get(child).ok())
            .map(|(transform, collider)| {
                let half =
                    collider.as_cuboid().map(|c| c.half_extents()).unwrap_or(Vec2::splat(10.0));
                WallConfig {
                    half_extents: half.round(),
                    position: transform.translation.xy().round(),
                }
            })
            .collect();
        config.triggers = children
            .iter()
            .filter_map(|child| triggers_q.get(child).ok())
            .map(|(name, transform, collider, target)| {
                let half =
                    collider.as_cuboid().map(|c| c.half_extents()).unwrap_or(Vec2::splat(10.0));
                TriggerConfig {
                    name: name.as_str().to_string(),
                    target_name: target.0.clone(),
                    half_extents: half.round(),
                    position: transform.translation.xy().round(),
                }
            })
            .collect();
        config.trigger_targets = children
            .iter()
            .filter_map(|child| targets_q.get(child).ok())
            .map(|(name, transform)| TriggerTargetConfig {
                name: name.as_str().to_string(),
                position: transform.translation.xy().round(),
            })
            .collect();
        config.ghost_spawners = children
            .iter()
            .filter_map(|child| ghosts_q.get(child).ok())
            .map(|(transform, ghost)| GhostSpawnerConfig {
                position: transform.translation.xy().round(),
                waypoints: ghost.waypoints.iter().map(|wp| wp.round()).collect(),
            })
            .collect();
        let Ok(serialized) = ron::ser::to_string_pretty(config.into_inner(), pretty.clone()) else {
            continue;
        };
        let full_path = format!("assets/{}", asset_path.path().display());
        if fs::write(&full_path, serialized).is_ok() {
            saved_count += 1;
        }
    }
    state.status = Some(EditorStatus::Saved(saved_count));
}
