// Support configuring Bevy lints within code.
#![cfg_attr(bevy_lint, feature(register_tool), register_tool(bevy))]
// Disable console on Windows for non-dev builds.
#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

use bevy::{asset::AssetMetaCheck, camera::visibility::RenderLayers, prelude::*};
#[cfg(feature = "dev")]
use bevy_inspector_egui::bevy_egui::input::egui_wants_any_keyboard_input;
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
        app.add_plugins((DefaultPlugins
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
            }),));

        // Add other plugins.
        app.add_plugins((
            InputManagerPlugin::<GlobalAction>::default(),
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
                AppSystems::RecordInput.run_if(not(egui_wants_any_keyboard_input)),
                AppSystems::Update,
            )
                .chain(),
        );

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
