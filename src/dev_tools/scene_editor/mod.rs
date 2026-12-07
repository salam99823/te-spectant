use std::fs;

use bevy::{ecs::query::QueryFilter, prelude::*, window::PrimaryWindow};
use bevy_inspector_egui::{bevy_egui::EguiContexts, egui};
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::{common_conditions::action_just_pressed, prelude::*};

use crate::{
    AppSystems, MainCamera, PausableSystems,
    game::{
        GameSystems,
        collision_groups::{ENEMY, TRIGGER, WALL},
        ghost::Ghost,
        player::Player,
        scene::{
            RoomId, Wall,
            deserialization::{
                GhostSpawnerConfig, RoomConfig, TriggerConfig, TriggerTargetConfig, WallConfig,
            },
            transition::{TransitionTrigger, TransitionTriggerTarget, TriggerTargetName},
        },
    },
    screens::Screen,
};

mod ghost_editor;
mod trigger_editor;
mod wall_editor;

#[derive(Resource, Default)]
pub struct NoclipState {
    pub enabled: bool,
}

#[derive(Copy, Clone, Debug)]
pub enum EditorStatus {
    Saved(u32),
    Duplicated,
    Deleted,
}

impl std::fmt::Display for EditorStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Saved(n) => write!(f, "Saved {n} room file(s) to disk!"),
            Self::Duplicated => write!(f, "Duplicated entity"),
            Self::Deleted => write!(f, "Deleted entity"),
        }
    }
}

#[derive(Resource)]
pub struct EditorState {
    selected: Option<Entity>,
    drag_offset: Vec2,
    dragging: bool,
    snap_to_grid: bool,
    grid_size: f32,
    status: Option<EditorStatus>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            selected: None,
            drag_offset: Vec2::ZERO,
            dragging: false,
            snap_to_grid: false,
            grid_size: 5.0,
            status: None,
        }
    }
}

#[derive(States, Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum EditorMode {
    #[default]
    None,
    Wall,
    Trigger,
    Ghost,
}

#[derive(Actionlike, PartialEq, Eq, Clone, Copy, Hash, Debug, Reflect)]
pub enum EditorAction {
    SwitchWallEditor,
    SwitchTriggerEditor,
    SwitchGhostEditor,

    SelectOrDrag,
    NudgeUp,
    NudgeDown,
    NudgeLeft,
    NudgeRight,
    FastNudge,
    Duplicate,
    Delete,
    Save,

    ToggleNoclip,
}

impl EditorAction {
    fn input_map() -> InputMap<Self> {
        InputMap::default()
            .with(Self::SwitchWallEditor, KeyCode::F2)
            .with(Self::SwitchTriggerEditor, KeyCode::F3)
            .with(Self::SwitchGhostEditor, KeyCode::F4)
            .with(Self::ToggleNoclip, KeyCode::F5)
            .with(Self::SelectOrDrag, MouseButton::Left)
            .with(Self::NudgeUp, KeyCode::ArrowUp)
            .with(Self::NudgeDown, KeyCode::ArrowDown)
            .with(Self::NudgeLeft, KeyCode::ArrowLeft)
            .with(Self::NudgeRight, KeyCode::ArrowRight)
            .with(Self::FastNudge, KeyCode::ShiftLeft)
            .with(
                Self::Duplicate,
                ButtonlikeChord::modified(ModifierKey::Control, KeyCode::KeyC),
            )
            .with(Self::Delete, KeyCode::Delete)
            .with(Self::Delete, KeyCode::Backspace)
            .with(
                Self::Save,
                ButtonlikeChord::modified(ModifierKey::Control, KeyCode::KeyS),
            )
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_state::<EditorMode>()
        .init_resource::<EditorState>()
        .init_resource::<NoclipState>()
        .add_plugins((
            InputManagerPlugin::<EditorAction>::default(),
            trigger_editor::plugin,
            wall_editor::plugin,
            ghost_editor::plugin,
        ))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(EditorAction::input_map());
        })
        .add_systems(
            Update,
            (
                toggle_mode(EditorMode::Wall)
                    .run_if(action_just_pressed(EditorAction::SwitchWallEditor)),
                toggle_mode(EditorMode::Trigger)
                    .run_if(action_just_pressed(EditorAction::SwitchTriggerEditor)),
                toggle_mode(EditorMode::Ghost)
                    .run_if(action_just_pressed(EditorAction::SwitchGhostEditor)),
                toggle_noclip.run_if(action_just_pressed(EditorAction::ToggleNoclip)),
                apply_noclip.run_if(
                    resource_changed::<NoclipState>.or_else(any_match_filter::<Added<Player>>),
                ),
                (
                    duplicate_selected.run_if(action_just_pressed(EditorAction::Duplicate)),
                    delete_selected.run_if(action_just_pressed(EditorAction::Delete)),
                    save_rooms_to_ron.run_if(action_just_pressed(EditorAction::Save)),
                )
                    .run_if(not(in_state(EditorMode::None))),
            )
                .in_set(AppSystems::RecordInput)
                .in_set(GameSystems)
                .in_set(PausableSystems),
        )
        .add_systems(OnExit(EditorMode::Wall), reset_state)
        .add_systems(OnExit(EditorMode::Trigger), reset_state)
        .add_systems(OnExit(EditorMode::Ghost), reset_state)
        .add_systems(
            OnEnter(Screen::Gameplay),
            |mut action: Single<&mut ActionState<EditorAction>>| {
                action.enable();
            },
        )
        .add_systems(
            OnExit(Screen::Gameplay),
            (
                |mut next: ResMut<NextState<EditorMode>>| next.set(EditorMode::None),
                |mut action: Single<&mut ActionState<EditorAction>>| action.disable(),
                |mut noclip: ResMut<NoclipState>| noclip.enabled = false,
            ),
        );
}

fn toggle_noclip(mut noclip: ResMut<NoclipState>) {
    noclip.enabled = !noclip.enabled;
}

fn apply_noclip(noclip: Res<NoclipState>, mut player_q: Query<&mut CollisionGroups, With<Player>>) {
    for mut groups in &mut player_q {
        groups.filters = if noclip.enabled {
            Group::NONE
        } else {
            WALL | ENEMY | TRIGGER
        };
    }
}

fn toggle_mode(
    target: EditorMode,
) -> impl Fn(Res<State<EditorMode>>, ResMut<NextState<EditorMode>>) {
    move |current, mut next| {
        if *current.get() == target {
            next.set(EditorMode::None);
        } else {
            next.set(target);
        }
    }
}

fn reset_state(mut state: ResMut<EditorState>) {
    state.selected = None;
    state.dragging = false;
    state.status = None;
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

fn world_to_parent_local<F: QueryFilter>(
    world_pos: Vec2,
    parent: Entity,
    transforms_q: &Query<&GlobalTransform, F>,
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

pub(super) fn closest_room_to_camera<F: QueryFilter>(
    camera_gt: &GlobalTransform,
    rooms_q: &Query<(Entity, &Name, &GlobalTransform), F>,
) -> Option<(Entity, String)> {
    let cam_pos = camera_gt.translation().xy();
    rooms_q
        .iter()
        .min_by_key(|(_, _, gt)| gt.translation().xy().distance_squared(cam_pos) as i64)
        .map(|(e, n, _)| (e, n.as_str().to_string()))
}

pub fn select_target<T: Component>(
    mut state: ResMut<EditorState>,
    action: Single<&ActionState<EditorAction>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut contexts: EguiContexts,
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

        let target_local = target_gt
            .affine()
            .inverse()
            .transform_point3(world_cursor.extend(0.0))
            .xy();

        let offset = target_local.abs();
        let area = half.x * half.y;

        if offset.x <= half.x && offset.y <= half.y && area < best_area {
            let Some(parent_local_cursor) =
                world_to_parent_local(world_cursor, child_of.parent(), &parent_gt_q)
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
        world_to_parent_local(world_cursor, child_of.parent(), &parent_gt_q)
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

fn duplicate_selected(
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

fn delete_selected(mut commands: Commands, mut state: ResMut<EditorState>) {
    let Some(selected) = state.selected.take() else {
        return;
    };
    commands.entity(selected).despawn();
    state.dragging = false;
    state.status = Some(EditorStatus::Deleted);
}

pub fn draw_selection_gizmo<T: Component>(
    state: Res<EditorState>,
    mut gizmos: Gizmos,
    targets_q: Query<(&Transform, &Collider, &ChildOf), With<T>>,
    parent_gt_q: Query<&GlobalTransform, Without<T>>,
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

fn save_rooms_to_ron(
    mut state: ResMut<EditorState>,
    rooms_q: Query<(&RoomId, &Children)>,
    walls_q: Query<(&Transform, &Collider), With<Wall>>,
    triggers_q: Query<(&Name, &Transform, &Collider, &TriggerTargetName), With<TransitionTrigger>>,
    targets_q: Query<(&Name, &Transform), With<TransitionTriggerTarget>>,
    ghosts_q: Query<(&Transform, &Ghost)>,
    mut room_assets: ResMut<Assets<RoomConfig>>,
    asset_server: Res<AssetServer>,
) {
    let pretty = ron::ser::PrettyConfig::new()
        .depth_limit(3)
        .separate_tuple_members(true)
        .enumerate_arrays(false);
    let mut saved_count = 0;
    for (room_id, children) in &rooms_q {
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
        config.triggers = children
            .iter()
            .filter_map(|child| triggers_q.get(child).ok())
            .map(|(name, transform, collider, target)| {
                let half = collider
                    .as_cuboid()
                    .map(|c| c.half_extents())
                    .unwrap_or(Vec2::splat(10.0));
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

pub(super) fn draw_cuboid_transform_inspector(
    ui: &mut egui::Ui,
    commands: &mut Commands,
    selected: Entity,
    child_of: &ChildOf,
    transform: &mut Transform,
    collider: &mut Collider,
    room_list: &[(Entity, String)],
    room_label: &str,
) {
    let current_room = child_of.parent();
    let room_name = room_list
        .iter()
        .find(|(e, _)| *e == current_room)
        .map(|(_, n)| n.as_str())
        .unwrap_or("Unknown");

    egui::ComboBox::from_label(room_label)
        .selected_text(room_name)
        .show_ui(ui, |ui| {
            for (room_entity, name) in room_list {
                if ui
                    .selectable_label(*room_entity == current_room, name.as_str())
                    .clicked()
                    && *room_entity != current_room
                {
                    commands.entity(selected).insert(ChildOf(*room_entity));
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
}

pub(super) fn draw_checkbox_controls(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    noclip: &mut NoclipState,
) {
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
        ui.checkbox(&mut noclip.enabled, "Noclip (F5)");
    });
}

pub(super) fn draw_status_footer(ui: &mut egui::Ui, state: &EditorState, has_selection: bool) {
    if has_selection {
        ui.separator();
        ui.label("Arrows: Nudge (+Shift: 10px) | Ctrl+C: Duplicate | Del: Delete");
    }

    ui.separator();
    ui.label("Ctrl+S: Save all rooms back to assets/scenes/*.ron");
    if let Some(status) = state.status {
        ui.colored_label(egui::Color32::LIGHT_GREEN, format!("{status}"));
    }
}
