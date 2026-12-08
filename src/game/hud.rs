//! In-game heads-up display (HUD) widgets.

use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    game::{
        GameSystems,
        player::{Player, Sanity},
        ritual::{RitualSpot, RitualStage},
        storage::{Item, ItemKind, Storage, StorageCapacity},
    },
    screens::{Screen, gameplay::GameplayState},
    theme::prelude::*,
};

const SANITY_BAR_WIDTH: f32 = 220.0;
const SANITY_BAR_HEIGHT: f32 = 20.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameplayState::Spawning), despawn_hud);
    app.add_systems(
        OnEnter(GameplayState::Playing),
        spawn_hud.run_if(not(any_with_component::<HudRoot>)),
    );
    app.add_systems(
        Update,
        (
            update_sanity_hud,
            update_inventory_hud,
            update_interact_prompt,
        )
            .in_set(GameSystems::Update),
    );
}

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct HudRoot;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct SanityBarFill;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct SanityTextLabel;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct InventorySlotsContainer;

#[derive(Component, Debug, Clone, Copy, Default)]
#[component(immutable)]
struct InteractPromptText;

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("Gameplay HUD"),
        HudRoot,
        DespawnOnExit(Screen::Gameplay),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Pickable::IGNORE,
        children![
            // Top-Left: Sanity Bar
            (
                Name::new("Sanity HUD"),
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
                            BackgroundColor(Color::srgb(0.32, 0.72, 0.85)),
                        )],
                    ),
                ],
            ),
            // Bottom-Left: Player Inventory Slots
            (
                Name::new("Inventory HUD"),
                InventorySlotsContainer,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(20),
                    left: px(20),
                    flex_direction: FlexDirection::Row,
                    column_gap: px(8),
                    padding: UiRect::all(px(10)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.75)),
            ),
            // Bottom-Center: Interaction Prompt
            (
                Name::new("Interact Prompt"),
                InteractPromptText,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(32),
                    left: percent(42),
                    ..default()
                },
                Text::new(""),
                TextFont::from_font_size(22.0),
                TextColor(ui_palette::LABEL_TEXT),
            ),
        ],
    ));
}

fn despawn_hud(mut commands: Commands, hud_q: Query<Entity, With<HudRoot>>) {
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

fn update_inventory_hud(
    mut commands: Commands,
    player_q: Query<(&Storage, &StorageCapacity), (With<Player>, Changed<Storage>)>,
    items_q: Query<(&Name, &Sprite), With<Item>>,
    container_q: Query<(Entity, Option<&Children>), With<InventorySlotsContainer>>,
) {
    let Ok((storage, capacity)) = player_q.single() else {
        return;
    };
    let Ok((container, children)) = container_q.single() else {
        return;
    };

    if let Some(children) = children {
        for child in children {
            commands.entity(*child).despawn();
        }
    }

    commands.entity(container).with_children(|parent| {
        for slot_idx in 0..capacity.0 {
            if let Some(&item_entity) = storage.items().get(slot_idx)
                && let Ok((name, sprite)) = items_q.get(item_entity)
            {
                let image_node = if let Some(atlas) = sprite.texture_atlas.clone() {
                    ImageNode::from_atlas_image(sprite.image.clone(), atlas)
                } else {
                    ImageNode::new(sprite.image.clone())
                };
                parent.spawn((
                    Name::new(format!("Inventory Slot {slot_idx}")),
                    Node {
                        min_width: px(96),
                        height: px(48),
                        padding: UiRect::horizontal(px(10)),
                        align_items: AlignItems::Center,
                        column_gap: px(8),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.20, 0.28, 0.9)),
                    children![
                        (
                            Node {
                                width: px(32),
                                height: px(32),
                                ..default()
                            },
                            image_node
                        ),
                        (
                            Text::new(name.as_str()),
                            TextFont::from_font_size(16.0),
                            TextColor(ui_palette::HEADER_TEXT),
                        ),
                    ],
                ));
            } else {
                parent.spawn((
                    Name::new(format!("Empty Slot {slot_idx}")),
                    Node {
                        width: px(96),
                        height: px(48),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.10, 0.10, 0.14, 0.7)),
                    children![(
                        Text::new("Empty"),
                        TextFont::from_font_size(14.0),
                        TextColor(Color::srgba(0.5, 0.5, 0.55, 0.8)),
                    )],
                ));
            }
        }
    });
}

fn update_interact_prompt(
    rapier_context: ReadRapierContext,
    stage: If<Res<State<RitualStage>>>,
    player_q: Query<(Entity, &Storage), With<Player>>,
    storages_q: Query<(&Name, &Storage), Without<Player>>,
    spot_q: Query<(), With<RitualSpot>>,
    items_q: Query<&ItemKind, With<Item>>,
    mut prompt_q: Query<&mut Text, With<InteractPromptText>>,
) {
    let Ok(mut prompt) = prompt_q.single_mut() else {
        return;
    };
    let Ok((player_entity, player_storage)) = player_q.single() else {
        prompt.0.clear();
        return;
    };
    let Ok(context) = rapier_context.single() else {
        prompt.0.clear();
        return;
    };

    for (e1, e2, intersecting) in context.intersection_pairs_with(player_entity) {
        if !intersecting {
            continue;
        }
        let target = if e1 == player_entity { e2 } else { e1 };

        if spot_q.contains(target) {
            let current = *stage.get();
            if let Some(needed) = current.required_item() {
                let has_item = player_storage
                    .items()
                    .iter()
                    .any(|&item_e| items_q.get(item_e).is_ok_and(|&k| k == needed));
                prompt.0 = if has_item {
                    format!("[E] {}", current.action_label())
                } else {
                    format!("Need {}", needed.display_name())
                };
            }
            return;
        }

        if let Ok((name, storage)) = storages_q.get(target) {
            prompt.0 = if storage.items().is_empty() {
                format!("{name} (Empty)")
            } else {
                format!("[E] Search {name} ({})", storage.items().len())
            };
            return;
        }
    }

    prompt.0.clear();
}
