use bevy::{ecs::query::QueryFilter, prelude::*, window::PrimaryWindow};
use bevy_inspector_egui::bevy_egui::EguiContexts;
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    MainCamera,
    dev_tools::scene_editor::{EditorAction, EditorState, EditorStatus},
    game::ghost::Ghost,
};

pub(super) fn cursor_world_pos(
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Vec2> {
    window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world_2d(camera_transform, cursor).ok())
}

pub(super) fn world_to_parent_local<F: QueryFilter>(
    transforms_q: &Query<&GlobalTransform, F>,
    world_pos: Vec2,
    parent: Entity,
) -> Option<Vec2> {
    let parent_gt = transforms_q.get(parent).ok()?;
    Some(parent_gt.affine().inverse().transform_point3(world_pos.extend(0.0)).xy())
}

pub fn select_target<T: Component>(
    mut state: ResMut<EditorState>,
    action: Single<&ActionState<EditorAction>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    targets_q: Query<
        (
            Entity,
            &Transform,
            &GlobalTransform,
            Option<&Collider>,
            &ChildOf,
        ),
        With<T>,
    >,
    parent_gt_q: Query<&GlobalTransform, Without<T>>,
    mut contexts: EguiContexts,
) {
    if action.just_released(&EditorAction::SelectOrDrag) {
        state.dragging = false;
    }

    if !action.just_pressed(&EditorAction::SelectOrDrag) {
        return;
    }

    if let Ok(ctx) = contexts.ctx_mut()
        && (ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui())
    {
        return;
    }

    let (camera, camera_transform) = *camera_q;
    let Some(world_cursor) = cursor_world_pos(&window, camera, camera_transform) else {
        return;
    };

    state.selected = None;
    let mut best_area = f32::INFINITY;

    for (entity, transform, target_gt, collider, child_of) in &targets_q {
        let half = collider
            .and_then(|c| c.as_cuboid())
            .map(|c| c.half_extents())
            .unwrap_or(Vec2::splat(16.0));

        let target_local =
            target_gt.affine().inverse().transform_point3(world_cursor.extend(0.0)).xy();

        let offset = target_local.abs();
        let area = half.x * half.y;

        if offset.x <= half.x && offset.y <= half.y && area < best_area {
            let Some(parent_local_cursor) =
                world_to_parent_local(&parent_gt_q, world_cursor, child_of.parent())
            else {
                continue;
            };
            best_area = area;
            state.selected = Some(entity);
            state.drag_offset = transform.translation.xy() - parent_local_cursor;
            state.dragging = true;
        }
    }
}

pub fn drag_selected<T: Component>(
    state: Res<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut targets_q: Query<(&mut Transform, &ChildOf), With<T>>,
    parent_gt_q: Query<&GlobalTransform, Without<T>>,
) {
    if !state.dragging {
        return;
    }
    let Some(selected) = state.selected else {
        return;
    };
    let Ok((mut transform, child_of)) = targets_q.get_mut(selected) else {
        return;
    };
    let (camera, camera_transform) = *camera_q;
    let Some(world_cursor) = cursor_world_pos(&window, camera, camera_transform) else {
        return;
    };
    let Some(parent_local_cursor) =
        world_to_parent_local(&parent_gt_q, world_cursor, child_of.parent())
    else {
        return;
    };

    let mut new_pos = parent_local_cursor + state.drag_offset;
    if state.snap_to_grid && state.grid_size != 0.0 {
        new_pos = (new_pos / state.grid_size).round() * state.grid_size;
    }
    transform.translation.x = new_pos.x.round();
    transform.translation.y = new_pos.y.round();
}

pub fn nudge_selected<T: Component>(
    state: Res<EditorState>,
    action: Single<&ActionState<EditorAction>>,
    mut targets_q: Query<&mut Transform, With<T>>,
) {
    let Some(selected) = state.selected else {
        return;
    };
    let Ok(mut transform) = targets_q.get_mut(selected) else {
        return;
    };

    let step = if action.pressed(&EditorAction::FastNudge) {
        10.0
    } else {
        1.0
    };

    let mut delta = Vec2::ZERO;
    if action.just_pressed(&EditorAction::NudgeUp) {
        delta.y += step;
    }
    if action.just_pressed(&EditorAction::NudgeDown) {
        delta.y -= step;
    }
    if action.just_pressed(&EditorAction::NudgeLeft) {
        delta.x -= step;
    }
    if action.just_pressed(&EditorAction::NudgeRight) {
        delta.x += step;
    }

    transform.translation += delta.extend(0.0);
}

pub fn duplicate_selected(
    mut commands: Commands,
    mut state: ResMut<EditorState>,
    transforms_q: Query<(&Transform, Option<&Name>, Option<&Ghost>)>,
) {
    let Some(selected) = state.selected else {
        return;
    };
    let Ok((&transform, name, ghost)) = transforms_q.get(selected) else {
        return;
    };

    let mut offset_transform = transform;
    offset_transform.translation += Vec3::new(16.0, -16.0, 0.0);

    let mut original_entity_commands = commands.entity(selected);
    let mut entity_commands = original_entity_commands.clone_and_spawn();
    entity_commands.insert(offset_transform);

    if let Some(ghost) = ghost {
        let mut new_ghost = ghost.clone();
        new_ghost.spawn_position = offset_transform.translation.xy();
        entity_commands.insert(new_ghost);
    }

    if let Some(name) = name {
        entity_commands.insert(Name::new(format!("{}Copy", name.as_str())));
    }

    state.selected = Some(entity_commands.id());
    state.status = Some(EditorStatus::Duplicated);
}

pub fn delete_selected(mut commands: Commands, mut state: ResMut<EditorState>) {
    let Some(selected) = state.selected.take() else {
        return;
    };
    commands.entity(selected).despawn();
    state.dragging = false;
    state.status = Some(EditorStatus::Deleted);
}

pub(super) fn draw_selection_gizmo<T: Component>(
    state: Res<EditorState>,
    targets_q: Query<(&Transform, &Collider, &ChildOf), With<T>>,
    parent_gt_q: Query<&GlobalTransform, Without<T>>,
    mut gizmos: Gizmos,
) {
    let Some(selected) = state.selected else {
        return;
    };
    let Ok((transform, collider, child_of)) = targets_q.get(selected) else {
        return;
    };
    let Ok(parent_gt) = parent_gt_q.get(child_of.parent()) else {
        return;
    };
    let Some(cuboid) = collider.as_cuboid() else {
        return;
    };
    let world_tf = parent_gt.mul_transform(*transform).compute_transform();
    let size = cuboid.half_extents() * 2.0 * world_tf.scale.xy();
    gizmos.rect_2d(
        Isometry2d::from_translation(world_tf.translation.xy()),
        size,
        Color::srgb(1.0, 0.9, 0.0),
    );
}
