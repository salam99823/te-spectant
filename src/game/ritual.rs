use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
};
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::prelude::ActionState;

use crate::{
    AppSystems,
    asset_tracking::LoadResource,
    game::{
        GameSystems, PIXEL_SCALE,
        collision_groups::{INTERACTABLE, PLAYER},
        ghost::Ghost,
        player::{Player, PlayerAction},
        storage::{Item, ItemKind, Storage},
    },
    screens::{Screen, gameplay::GameplayState},
};

const PENTAGRAM_CUSTOM_SIZE: f32 = 48.0 * PIXEL_SCALE as f32;
const ITEM_PROP_SIZE: f32 = 16.0 * PIXEL_SCALE as f32;

pub(super) fn plugin(app: &mut App) {
    app.load_resource::<RitualAssets>();
    app.add_sub_state::<RitualStage>();

    app.add_systems(
        Update,
        interact_with_ritual_spot.in_set(AppSystems::Update).in_set(GameSystems::Update),
    );

    app.add_systems(OnEnter(RitualStage::PentagramDrawn), on_pentagram_drawn);
    app.add_systems(OnEnter(RitualStage::CandlesPlaced), on_candles_placed);
    app.add_systems(OnEnter(RitualStage::CandlesLit), on_candles_lit);
    app.add_systems(OnEnter(RitualStage::CrossPlaced), on_cross_placed);
    app.add_systems(OnEnter(RitualStage::Completed), on_ritual_completed);
}

#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GameplayState = GameplayState::Playing)]
pub enum RitualStage {
    #[default]
    Empty,
    PentagramDrawn,
    CandlesPlaced,
    CandlesLit,
    CrossPlaced,
    Completed,
}

impl RitualStage {
    pub fn required_item(self) -> Option<ItemKind> {
        match self {
            Self::Empty => Some(ItemKind::Chalk),
            Self::PentagramDrawn => Some(ItemKind::Candles),
            Self::CandlesPlaced => Some(ItemKind::Lighter),
            Self::CandlesLit => Some(ItemKind::Cross),
            Self::CrossPlaced => Some(ItemKind::Bible),
            Self::Completed => None,
        }
    }

    pub fn action_label(self) -> &'static str {
        match self {
            Self::Empty => "Draw Pentagram",
            Self::PentagramDrawn => "Place Candles",
            Self::CandlesPlaced => "Light Candles",
            Self::CandlesLit => "Throw Cross",
            Self::CrossPlaced => "Read Bible",
            Self::Completed => "Ritual Complete",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Empty => Self::PentagramDrawn,
            Self::PentagramDrawn => Self::CandlesPlaced,
            Self::CandlesPlaced => Self::CandlesLit,
            Self::CandlesLit => Self::CrossPlaced,
            Self::CrossPlaced | Self::Completed => Self::Completed,
        }
    }

    pub fn consumes_item(self) -> bool {
        matches!(self, Self::PentagramDrawn | Self::CandlesLit)
    }
}

#[derive(Resource, Asset, Clone, Reflect)]
#[reflect(Resource)]
pub struct RitualAssets {
    #[dependency]
    pub pentagram: Handle<Image>,
    #[dependency]
    pub items: Handle<Image>,
}

impl FromWorld for RitualAssets {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            pentagram: assets.load("images/pentagram.png"),
            items: assets.load("images/items.png"),
        }
    }
}

#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
#[require(
    Name::new("RitualSpot"),
    Transform,
    Visibility::Hidden,
    Sensor,
    CollisionGroups::new(INTERACTABLE, PLAYER),
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(on_add = add_pentagram_sprite)]
#[component(immutable)]
pub struct RitualSpot;

#[derive(Component)]
#[component(immutable)]
struct RitualCandlesProp;

fn add_pentagram_sprite(mut world: DeferredWorld, hooks: HookContext) {
    let entity = hooks.entity;
    let pentagram_handle = world.resource::<RitualAssets>().pentagram.clone();
    let mut sprite = Sprite::from_image(pentagram_handle);
    sprite.custom_size = Some(Vec2::new(
        PENTAGRAM_CUSTOM_SIZE,
        PENTAGRAM_CUSTOM_SIZE * 0.72,
    ));
    world.commands().entity(entity).insert(sprite);
}

fn interact_with_ritual_spot(
    mut commands: Commands,
    rapier_context: ReadRapierContext,
    stage: Res<State<RitualStage>>,
    mut next_stage: ResMut<NextState<RitualStage>>,
    player_q: Query<(Entity, &ActionState<PlayerAction>, &Storage), With<Player>>,
    items_q: Query<&ItemKind, With<Item>>,
    spot_q: Query<Entity, With<RitualSpot>>,
) {
    let current = *stage.get();
    let Some(needed) = current.required_item() else {
        return;
    };

    let Ok((player_entity, action, storage)) = player_q.single() else {
        return;
    };
    if !action.just_pressed(&PlayerAction::Interact) {
        return;
    }

    let Ok(context) = rapier_context.single() else {
        return;
    };
    let overlapping_spot = context
        .intersection_pairs_with(player_entity)
        .any(|(e1, e2, intersecting)| intersecting && (spot_q.contains(e1) || spot_q.contains(e2)));
    if !overlapping_spot {
        return;
    }

    let Some(&matching_item) = storage
        .items()
        .iter()
        .find(|&&item_e| items_q.get(item_e).is_ok_and(|&kind| kind == needed))
    else {
        return;
    };

    if current.consumes_item() {
        commands.entity(matching_item).despawn();
    }

    next_stage.set(current.next());
}

fn on_pentagram_drawn(mut spot_q: Query<&mut Visibility, With<RitualSpot>>) {
    for mut vis in &mut spot_q {
        *vis = Visibility::Visible;
    }
}

fn on_candles_placed(
    mut commands: Commands,
    ritual_assets: Res<RitualAssets>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    spot_q: Query<Entity, With<RitualSpot>>,
) {
    let Ok(spot_entity) = spot_q.single() else {
        return;
    };
    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(32),
        5,
        1,
        None,
        None,
    ));
    let mut sprite = Sprite::from_atlas_image(
        ritual_assets.items.clone(),
        TextureAtlas {
            layout,
            index: ItemKind::Candles.atlas_index(),
        },
    );
    sprite.custom_size = Some(Vec2::splat(ITEM_PROP_SIZE));
    sprite.color = Color::srgb(0.65, 0.65, 0.7);

    commands.entity(spot_entity).with_child((
        Name::new("Ritual Candles"),
        RitualCandlesProp,
        sprite,
        Transform::from_xyz(0.0, 28.0, 0.2),
    ));
}

fn on_candles_lit(mut candles_q: Query<&mut Sprite, With<RitualCandlesProp>>) {
    for mut sprite in &mut candles_q {
        sprite.color = Color::srgb(1.4, 1.15, 0.75);
    }
}

fn on_cross_placed(
    mut commands: Commands,
    ritual_assets: Res<RitualAssets>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    spot_q: Query<Entity, With<RitualSpot>>,
) {
    let Ok(spot_entity) = spot_q.single() else {
        return;
    };
    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(32),
        5,
        1,
        None,
        None,
    ));
    let mut sprite = Sprite::from_atlas_image(
        ritual_assets.items.clone(),
        TextureAtlas {
            layout,
            index: ItemKind::Cross.atlas_index(),
        },
    );
    sprite.custom_size = Some(Vec2::splat(ITEM_PROP_SIZE));

    commands.entity(spot_entity).with_child((
        Name::new("Ritual Cross"),
        sprite,
        Transform::from_xyz(0.0, -8.0, 0.3),
    ));
}

fn on_ritual_completed(
    mut commands: Commands,
    ghosts_q: Query<Entity, With<Ghost>>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
) {
    for ghost in &ghosts_q {
        commands.entity(ghost).despawn();
    }
    next_gameplay_state.set(GameplayState::Victory);
}
