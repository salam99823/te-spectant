//! The screen state for the main gameplay.

use bevy::prelude::*;
use bevy_rapier2d::plugin::PhysicsSet;
use leafwing_input_manager::common_conditions::action_just_pressed;

use crate::{
    GlobalAction, Pause,
    game::{
        FixedGameSystems, GameSystems,
        movement::reset_camera_position,
        player::SanityDepleted,
        scene::{CurrentMansionLoad, RootMarker, spawn_root},
    },
    menus::Menu,
    screens::Screen,
};

pub(super) fn plugin(app: &mut App) {
    app.add_sub_state::<GameplayState>();
    app.add_observer(on_sanity_depleted);
    app.add_observer(on_retry_gameplay);

    // Unified Gameplay Initialization
    app.add_systems(
        OnEnter(Screen::Gameplay),
        (reset_camera_position, spawn_root).chain(),
    );

    // Unified Gameplay Run Condition
    app.configure_sets(Update, GameSystems.run_if(in_state(GameplayState::Playing)));
    app.configure_sets(
        FixedUpdate,
        FixedGameSystems
            .before(PhysicsSet::SyncBackend)
            .run_if(in_state(GameplayState::Playing)),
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
                not(in_state(Menu::None)).and_then(action_just_pressed(GlobalAction::Pause)),
            ),
        )
            .in_set(GameSystems),
    );
    app.add_systems(
        OnExit(Screen::Gameplay),
        (close_menu, unpause, cleanup_gameplay_resources),
    );
    app.add_systems(
        OnEnter(Menu::None),
        unpause.run_if(in_state(Screen::Gameplay)),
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

fn cleanup_gameplay_resources(mut commands: Commands) {
    commands.remove_resource::<CurrentMansionLoad>();
}

fn unpause(mut next_pause: ResMut<NextState<Pause>>) {
    next_pause.set(Pause(false));
}

fn pause(mut next_pause: ResMut<NextState<Pause>>) {
    next_pause.set(Pause(true));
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
        DespawnOnExit(Pause(true)),
    ));
}

fn open_pause_menu(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::Pause);
}

fn close_menu(mut next_menu: ResMut<NextState<Menu>>) {
    next_menu.set(Menu::None);
}
