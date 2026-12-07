//! The screen state for the main gameplay.

use bevy::prelude::*;
use leafwing_input_manager::common_conditions::action_just_pressed;

use crate::{
    GlobalAction, Pause,
    game::{
        GameSystems,
        movement::reset_camera_position,
        player::{Player, Sanity, SanityDepleted},
        scene::{CurrentMansionLoad, RootMarker, spawn_root},
    },
    menus::Menu,
    screens::Screen,
    theme::prelude::*,
};

const SANITY_BAR_WIDTH: f32 = 220.0;
const SANITY_BAR_HEIGHT: f32 = 20.0;

pub(super) fn plugin(app: &mut App) {
    app.add_sub_state::<GameplayState>();
    app.add_observer(on_sanity_depleted);

    // Unified Gameplay Initialization
    app.add_systems(
        OnEnter(Screen::Gameplay),
        (reset_camera_position, spawn_root).chain(),
    );

    // Unified Gameplay Run Condition
    app.configure_sets(Update, GameSystems.run_if(in_state(GameplayState::Playing)));

    // Sanity HUD Lifecycle
    app.add_systems(
        OnEnter(GameplayState::Playing),
        spawn_sanity_hud.run_if(not(any_with_component::<SanityHudRoot>)),
    );
    app.add_systems(Update, update_sanity_hud.in_set(GameSystems));

    // Game Over Lifecycle
    app.add_systems(OnEnter(GameplayState::GameOver), spawn_game_over_screen);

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

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct SanityHudRoot;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct SanityBarFill;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct SanityTextLabel;

fn on_sanity_depleted(
    _: On<SanityDepleted>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
) {
    next_gameplay_state.set(GameplayState::GameOver);
}

fn spawn_sanity_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("Sanity HUD"),
        SanityHudRoot,
        DespawnOnExit(Screen::Gameplay),
        Node {
            position_type: PositionType::Absolute,
            top: px(20),
            left: px(20),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: UiRect::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.75)),
        Pickable::IGNORE,
        children![
            (
                Name::new("Sanity Label"),
                SanityTextLabel,
                Text::new("Sanity: 100%"),
                TextFont::from_font_size(20.0),
                TextColor(ui_palette::HEADER_TEXT),
            ),
            (
                Name::new("Sanity Bar Track"),
                Node {
                    width: px(SANITY_BAR_WIDTH),
                    height: px(SANITY_BAR_HEIGHT),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.18, 0.12, 0.16)),
                children![(
                    Name::new("Sanity Bar Fill"),
                    SanityBarFill,
                    Node {
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.32, 0.72, 0.85))
                )],
            ),
        ],
    ));
}

fn update_sanity_hud(
    player_q: Query<&Sanity, (With<Player>, Changed<Sanity>)>,
    mut fill_q: Query<(&mut Node, &mut BackgroundColor), With<SanityBarFill>>,
    mut text_q: Query<&mut Text, With<SanityTextLabel>>,
) {
    let Ok(sanity) = player_q.single() else {
        return;
    };

    let ratio = if sanity.max > 0.0 {
        (sanity.current / sanity.max).clamp(0.0, 1.0)
    } else {
        0.0
    };

    if let Ok((mut node, mut bg)) = fill_q.single_mut() {
        node.width = percent(ratio * 100.0);
        bg.0 = if ratio > 0.5 {
            Color::srgb(0.32, 0.72, 0.85)
        } else if ratio > 0.25 {
            Color::srgb(0.88, 0.68, 0.22)
        } else {
            Color::srgb(0.85, 0.22, 0.25)
        };
    }

    if let Ok(mut text) = text_q.single_mut() {
        text.0 = format!("Sanity: {:.0}%", ratio * 100.0);
    }
}

fn spawn_game_over_screen(mut commands: Commands) {
    commands.spawn((
        widget::ui_root("Game Over Screen"),
        GlobalZIndex(2),
        BackgroundColor(Color::srgba(0.05, 0.0, 0.02, 0.88)),
        DespawnOnExit(GameplayState::GameOver),
        children![
            widget::header("Your mind shattered"),
            widget::button("Retry", retry_gameplay),
            widget::button("Quit to title", quit_to_title),
        ],
    ));
}

fn retry_gameplay(
    _: On<PointerClick>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    root_q: Query<Entity, With<RootMarker>>,
    hud_q: Query<Entity, With<SanityHudRoot>>,
    mut camera_q: Query<&mut Transform, With<crate::MainCamera>>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
) {
    for entity in &root_q {
        commands.entity(entity).despawn();
    }
    for entity in &hud_q {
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

fn quit_to_title(_: On<PointerClick>, mut next_screen: ResMut<NextState<Screen>>) {
    next_screen.set(Screen::Title);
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
