use std::fs;

use bevy::{prelude::*, window::PrimaryWindow};
use bevy_inspector_egui::bevy_egui::{
    EguiContext, EguiContexts, EguiPrimaryContextPass, PrimaryEguiContext, egui,
};
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::{common_conditions::action_just_pressed, prelude::*};

use crate::{
    MainCamera,
    game::scene::{
        RoomId, Wall,
        serialization::{RoomConfig, WallConfig},
    },
    screens::Screen,
};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(InputManagerPlugin::<WallEditorAction>::default());
    app.init_resource::<WallEditorState>();

    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn(WallEditorAction::input_map());
    });

    app.add_systems(
        Update,
        (
            toggle_wall_editor.run_if(action_just_pressed(WallEditorAction::ToggleEditor)),
            (
                select_and_drag_wall,
                (
                    nudge_selected_wall,
                    duplicate_selected_wall
                        .run_if(action_just_pressed(WallEditorAction::Duplicate)),
                    delete_selected_wall.run_if(action_just_pressed(WallEditorAction::Delete)),
                )
                    .run_if(not(egui_wants_keyboard)),
                save_rooms_to_ron.run_if(action_just_pressed(WallEditorAction::Save)),
                wall_editor_gizmos,
            )
                .chain()
                .run_if(editor_enabled),
        )
            .run_if(in_state(Screen::Gameplay)),
    );

    app.add_systems(
        EguiPrimaryContextPass,
        wall_editor_ui.run_if(in_state(Screen::Gameplay).and_then(editor_enabled)),
    );
}

#[derive(Actionlike, PartialEq, Eq, Clone, Copy, Hash, Debug, Reflect)]
enum WallEditorAction {
    ToggleEditor,
    SelectOrDrag,
    NudgeUp,
    NudgeDown,
    NudgeLeft,
    NudgeRight,
    FastNudge,
    Duplicate,
    Delete,
    Save,
}

impl WallEditorAction {
    fn input_map() -> InputMap<Self> {
        InputMap::default()
            .with(Self::ToggleEditor, KeyCode::F2)
            .with(Self::SelectOrDrag, MouseButton::Left)
            .with(Self::NudgeUp, KeyCode::ArrowUp)
            .with(Self::NudgeDown, KeyCode::ArrowDown)
            .with(Self::NudgeLeft, KeyCode::ArrowLeft)
            .with(Self::NudgeRight, KeyCode::ArrowRight)
            .with(Self::FastNudge, KeyCode::ShiftLeft)
            .with(
                Self::Duplicate,
                ButtonlikeChord::modified(ModifierKey::Control, KeyCode::KeyD),
            )
            .with(Self::Delete, KeyCode::Delete)
            .with(Self::Delete, KeyCode::Backspace)
            .with(
                Self::Save,
                ButtonlikeChord::modified(ModifierKey::Control, KeyCode::KeyS),
            )
    }
}

#[derive(Resource)]
struct WallEditorState {
    enabled: bool,
    selected_wall: Option<Entity>,
    drag_offset: Vec2,
    is_dragging: bool,
    snap_to_grid: bool,
    grid_size: f32,
    status_message: String,
}

impl Default for WallEditorState {
    fn default() -> Self {
        Self {
            enabled: false,
            selected_wall: None,
            drag_offset: Vec2::ZERO,
            is_dragging: false,
            snap_to_grid: false,
            grid_size: 1.0,
            status_message: String::new(),
        }
    }
}

fn editor_enabled(state: Res<WallEditorState>) -> bool {
    state.enabled
}

fn egui_wants_keyboard(ctx_q: Single<&EguiContext, With<PrimaryEguiContext>>) -> bool {
    let mut egui_ctx: EguiContext = ctx_q.clone();
    let ctx = egui_ctx.get_mut();
    ctx.egui_wants_keyboard_input()
}

fn toggle_wall_editor(mut state: ResMut<WallEditorState>) {
    state.enabled = !state.enabled;
    state.selected_wall = None;
    state.is_dragging = false;
}

fn cursor_world_pos(
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Vec2> {
    window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world_2d(camera_transform, cursor).ok())
}

fn world_to_parent_local(
    world_pos: Vec2,
    parent: Entity,
    transforms_q: &Query<&GlobalTransform, Without<Wall>>,
) -> Option<Vec2> {
    let parent_gt = transforms_q.get(parent).ok()?;
    Some(
        parent_gt
            .affine()
            .inverse()
            .transform_point3(world_pos.extend(0.0))
            .xy(),
    )
}

fn select_and_drag_wall(
    mut state: ResMut<WallEditorState>,
    action: Single<&ActionState<WallEditorAction>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut contexts: EguiContexts,
    mut walls_q: Query<
        (
            Entity,
            &mut Transform,
            &GlobalTransform,
            &Collider,
            &ChildOf,
        ),
        With<Wall>,
    >,
    parent_gt_q: Query<&GlobalTransform, Without<Wall>>,
) {
    if action.just_released(&WallEditorAction::SelectOrDrag) {
        state.is_dragging = false;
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

    if action.just_pressed(&WallEditorAction::SelectOrDrag) {
        state.selected_wall = None;
        let mut best_area = f32::INFINITY;

        for (entity, transform, wall_gt, collider, child_of) in &walls_q {
            let half = collider
                .as_cuboid()
                .map(|c| c.half_extents())
                .unwrap_or(Vec2::splat(10.0));

            let wall_local = wall_gt
                .affine()
                .inverse()
                .transform_point3(world_cursor.extend(0.0))
                .xy();

            let offset = wall_local.abs();
            let area = half.x * half.y;

            if offset.x <= half.x && offset.y <= half.y && area < best_area {
                let Some(parent_local_cursor) =
                    world_to_parent_local(world_cursor, child_of.parent(), &parent_gt_q)
                else {
                    continue;
                };
                best_area = area;
                state.selected_wall = Some(entity);
                state.drag_offset = transform.translation.xy() - parent_local_cursor;
                state.is_dragging = true;
            }
        }
    }

    if state.is_dragging
        && let Some(selected) = state.selected_wall
        && let Ok((_, mut transform, _, _, child_of)) = walls_q.get_mut(selected)
        && let Some(parent_local_cursor) =
            world_to_parent_local(world_cursor, child_of.parent(), &parent_gt_q)
    {
        let mut new_pos = parent_local_cursor + state.drag_offset;
        if state.snap_to_grid && state.grid_size != 0.0 {
            new_pos = (new_pos / state.grid_size).round() * state.grid_size;
        }
        transform.translation.x = new_pos.x.round();
        transform.translation.y = new_pos.y.round();
    }
}

fn nudge_selected_wall(
    state: Res<WallEditorState>,
    action: Single<&ActionState<WallEditorAction>>,
    mut walls_q: Query<&mut Transform, With<Wall>>,
) {
    let Some(selected) = state.selected_wall else {
        return;
    };
    let Ok(mut transform) = walls_q.get_mut(selected) else {
        return;
    };

    let step = if action.pressed(&WallEditorAction::FastNudge) {
        10.0
    } else {
        1.0
    };

    let mut delta = Vec2::ZERO;
    if action.just_pressed(&WallEditorAction::NudgeUp) {
        delta.y += step;
    }
    if action.just_pressed(&WallEditorAction::NudgeDown) {
        delta.y -= step;
    }
    if action.just_pressed(&WallEditorAction::NudgeLeft) {
        delta.x -= step;
    }
    if action.just_pressed(&WallEditorAction::NudgeRight) {
        delta.x += step;
    }

    transform.translation += delta.extend(0.0);
}

fn duplicate_selected_wall(
    mut commands: Commands,
    mut state: ResMut<WallEditorState>,
    walls_q: Query<(&Transform, &Collider, &ChildOf), With<Wall>>,
) {
    let Some(selected) = state.selected_wall else {
        return;
    };
    let Ok((transform, collider, child_of)) = walls_q.get(selected) else {
        return;
    };

    let half = collider
        .as_cuboid()
        .map(|c| c.half_extents())
        .unwrap_or(Vec2::splat(16.0));

    let new_entity = commands
        .spawn((
            Wall,
            Collider::cuboid(half.x, half.y),
            Transform::from_translation(transform.translation + Vec3::new(16.0, -16.0, 0.0)),
            ChildOf(child_of.parent()),
        ))
        .id();

    state.selected_wall = Some(new_entity);
    state.status_message = "Duplicated wall".to_string();
}

fn delete_selected_wall(mut commands: Commands, mut state: ResMut<WallEditorState>) {
    let Some(selected) = state.selected_wall.take() else {
        return;
    };
    commands.entity(selected).despawn();
    state.status_message = "Deleted wall".to_string();
}

fn save_rooms_to_ron(
    mut state: ResMut<WallEditorState>,
    rooms_q: Query<(Entity, &RoomId, &Children)>,
    walls_q: Query<(&Transform, &Collider), With<Wall>>,
    mut room_assets: ResMut<Assets<RoomConfig>>,
    asset_server: Res<AssetServer>,
) {
    let pretty = ron::ser::PrettyConfig::new()
        .depth_limit(3)
        .separate_tuple_members(true)
        .enumerate_arrays(false);

    let mut saved_count = 0;

    for (_room_entity, room_id, children) in &rooms_q {
        let Some(asset_path) = asset_server.get_path(room_id.0) else {
            continue;
        };
        let Some(mut config) = room_assets.get_mut(room_id.0) else {
            continue;
        };

        config.walls = children
            .iter()
            .filter_map(|child| walls_q.get(child).ok())
            .map(|(transform, collider)| {
                let half = collider
                    .as_cuboid()
                    .map(|c| c.half_extents())
                    .unwrap_or(Vec2::splat(10.0));

                WallConfig {
                    half_extents: half.round(),
                    position: transform.translation.xy().round(),
                }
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

    state.status_message = format!("Saved {saved_count} room file(s) to disk!");
}

fn wall_editor_gizmos(
    state: Res<WallEditorState>,
    mut gizmos: Gizmos,
    walls_q: Query<(&Transform, &Collider, &ChildOf), With<Wall>>,
    parent_gt_q: Query<&GlobalTransform, Without<Wall>>,
) {
    let Some(selected) = state.selected_wall else {
        return;
    };
    let Ok((transform, collider, child_of)) = walls_q.get(selected) else {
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

fn wall_editor_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<WallEditorState>,
    mut walls_q: Query<(&mut Transform, &mut Collider, &ChildOf), With<Wall>>,
    rooms_q: Query<(Entity, &Name), With<RoomId>>,
    mut commands: Commands,
) -> Result {
    let ctx = contexts.ctx_mut()?;

    egui::Window::new("Wall Editor (F2)").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut state.snap_to_grid, "Grid Snap");
            if state.snap_to_grid {
                ui.add(
                    egui::DragValue::new(&mut state.grid_size)
                        .range(1.0..=128.0)
                        .speed(1.0)
                        .suffix(" px"),
                );
            }
        });

        ui.separator();

        if let Some(selected) = state.selected_wall
            && let Ok((mut transform, mut collider, child_of)) = walls_q.get_mut(selected)
        {
            let current_room = child_of.parent();
            let room_name = rooms_q
                .get(current_room)
                .map(|(_, name)| name.as_str())
                .unwrap_or("Unknown");

            ui.label(format!("Selected: {selected:?}"));

            egui::ComboBox::from_label("Room")
                .selected_text(room_name)
                .show_ui(ui, |ui| {
                    for (room_entity, name) in &rooms_q {
                        if ui
                            .selectable_label(room_entity == current_room, name.as_str())
                            .clicked()
                            && room_entity != current_room
                        {
                            commands.entity(selected).insert(ChildOf(room_entity));
                        }
                    }
                });

            ui.horizontal(|ui| {
                ui.label("Pos X:");
                ui.add(egui::DragValue::new(&mut transform.translation.x).speed(1.0));
                ui.label("Pos Y:");
                ui.add(egui::DragValue::new(&mut transform.translation.y).speed(1.0));
            });

            if let Some(mut cuboid) = collider.as_cuboid_mut() {
                let mut half = cuboid.half_extents();
                ui.horizontal(|ui| {
                    ui.label("Half W:");
                    let changed_width = ui
                        .add(
                            egui::DragValue::new(&mut half.x)
                                .range(1.0..=4000.0)
                                .speed(1.0),
                        )
                        .changed();
                    ui.label("Half H:");
                    let changed_height = ui
                        .add(
                            egui::DragValue::new(&mut half.y)
                                .range(1.0..=4000.0)
                                .speed(1.0),
                        )
                        .changed();
                    if changed_width || changed_height {
                        cuboid.set_half_extents(half);
                    }
                });
            }

            ui.separator();
            ui.label("Arrows: Nudge (+Shift: 10px) | Ctrl+D: Duplicate | Del: Delete");
        } else {
            ui.label("Click any wall collider to select & drag.");
        }

        ui.separator();
        ui.label("Ctrl+S: Save all rooms back to assets/scenes/*.ron");
        if !state.status_message.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_GREEN, &state.status_message);
        }
    });

    Ok(())
}
