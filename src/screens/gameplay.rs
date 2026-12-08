//! The screen state for the main gameplay.

use bevy::prelude::*;
use bevy_rapier2d::plugin::{
    BroadPhaseOptimizationStrategy, IntegrationParameters, NoUserData, PhysicsSet,
    RapierBevyComponentApply, RapierConfiguration, RapierContextInitialization,
    RapierPhysicsPlugin, RapierTransformPropagateSet, TimestepMode,
};
use leafwing_input_manager::common_conditions::action_just_pressed;

use crate::{
    GlobalAction,
    game::{
        movement::reset_camera_position,
        player::SanityDepleted,
        scene::{CurrentMansionLoad, RootMarker, spawn_root},
    },
    menus::Menu,
    screens::Screen,
};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((RapierPhysicsPlugin::<NoUserData>::default()
        .with_custom_initialization({
            let length_unit = 100.0;
            let integration_parameters = IntegrationParameters {
                length_unit,
                ..default()
            };

            RapierContextInitialization::InitializeDefaultRapierContext {
                integration_parameters,
                rapier_configuration: RapierConfiguration {
                    gravity: Vec2::ZERO,
                    ..RapierConfiguration::new(length_unit)
                },
                broad_phase_optimization_strategy: BroadPhaseOptimizationStrategy::default(),
            }
        })
        .with_default_system_setup(false),));

    app.add_sub_state::<GameplayState>();
    app.add_sub_state::<IsPaused>();
    app.add_computed_state::<ActiveGameplay>();

    app.add_observer(on_sanity_depleted);
    app.add_observer(on_retry_gameplay);

    // Configure Gameplay System Sets
    app.configure_sets(Update, GameSystems::Update.run_if(in_state(ActiveGameplay)));
    app.configure_sets(
        FixedUpdate,
        (
            GameSystems::FixedUpdate,
            PhysicsSet::SyncBackend,
            PhysicsSet::StepSimulation,
            PhysicsSet::Writeback,
        )
            .chain()
            .run_if(in_state(ActiveGameplay)),
    );
    app.configure_sets(
        FixedUpdate,
        (RapierTransformPropagateSet, RapierBevyComponentApply).in_set(PhysicsSet::SyncBackend),
    );
    app.add_systems(
        FixedUpdate,
        (
            sync_rapier_fixed_timestep
                .before(PhysicsSet::SyncBackend)
                .run_if(resource_changed::<Time<Fixed>>),
            RapierPhysicsPlugin::<NoUserData>::get_systems(PhysicsSet::SyncBackend),
            RapierPhysicsPlugin::<NoUserData>::get_systems(PhysicsSet::StepSimulation)
                .in_set(PhysicsSet::StepSimulation),
            RapierPhysicsPlugin::<NoUserData>::get_systems(PhysicsSet::Writeback)
                .in_set(PhysicsSet::Writeback),
        ),
    );
    app.init_resource::<TimestepMode>();
    app.insert_resource(Time::<Fixed>::from_hz(240.0));

    // Unified Gameplay Initialization
    app.add_systems(
        OnEnter(Screen::Gameplay),
        (reset_camera_position, spawn_root).chain(),
    );

    // Pause & Menu Lifecycle
    app.add_systems(
        Update,
        (
            (pause, spawn_pause_overlay, open_pause_menu).run_if(
                in_state(Menu::None).and_then(
                    action_just_pressed(GlobalAction::Pause)
                        .or_else(action_just_pressed(GlobalAction::Escape)),
                ),
            ),
            close_menu.run_if(
                not(in_state(Menu::None)).and_then(
                    action_just_pressed(GlobalAction::Pause)
                        .or_else(action_just_pressed(GlobalAction::Escape)),
                ),
            ),
        )
            .in_set(GameSystems::Update),
    );
    app.add_systems(
        OnEnter(Menu::None),
        unpause.run_if(in_state(IsPaused::Paused)),
    );
    app.add_systems(
        OnExit(Screen::Gameplay),
        (close_menu, cleanup_gameplay_resources),
    );
}

#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(Screen = Screen::Gameplay)]
pub enum GameplayState {
    #[default]
    Spawning,
    Playing,
    GameOver,
}
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameplayState = GameplayState::Playing)]
pub enum IsPaused {
    #[default]
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActiveGameplay;

impl ComputedStates for ActiveGameplay {
    type SourceStates = (Option<GameplayState>, Option<IsPaused>);

    const ALLOW_SAME_STATE_TRANSITIONS: bool = false;

    fn compute(sources: Self::SourceStates) -> Option<Self> {
        match sources {
            (Some(GameplayState::Playing), Some(IsPaused::Running)) => Some(Self),
            _ => None,
        }
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSystems {
    Update,
    FixedUpdate,
}

#[derive(Event, Debug, Clone, Copy)]
pub struct RetryGameplay;

fn on_sanity_depleted(
    _: On<SanityDepleted>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
) {
    next_gameplay_state.set(GameplayState::GameOver);
}

fn on_retry_gameplay(
    _: On<RetryGameplay>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
    root_q: Query<Entity, With<RootMarker>>,
    mut camera_q: Query<&mut Transform, With<crate::MainCamera>>,
) {
    for entity in &root_q {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<CurrentMansionLoad>();

    if let Ok(mut cam_tf) = camera_q.single_mut() {
        cam_tf.translation.x = 0.0;
        cam_tf.translation.y = 0.0;
    }

    spawn_root(commands, asset_server);
    next_gameplay_state.set(GameplayState::Spawning);
}

fn sync_rapier_fixed_timestep(
    fixed_time: Res<Time<Fixed>>,
    mut timestep_mode: ResMut<TimestepMode>,
) {
    let dt = fixed_time.timestep().as_secs_f32();
    let expected = TimestepMode::Fixed { dt, substeps: 1 };
    if *timestep_mode != expected {
        *timestep_mode = expected;
    }
}

fn cleanup_gameplay_resources(mut commands: Commands) {
    commands.remove_resource::<CurrentMansionLoad>();
}

fn unpause(mut next_pause: ResMut<NextState<IsPaused>>) {
    next_pause.set(IsPaused::Running);
}

fn pause(mut next_pause: ResMut<NextState<IsPaused>>) {
    next_pause.set(IsPaused::Paused);
}

fn spawn_pause_overlay(mut commands: Commands) {
    commands.spawn((
        Name::new("Pause Overlay"),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(1),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
        DespawnOnExit(IsPaused::Paused),
    ));
}

fn open_pause_menu(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::Pause);
}

fn close_menu(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::None);
}
