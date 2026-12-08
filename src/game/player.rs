//! Player-specific behavior.

use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
};
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::prelude::*;

use crate::{
    AppSystems,
    asset_tracking::LoadResource,
    game::{
        GameSystems, PIXEL_SCALE,
        animation::PlayerAnimation,
        collision_groups::{PLAYER, PLAYER_COLLISION_FILTERS},
        movement::{CameraFollowTarget, MovementController},
        storage::{Storage, StorageCapacity},
    },
    screens::Screen,
};

pub const PLAYER_SPRITE_SIZE: u32 = 32;
pub const PLAYER_CUSTOM_SIZE: u32 = PLAYER_SPRITE_SIZE * PIXEL_SCALE;

pub(super) fn plugin(app: &mut App) {
    app.load_resource::<PlayerAssets>();
    app.add_plugins((InputManagerPlugin::<PlayerAction>::default(),));
    app.add_observer(on_ghost_caught_player);

    app.add_systems(
        Update,
        record_player_input.in_set(AppSystems::RecordInput).in_set(GameSystems::Update),
    );
}

#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct GhostCaughtPlayer {
    #[event_target]
    pub player: Entity,
    pub sanity_loss: f32,
}

#[derive(Event, Debug, Clone, Copy)]
pub struct SanityDepleted;

#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Sanity {
    pub current: f32,
    pub max: f32,
}

impl Default for Sanity {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
        }
    }
}

#[derive(Actionlike, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum PlayerAction {
    #[actionlike(DualAxis)]
    Move,
    Interact,
}

impl PlayerAction {
    pub fn input_map() -> InputMap<PlayerAction> {
        InputMap::new([(PlayerAction::Interact, KeyCode::KeyE)])
            .with_dual_axis(PlayerAction::Move, VirtualDPad::wasd())
    }
}

#[derive(Resource, Asset, Clone, Reflect)]
#[reflect(Resource)]
pub struct PlayerAssets {
    #[dependency]
    sprite: Handle<Image>,
    #[dependency]
    pub steps: Vec<Handle<AudioSource>>,
}

impl FromWorld for PlayerAssets {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            sprite: assets.load("images/player.png"),
            steps: vec![],
        }
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Reflect, FromTemplate)]
#[reflect(Component)]
#[require(
    Name::new("Player"),
    InputMap<PlayerAction> = PlayerAction::input_map(),
    Transform,
    PlayerAnimation,
    CameraFollowTarget,
    MovementController,
    Sanity,
    Storage,
    StorageCapacity(5),
    RigidBody::Dynamic,
    CollisionGroups::new(PLAYER, PLAYER_COLLISION_FILTERS),
    Collider::capsule_y(12.0, 36.0),
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(on_add = add_sprite)]
#[component(immutable)]
pub struct Player;

fn add_sprite(mut world: DeferredWorld, hooks: HookContext) {
    let entity = hooks.entity;

    let player_assets = world.resource::<PlayerAssets>().clone();
    let mut texture_atlas_layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();

    let layout = TextureAtlasLayout::from_grid(UVec2::splat(PLAYER_SPRITE_SIZE), 3, 4, None, None);
    let texture_atlas_layout = texture_atlas_layouts.add(layout);

    let mut sprite = Sprite::from_atlas_image(
        player_assets.sprite.clone(),
        TextureAtlas {
            layout: texture_atlas_layout,
            index: 0,
        },
    );
    sprite.custom_size = Some(Vec2::splat(PLAYER_CUSTOM_SIZE as f32));

    world.commands().entity(entity).insert(sprite);
}

fn on_ghost_caught_player(
    catch: On<GhostCaughtPlayer>,
    mut commands: Commands,
    mut player_q: Query<&mut Sanity, With<Player>>,
) {
    let Ok(mut sanity) = player_q.get_mut(catch.player) else {
        return;
    };

    sanity.current = (sanity.current - catch.sanity_loss).max(0.0);
    if sanity.current <= 0.0 {
        commands.trigger(SanityDepleted);
    }
}

fn record_player_input(
    mut controller_query: Query<
        (&mut MovementController, &ActionState<PlayerAction>),
        With<Player>,
    >,
) {
    for (mut controller, action) in &mut controller_query {
        controller.intent = action.clamped_axis_pair(&PlayerAction::Move).normalize_or_zero();
    }
}
