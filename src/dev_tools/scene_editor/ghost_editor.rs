use bevy::{prelude::*, window::PrimaryWindow};
use bevy_inspector_egui::bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use bevy_rapier2d::dynamics::Velocity;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    AppSystems, MainCamera, PausableSystems,
    dev_tools::scene_editor::{
        EditorAction, EditorMode, EditorState, NoclipState, closest_room_to_camera,
        cursor_world_pos, draw_checkbox_controls, draw_status_footer, world_to_parent_local,
    },
    game::{GameSystems, ghost::Ghost, movement::MovementController, scene::RoomId},
    screens::Screen,
};

#[derive(Resource, Default)]
struct SpawnerEditorState {
    selected_waypoint: Option<(Entity, usize)>,
    dragging_waypoint: bool,
    drag_offset: Vec2,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<SpawnerEditorState>()
        .add_systems(
            Update,
            (
                pick_spawner_or_waypoint,
                drag_spawner_or_waypoint,
                nudge_spawner_or_waypoint,
                draw_spawner_gizmos,
            )
                .chain()
                .run_if(in_state(EditorMode::Ghost))
                .in_set(AppSystems::Update)
                .in_set(GameSystems)
                .in_set(PausableSystems),
        )
        .add_systems(
            EguiPrimaryContextPass,
            spawner_editor_ui
                .run_if(in_state(Screen::Gameplay).and_then(in_state(EditorMode::Ghost))),
        )
        .add_systems(OnEnter(EditorMode::Ghost), reset_ghosts_to_spawn)
        .add_systems(
            OnExit(EditorMode::Ghost),
            |mut sp_state: ResMut<SpawnerEditorState>| {
                sp_state.selected_waypoint = None;
                sp_state.dragging_waypoint = false;
            },
        );
}

fn reset_ghosts_to_spawn(
    mut ghosts_q: Query<(
        &mut Transform,
        &mut MovementController,
        &mut Velocity,
        &Ghost,
    )>,
) {
    for (mut transform, mut controller, mut velocity, ghost) in &mut ghosts_q {
        controller.intent = Vec2::ZERO;
        velocity.linear = Vec2::ZERO;
        transform.translation.x = ghost.spawn_position.x;
        transform.translation.y = ghost.spawn_position.y;
    }
}

fn pick_spawner_or_waypoint(
    mut state: ResMut<EditorState>,
    mut sp_state: ResMut<SpawnerEditorState>,
    action: Single<&ActionState<EditorAction>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut contexts: EguiContexts,
    ghosts_q: Query<(Entity, &Transform, &GlobalTransform, &Ghost, &ChildOf)>,
    rooms_q: Query<&GlobalTransform, (With<RoomId>, Without<Ghost>)>,
) {
    if action.just_released(&EditorAction::SelectOrDrag) {
        state.dragging = false;
        sp_state.dragging_waypoint = false;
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

    for (ghost_entity, _, _, ghost, child_of) in &ghosts_q {
        let Ok(room_gt) = rooms_q.get(child_of.parent()) else {
            continue;
        };
        let Some(local_cursor) = world_to_parent_local(world_cursor, child_of.parent(), &rooms_q)
        else {
            continue;
        };

        for (idx, &wp) in ghost.waypoints.iter().enumerate() {
            let wp_world = room_gt.transform_point(wp.extend(0.0)).xy();
            if wp_world.distance(world_cursor) <= 18.0 {
                state.selected = Some(ghost_entity);
                state.dragging = false;
                sp_state.selected_waypoint = Some((ghost_entity, idx));
                sp_state.dragging_waypoint = true;
                sp_state.drag_offset = wp - local_cursor;
                return;
            }
        }
    }

    state.selected = None;
    sp_state.selected_waypoint = None;

    for (ghost_entity, transform, ghost_gt, _, child_of) in &ghosts_q {
        if ghost_gt.translation().xy().distance(world_cursor) <= 32.0 {
            let Some(local_cursor) =
                world_to_parent_local(world_cursor, child_of.parent(), &rooms_q)
            else {
                continue;
            };
            state.selected = Some(ghost_entity);
            state.drag_offset = transform.translation.xy() - local_cursor;
            state.dragging = true;
            return;
        }
    }
}

fn drag_spawner_or_waypoint(
    state: Res<EditorState>,
    sp_state: Res<SpawnerEditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut ghosts_q: Query<(&mut Transform, &mut Ghost, &ChildOf)>,
    rooms_q: Query<&GlobalTransform, (With<RoomId>, Without<Ghost>)>,
) {
    let (camera, camera_transform) = *camera_q;
    let Some(world_cursor) = cursor_world_pos(&window, camera, camera_transform) else {
        return;
    };

    if sp_state.dragging_waypoint
        && let Some((ghost_entity, idx)) = sp_state.selected_waypoint
        && let Ok((_, mut ghost, child_of)) = ghosts_q.get_mut(ghost_entity)
        && let Some(local_cursor) = world_to_parent_local(world_cursor, child_of.parent(), &rooms_q)
        && let Some(wp) = ghost.waypoints.get_mut(idx)
    {
        let mut pos = local_cursor + sp_state.drag_offset;
        if state.snap_to_grid && state.grid_size != 0.0 {
            pos = (pos / state.grid_size).round() * state.grid_size;
        }
        *wp = pos.round();
        return;
    }

    if state.dragging
        && let Some(ghost_entity) = state.selected
        && let Ok((mut transform, mut ghost, child_of)) = ghosts_q.get_mut(ghost_entity)
        && let Some(local_cursor) = world_to_parent_local(world_cursor, child_of.parent(), &rooms_q)
    {
        let mut pos = local_cursor + state.drag_offset;
        if state.snap_to_grid && state.grid_size != 0.0 {
            pos = (pos / state.grid_size).round() * state.grid_size;
        }
        transform.translation.x = pos.x.round();
        transform.translation.y = pos.y.round();
        ghost.spawn_position = transform.translation.xy();
    }
}

fn nudge_spawner_or_waypoint(
    state: Res<EditorState>,
    sp_state: Res<SpawnerEditorState>,
    action: Single<&ActionState<EditorAction>>,
    mut ghosts_q: Query<(&mut Transform, &mut Ghost)>,
) {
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
    if delta == Vec2::ZERO {
        return;
    }

    if let Some((ghost_entity, idx)) = sp_state.selected_waypoint
        && let Ok((_, mut ghost)) = ghosts_q.get_mut(ghost_entity)
        && let Some(wp) = ghost.waypoints.get_mut(idx)
    {
        *wp += delta;
        return;
    }

    if let Some(ghost_entity) = state.selected
        && let Ok((mut transform, mut ghost)) = ghosts_q.get_mut(ghost_entity)
    {
        transform.translation += delta.extend(0.0);
        ghost.spawn_position = transform.translation.xy();
    }
}

fn draw_spawner_gizmos(
    state: Res<EditorState>,
    sp_state: Res<SpawnerEditorState>,
    mut gizmos: Gizmos,
    ghosts_q: Query<(Entity, &GlobalTransform, &Ghost, &ChildOf)>,
    rooms_q: Query<&GlobalTransform, (With<RoomId>, Without<Ghost>)>,
) {
    for (ghost_entity, ghost_gt, ghost, child_of) in &ghosts_q {
        let Ok(room_gt) = rooms_q.get(child_of.parent()) else {
            continue;
        };
        let ghost_pos = ghost_gt.translation().xy();
        let is_selected = state.selected == Some(ghost_entity);

        gizmos.circle_2d(
            Isometry2d::from_translation(ghost_pos),
            if is_selected { 32.0 } else { 24.0 },
            if is_selected {
                Color::srgb(1.0, 0.9, 0.0)
            } else {
                Color::srgb(0.8, 0.3, 1.0)
            },
        );

        let world_wps: Vec<Vec2> = ghost
            .waypoints
            .iter()
            .map(|wp| room_gt.transform_point(wp.extend(0.0)).xy())
            .collect();

        for (i, &wp_world) in world_wps.iter().enumerate() {
            let wp_selected = sp_state.selected_waypoint == Some((ghost_entity, i));
            gizmos.rect_2d(
                Isometry2d::new(wp_world, Rot2::radians(std::f32::consts::FRAC_PI_4)),
                Vec2::splat(if wp_selected { 22.0 } else { 14.0 }),
                if wp_selected {
                    Color::srgb(1.0, 0.9, 0.0)
                } else {
                    Color::srgb(1.0, 0.5, 0.1)
                },
            );

            let next_world = world_wps[(i + 1) % world_wps.len()];
            gizmos.line_2d(wp_world, next_world, Color::srgba(1.0, 0.5, 0.1, 0.6));
        }

        if let Some(&first_wp) = world_wps.first() {
            gizmos.line_2d(ghost_pos, first_wp, Color::srgba(0.8, 0.3, 1.0, 0.5));
        }
    }
}

fn spawner_editor_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut sp_state: ResMut<SpawnerEditorState>,
    mut noclip: ResMut<NoclipState>,
    camera_q: Single<&GlobalTransform, With<MainCamera>>,
    mut ghosts_q: Query<(&mut Transform, &mut Ghost, &ChildOf)>,
    rooms_q: Query<(Entity, &Name, &GlobalTransform), (With<RoomId>, Without<Ghost>)>,
    mut commands: Commands,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut room_list: Vec<(Entity, String)> = rooms_q
        .iter()
        .map(|(e, n, _)| (e, n.as_str().to_string()))
        .collect();
    room_list.sort_by(|a, b| a.1.cmp(&b.1));

    let active_room =
        closest_room_to_camera(&camera_q, &rooms_q).or_else(|| room_list.first().cloned());

    egui::Window::new("Ghost Spawner Editor (F4)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        if ui.button("+ New Ghost Spawner").clicked()
            && let Some((spawn_room, _)) = &active_room
        {
            let entity = commands
                .spawn((
                    Ghost::with_waypoints(
                        Vec2::ZERO,
                        vec![Vec2::new(-120.0, 0.0), Vec2::new(120.0, 0.0)],
                    ),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                    ChildOf(*spawn_room),
                ))
                .id();
            state.selected = Some(entity);
            sp_state.selected_waypoint = None;
        }

        ui.separator();

        let mut has_selection = false;
        if let Some(selected) = state.selected
            && let Ok((mut transform, mut ghost, child_of)) = ghosts_q.get_mut(selected)
        {
            has_selection = true;
            ui.strong(format!("Selected Ghost: {selected:?}"));

            let current_room = child_of.parent();
            let room_name = room_list
                .iter()
                .find(|(e, _)| *e == current_room)
                .map(|(_, n)| n.as_str())
                .unwrap_or("Unknown");
            egui::ComboBox::from_label("Owning Room")
                .selected_text(room_name)
                .show_ui(ui, |ui| {
                    for (room_entity, r_name) in &room_list {
                        if ui
                            .selectable_label(*room_entity == current_room, r_name.as_str())
                            .clicked()
                            && *room_entity != current_room
                        {
                            commands.entity(selected).insert(ChildOf(*room_entity));
                        }
                    }
                });

            ui.horizontal(|ui| {
                ui.label("Spawn X:");
                ui.add(egui::DragValue::new(&mut transform.translation.x).speed(1.0));
                ui.label("Spawn Y:");
                ui.add(egui::DragValue::new(&mut transform.translation.y).speed(1.0));
            });
            ghost.spawn_position = transform.translation.xy();

            ui.separator();
            ui.horizontal(|ui| {
                ui.strong("Patrol Waypoints");
                if ui.button("+ Add Waypoint").clicked() {
                    let offset = ghost
                        .waypoints
                        .last()
                        .copied()
                        .unwrap_or(transform.translation.xy())
                        + Vec2::new(64.0, 0.0);
                    ghost.waypoints.push(offset);
                    sp_state.selected_waypoint = Some((selected, ghost.waypoints.len() - 1));
                }
            });

            let mut remove_idx = None;
            let ghost_waypoints_len = ghost.waypoints.len();
            for (idx, wp) in ghost.waypoints.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let is_wp_selected = sp_state.selected_waypoint == Some((selected, idx));
                    if ui
                        .selectable_label(is_wp_selected, format!("#{idx}"))
                        .clicked()
                    {
                        sp_state.selected_waypoint = Some((selected, idx));
                    }
                    ui.add(egui::DragValue::new(&mut wp.x).speed(1.0).prefix("X: "));
                    ui.add(egui::DragValue::new(&mut wp.y).speed(1.0).prefix("Y: "));
                    if ghost_waypoints_len > 1 && ui.small_button("X").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove_idx {
                ghost.waypoints.remove(idx);
                ghost.current_waypoint = 0;
                sp_state.selected_waypoint = None;
            }
        } else {
            ui.label("Click a ghost (purple circle) or waypoint (orange diamond).");
        }

        draw_status_footer(ui, &state, has_selection);
    });

    Ok(())
}
