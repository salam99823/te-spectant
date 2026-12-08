use bevy::prelude::*;
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::{common_conditions::action_just_pressed, prelude::*};

use crate::{
    AppSystems,
    game::{GameSystems, collision_groups::PLAYER_COLLISION_FILTERS, player::Player},
    screens::Screen,
};

mod ghost_editor;
mod manipulation;
mod persistence;
mod storage_editor;
mod trigger_editor;
mod ui_widgets;
mod wall_editor;

use manipulation::{
    cursor_world_pos, delete_selected, drag_selected, draw_selection_gizmo, duplicate_selected,
    nudge_selected, select_target, world_to_parent_local,
};
use persistence::save_rooms_to_ron;
use ui_widgets::{
    closest_room_to_camera, draw_checkbox_controls, draw_cuboid_transform_inspector,
    draw_room_selector, draw_status_footer,
};

pub(super) fn plugin(app: &mut App) {
    app.add_sub_state::<EditorMode>()
        .init_resource::<EditorState>()
        .init_resource::<NoclipState>()
        .add_plugins((
            InputManagerPlugin::<EditorAction>::default(),
            trigger_editor::plugin,
            wall_editor::plugin,
            ghost_editor::plugin,
            storage_editor::plugin,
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
                toggle_mode(EditorMode::Storage)
                    .run_if(action_just_pressed(EditorAction::SwitchStorageEditor)),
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
                .in_set(GameSystems::Update),
        )
        .add_systems(OnExit(EditorMode::Wall), reset_state)
        .add_systems(OnExit(EditorMode::Trigger), reset_state)
        .add_systems(OnExit(EditorMode::Ghost), reset_state)
        .add_systems(OnExit(EditorMode::Storage), reset_state)
        .add_systems(
            OnEnter(Screen::Gameplay),
            |mut action: Single<&mut ActionState<EditorAction>>| {
                action.enable();
            },
        )
        .add_systems(
            OnExit(Screen::Gameplay),
            (
                |mut action: Single<&mut ActionState<EditorAction>>| action.disable(),
                |mut noclip: ResMut<NoclipState>| noclip.enabled = false,
            ),
        );
}

#[derive(Resource, Default)]
pub struct NoclipState {
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy)]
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

#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(Screen = Screen::Gameplay)]
pub enum EditorMode {
    #[default]
    None,
    Wall,
    Trigger,
    Ghost,
    Storage,
}

#[derive(Actionlike, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum EditorAction {
    SwitchWallEditor,
    SwitchTriggerEditor,
    SwitchGhostEditor,
    SwitchStorageEditor,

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
            .with(Self::SwitchStorageEditor, KeyCode::F6)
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

fn toggle_noclip(mut noclip: ResMut<NoclipState>) {
    noclip.enabled = !noclip.enabled;
}

fn apply_noclip(noclip: Res<NoclipState>, mut player_q: Query<&mut CollisionGroups, With<Player>>) {
    for mut groups in &mut player_q {
        groups.filters = if noclip.enabled {
            Group::NONE
        } else {
            PLAYER_COLLISION_FILTERS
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
