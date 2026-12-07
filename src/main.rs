// Support configuring Bevy lints within code.
#![cfg_attr(bevy_lint, feature(register_tool), register_tool(bevy))]
// Disable console on Windows for non-dev builds.
#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

use bevy::{asset::AssetMetaCheck, camera::visibility::RenderLayers, prelude::*};
#[cfg(feature = "dev")]
use bevy_inspector_egui::bevy_egui::input::egui_wants_any_input;
use bevy_rapier2d::plugin::{
    BroadPhaseOptimizationStrategy, IntegrationParameters, NoUserData, PhysicsSet,
    RapierBevyComponentApply, RapierConfiguration, RapierContextInitialization,
    RapierPhysicsPlugin, RapierTransformPropagateSet, TimestepMode,
};
use leafwing_input_manager::prelude::*;

mod asset_tracking;
mod audio;
#[cfg(feature = "dev")]
mod dev_tools;
mod game;
mod menus;
mod screens;
mod theme;

fn main() -> AppExit {
    App::new().add_plugins(AppPlugin).run()
}

pub struct AppPlugin;

impl Plugin for AppPlugin {
    fn build(&self, app: &mut App) {
        // Add Bevy plugins.
        app.add_plugins((
            DefaultPlugins
                .set(AssetPlugin {
                    // Wasm builds will check for meta files (that don't exist) if this isn't set.
                    // This causes errors and even panics on web build on itch.
                    // See https://github.com/bevyengine/bevy_github_ci_template/issues/48.
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Window {
                        title: "Te Spectant".to_string(),
                        fit_canvas_to_parent: true,
                        ..default()
                    }
                    .into(),
                    ..default()
                }),
            InputManagerPlugin::<GlobalAction>::default(),
            RapierPhysicsPlugin::<NoUserData>::default()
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
                        broad_phase_optimization_strategy: BroadPhaseOptimizationStrategy::default(
                        ),
                    }
                })
                .with_default_system_setup(false),
        ));

        // Add other plugins.
        app.add_plugins((
            asset_tracking::plugin,
            audio::plugin,
            game::plugin,
            #[cfg(feature = "dev")]
            dev_tools::plugin,
            menus::plugin,
            screens::plugin,
            theme::plugin,
        ));

        // Order new `AppSystems` variants by adding them here:
        app.configure_sets(
            Update,
            (
                AppSystems::TickTimers,
                #[cfg(not(feature = "dev"))]
                AppSystems::RecordInput,
                #[cfg(feature = "dev")]
                AppSystems::RecordInput.run_if(not(egui_wants_any_input)),
                AppSystems::Update,
            )
                .chain(),
        );

        // Set up the `Pause` state.
        app.init_state::<Pause>();
        app.configure_sets(PreUpdate, PausableSystems.run_if(in_state(Pause(false))));
        app.configure_sets(Update, PausableSystems.run_if(in_state(Pause(false))));
        app.configure_sets(PostUpdate, PausableSystems.run_if(in_state(Pause(false))));
        app.configure_sets(
            FixedPreUpdate,
            PausableSystems.run_if(in_state(Pause(false))),
        );
        app.configure_sets(FixedUpdate, PausableSystems.run_if(in_state(Pause(false))));
        app.configure_sets(
            FixedPostUpdate,
            PausableSystems.run_if(in_state(Pause(false))),
        );

        // Set up the physics system sets in FixedUpdate.
        {
            app.configure_sets(
                FixedUpdate,
                (
                    PhysicsSet::SyncBackend,
                    PhysicsSet::StepSimulation,
                    PhysicsSet::Writeback,
                )
                    .chain()
                    .in_set(PausableSystems),
            );
            app.configure_sets(
                FixedUpdate,
                (RapierTransformPropagateSet, RapierBevyComponentApply)
                    .in_set(PhysicsSet::SyncBackend),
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
        }

        // Setup
        app.add_systems(Startup, (spawn_camera, spawn_action_manager));
    }
}

/// High-level groupings of systems for the app in the `Update` schedule.
/// When adding a new variant, make sure to order it in the `configure_sets`
/// call above.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum AppSystems {
    /// Tick timers.
    TickTimers,
    /// Record player input.
    RecordInput,
    /// Do everything else (consider splitting this into further variants).
    Update,
}

/// Whether or not the game is paused.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Pause(pub bool);

/// A system set for systems that shouldn't run while the game is paused.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PausableSystems;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[component(immutable)]
pub struct MainCamera;

#[derive(Actionlike, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
enum GlobalAction {
    Pause,
    Escape,
    ToggleDebugUI,
}

impl GlobalAction {
    fn input_map() -> InputMap<Self> {
        InputMap::default()
            .with(Self::Pause, KeyCode::Pause)
            .with(Self::Pause, KeyCode::KeyP)
            .with(Self::Escape, KeyCode::Escape)
            .with(Self::ToggleDebugUI, KeyCode::Backquote)
    }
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

fn spawn_camera(mut commands: Commands) {
    commands.spawn((Name::new("Camera"), Camera2d, MainCamera));
    commands.spawn((
        Name::new("UI Camera"),
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        IsDefaultUiCamera,
        RenderLayers::layer(1),
    ));
}

fn spawn_action_manager(mut commands: Commands) {
    commands.spawn(GlobalAction::input_map());
}
