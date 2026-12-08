//! In-game heads-up display (HUD) widgets.

use bevy::prelude::*;

use crate::{
    game::{
        GameSystems,
        player::{Player, Sanity},
    },
    screens::{Screen, gameplay::GameplayState},
    theme::prelude::*,
};

const SANITY_BAR_WIDTH: f32 = 220.0;
const SANITY_BAR_HEIGHT: f32 = 20.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameplayState::Spawning), despawn_sanity_hud);
    app.add_systems(
        OnEnter(GameplayState::Playing),
        spawn_sanity_hud.run_if(not(any_with_component::<SanityHudRoot>)),
    );
    app.add_systems(Update, update_sanity_hud.in_set(GameSystems::Update));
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

fn despawn_sanity_hud(mut commands: Commands, hud_q: Query<Entity, With<SanityHudRoot>>) {
    for entity in &hud_q {
        commands.entity(entity).despawn();
    }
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
