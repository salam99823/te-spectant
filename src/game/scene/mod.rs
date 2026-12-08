use bevy::{ecs::relationship::RelatedSpawnerCommands, prelude::*};
use bevy_rapier2d::prelude::*;

use crate::{
    AppSystems, MainCamera,
    asset_tracking::LoadResource,
    game::{
        PIXEL_SCALE,
        collision_groups::{INTERACTABLE, PLAYER, WALL},
        ghost::Ghost,
        player::Player,
        scene::{
            deserialization::{
                GhostSpawnerConfig, MansionConfig, MansionRonLoader, RoomConfig, RoomRonLoader,
                StorageConfig, TriggerConfig, TriggerTargetConfig, WallConfig,
            },
            transition::{
                PLAYER_START_TARGET, TransitionTrigger, TransitionTriggerTarget, TriggerTargetName,
                UnresolvedTargetMarker,
            },
        },
        storage::{Item, ItemImagePath, Storage, StorageCapacity, StoredIn},
    },
    screens::{Screen, gameplay::GameplayState},
};

pub mod deserialization;
pub mod transition;

pub const ROOM_SPRITE_SIZE: u32 = 256;
pub const ROOM_CUSTOM_SIZE: u32 = ROOM_SPRITE_SIZE * PIXEL_SCALE;
pub const ROOM_CUSTOM_HALF_SIZE: u32 = ROOM_CUSTOM_SIZE / 2;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((transition::plugin,));

    app.init_asset::<MansionConfig>()
        .init_asset::<RoomConfig>()
        .register_asset_loader(MansionRonLoader)
        .register_asset_loader(RoomRonLoader)
        .load_resource::<MansionAssets>();

    app.add_systems(
        Update,
        (
            check_mansion_ready.pipe(spawn_rooms),
            find_player_start.pipe(spawn_player_and_start).run_if(
                any_with_component::<RoomHandle>
                    .and_then(not(any_with_component::<UnresolvedTargetMarker>)),
            ),
        )
            .in_set(AppSystems::Update)
            .run_if(in_state(GameplayState::Spawning)),
    );
}

#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
#[require(
    Name::new("Wall"),
    Transform,
    Visibility,
    CollisionGroups::new(WALL, PLAYER),
    SolverGroups::new(WALL, PLAYER),
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(immutable)]
pub struct Wall;

#[derive(Component, Deref, DerefMut, Debug, Clone, Default)]
#[require(
    Transform,
    Visibility,
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(immutable)]
pub struct RoomHandle(pub Handle<RoomConfig>);

#[derive(Component, Deref, DerefMut, Debug, Clone, Default)]
#[require(
    Name::new("Scene"),
    Transform,
    Visibility,
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(immutable)]
pub struct MansionHandle(pub Handle<MansionConfig>);

#[derive(Resource, Asset, Clone, Reflect)]
#[reflect(Resource)]
pub struct MansionAssets {
    #[dependency]
    pub mansion: Handle<MansionConfig>,
}

impl FromWorld for MansionAssets {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            mansion: assets.load("scenes/mansion.ron"),
        }
    }
}

pub fn spawn_root(mut commands: Commands, mansion_assets: Res<MansionAssets>) {
    commands.spawn(MansionHandle(mansion_assets.mansion.clone()));
}

fn check_mansion_ready(
    root: Query<(Entity, &MansionHandle), Without<Children>>,
    asset_server: Res<AssetServer>,
) -> Option<(Entity, Handle<MansionConfig>)> {
    let (root_entity, mansion) = root.single().ok()?;
    asset_server
        .is_loaded_with_dependencies(&mansion.0)
        .then(|| (root_entity, mansion.0.clone()))
}

fn spawn_rooms(
    In(ready): In<Option<(Entity, Handle<MansionConfig>)>>,
    mut commands: Commands,
    mansion_assets: Res<Assets<MansionConfig>>,
    room_assets: Res<Assets<RoomConfig>>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let Some((root_entity, mansion_handle)) = ready else {
        return;
    };
    let Some(mansion_config) = mansion_assets.get(&mansion_handle) else {
        return;
    };

    commands.entity(root_entity).with_children(|parent| {
        for room_handle in &mansion_config.rooms {
            let Some(config) = room_assets.get(room_handle) else {
                continue;
            };
            spawn_room(
                parent,
                room_handle.clone(),
                config,
                config.image.clone(),
                &mut atlas_layouts,
            );
        }
    });
}

fn find_player_start(
    root: Query<(Entity, &Children), With<MansionHandle>>,
    targets_q: Query<(&Name, &Transform, &ChildOf), With<TransitionTriggerTarget>>,
    rooms_q: Query<&Transform, (With<RoomHandle>, Without<TransitionTriggerTarget>)>,
) -> Option<(Entity, Vec2)> {
    let (root_entity, _) = root.single().ok()?;
    let start_pos = targets_q
        .iter()
        .find(|(name, _, _)| name.as_str() == PLAYER_START_TARGET)
        .and_then(|(_, target_tf, child_of)| {
            rooms_q
                .get(child_of.parent())
                .ok()
                .map(|room_tf| room_tf.translation.xy() + target_tf.translation.xy())
        })
        .unwrap_or_else(|| {
            warn!("Could not find target '{PLAYER_START_TARGET}', defaulting to (0, 0)");
            Vec2::ZERO
        });

    Some((root_entity, start_pos))
}

fn spawn_player_and_start(
    In(spawn_data): In<Option<(Entity, Vec2)>>,
    mut commands: Commands,
    mut collision_events: MessageReader<CollisionEvent>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
    mut camera_q: Query<&mut Transform, With<MainCamera>>,
) {
    let Some((root_entity, start_pos)) = spawn_data else {
        return;
    };

    collision_events.clear();

    let start_tf = Transform::from_translation(start_pos.extend(0.0));
    commands
        .entity(root_entity)
        .with_child((Player, start_tf, GlobalTransform::from(start_tf)));

    if let Ok(mut cam_tf) = camera_q.single_mut() {
        cam_tf.translation.x = start_pos.x;
        cam_tf.translation.y = start_pos.y;
    }

    next_gameplay_state.set(GameplayState::Playing);
}

fn spawn_room(
    parent: &mut ChildSpawnerCommands,
    handle: Handle<RoomConfig>,
    config: &RoomConfig,
    image_handle: Handle<Image>,
    atlas_layouts: &mut Assets<TextureAtlasLayout>,
) {
    let mut sprite = Sprite::from_image(image_handle);
    sprite.custom_size = Some(Vec2::splat(ROOM_CUSTOM_SIZE as f32));
    parent
        .spawn((
            Name::new(config.name.clone()),
            RoomHandle(handle),
            Transform::from_translation(config.translation.extend(0.0)),
            sprite,
        ))
        .with_children(|room| {
            spawn_walls(room, &config.walls);
            spawn_triggers(room, &config.triggers);
            spawn_trigger_targets(room, &config.trigger_targets);
            spawn_ghost_spawners(room, &config.ghost_spawners);
            spawn_storages(room, &config.storages, atlas_layouts);
            if let Some(spot) = &config.ritual_spot {
                room.spawn((
                    crate::game::ritual::RitualSpot,
                    Transform::from_translation(spot.position.extend(0.5)),
                    Collider::cuboid(spot.half_extents.x, spot.half_extents.y),
                ));
            }
        });
}

fn spawn_walls(parent: &mut ChildSpawnerCommands, walls: &[WallConfig]) {
    for wall in walls {
        parent.spawn((
            Wall,
            Transform::from_translation(wall.position.extend(0.0)),
            Collider::cuboid(wall.half_extents.x, wall.half_extents.y),
        ));
    }
}

fn spawn_triggers(parent: &mut ChildSpawnerCommands, triggers: &[TriggerConfig]) {
    for trigger in triggers {
        parent.spawn((
            Name::new(trigger.name.clone()),
            Transform::from_translation(trigger.position.extend(0.0)),
            Collider::cuboid(trigger.half_extents.x, trigger.half_extents.y),
            TransitionTrigger(Entity::PLACEHOLDER),
            TriggerTargetName(trigger.target_name.clone()),
            UnresolvedTargetMarker(trigger.target_name.clone()),
        ));
    }
}

fn spawn_trigger_targets(parent: &mut ChildSpawnerCommands, targets: &[TriggerTargetConfig]) {
    for target in targets {
        parent.spawn((
            Name::new(target.name.clone()),
            TransitionTriggerTarget,
            Transform::from_translation(target.position.extend(0.0)),
        ));
    }
}

fn spawn_ghost_spawners(parent: &mut ChildSpawnerCommands, spawners: &[GhostSpawnerConfig]) {
    for spawner in spawners {
        let spawn_pos = spawner.position.extend(1.0);
        parent.spawn((
            Ghost::with_waypoints(spawner.position, spawner.waypoints.clone()),
            Transform::from_translation(spawn_pos),
        ));
    }
}

fn spawn_storages(
    parent: &mut ChildSpawnerCommands,
    storages: &[StorageConfig],
    atlas_layouts: &mut Assets<TextureAtlasLayout>,
) {
    for storage_config in storages {
        let spawn_pos = storage_config.position.extend(0.0);
        parent
            .spawn((
                Name::new(storage_config.name.clone()),
                Transform::from_translation(spawn_pos),
                Collider::cuboid(storage_config.half_extents.x, storage_config.half_extents.y),
                Sensor,
                CollisionGroups::new(INTERACTABLE, PLAYER),
                Storage::default(),
                StorageCapacity(storage_config.items.len()),
                DespawnOnExit(Screen::Gameplay),
            ))
            .with_related_entities(|storage: &mut RelatedSpawnerCommands<StoredIn>| {
                for item in &storage_config.items {
                    let layout = TextureAtlasLayout::from_grid(UVec2::splat(16), 5, 1, None, None);
                    let layout_handle = atlas_layouts.add(layout);
                    let sprite = Sprite::from_atlas_image(
                        item.image.clone(),
                        TextureAtlas {
                            layout: layout_handle,
                            index: item.kind.atlas_index(),
                        },
                    );
                    storage.spawn((
                        Name::new(item.name.clone()),
                        item.kind,
                        ItemImagePath(item.image_path.clone()),
                        sprite,
                        Visibility::Hidden,
                        Item,
                        DespawnOnExit(Screen::Gameplay),
                    ));
                }
            });
    }
}
