use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    AppSystems, PausableSystems,
    game::{
        GameSystems, PIXEL_SCALE,
        collision_groups::{PLAYER, WALL},
        ghost::Ghost,
        player::Player,
        scene::{
            hot_reload::UnresolvedTargetMarker,
            serialization::{
                GhostSpawnerConfig, MansionConfig, MansionRonLoader, RoomConfig, RoomRonLoader,
                TriggerConfig, TriggerTargetConfig, WallConfig,
            },
            transition::{TransitionTrigger, TransitionTriggerTarget, TriggerTargetName},
        },
    },
    screens::Screen,
};

pub mod hot_reload;
pub mod serialization;
pub mod transition;

const ROOM_SPRITE_SIZE: u32 = 256;

#[derive(Resource)]
pub struct CurrentMansionLoad {
    pub mansion_handle: Handle<MansionConfig>,
    pub room_handles: Vec<Handle<RoomConfig>>,
    /// Scene root
    pub spawned_root: Option<Entity>,
}

#[derive(Component, Debug, Clone, Copy, Default, Reflect)]
#[reflect(Component)]
#[require(
    Name::new("Wall"),
    Transform,
    Visibility,
    CollisionGroups::new(WALL, PLAYER),
    SolverGroups::new(WALL, PLAYER)
)]
#[component(immutable)]
pub struct Wall;

#[derive(Component, Debug, Clone, Copy, Default, Deref, DerefMut)]
#[require(Transform, Visibility)]
#[component(immutable)]
pub struct RoomId(pub AssetId<RoomConfig>);

#[derive(Component, Debug, Clone, Copy, Default)]
#[require(
    Name::new("Scene"),
    Transform,
    Visibility,
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(immutable)]
pub struct RootMarker;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((transition::plugin, hot_reload::plugin));

    app.init_asset::<MansionConfig>()
        .init_asset::<RoomConfig>()
        .register_asset_loader(MansionRonLoader)
        .register_asset_loader(RoomRonLoader);

    app.add_systems(
        Update,
        (load_mansion_handles, spawn_initial_rooms)
            .in_set(AppSystems::Update)
            .in_set(PausableSystems)
            .in_set(GameSystems)
            .run_if(resource_exists::<CurrentMansionLoad>),
    );
    app.add_systems(OnEnter(Screen::Gameplay), spawn_root);
}

pub fn spawn_root(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mansion_handle = asset_server.load::<MansionConfig>("scenes/mansion.ron");

    let root = commands.spawn(RootMarker).with_child(Player).id();
    commands.insert_resource(CurrentMansionLoad {
        mansion_handle,
        room_handles: Vec::new(),
        spawned_root: Some(root),
    });
}

fn load_mansion_handles(
    mut state: ResMut<CurrentMansionLoad>,
    mansion_assets: Res<Assets<MansionConfig>>,
    asset_server: Res<AssetServer>,
) {
    if !state.room_handles.is_empty() {
        return;
    }
    let Some(mansion) = mansion_assets.get(&state.mansion_handle) else {
        return;
    };

    for room_path in &mansion.rooms {
        state
            .room_handles
            .push(asset_server.load::<RoomConfig>(room_path));
    }
}

fn spawn_initial_rooms(
    mut commands: Commands,
    state: Res<CurrentMansionLoad>,
    room_assets: Res<Assets<RoomConfig>>,
    asset_server: Res<AssetServer>,
    existing_rooms: Query<&RoomId>,
) {
    if state.room_handles.is_empty() {
        return;
    }
    let all_rooms_ready = state.room_handles.iter().all(|h| asset_server.is_loaded(h));
    if !all_rooms_ready {
        return;
    }
    let Some(Ok(mut root)) = state.spawned_root.map(|entity| commands.get_entity(entity)) else {
        return;
    };

    for room_handle in &state.room_handles {
        let room_id = room_handle.id();
        let already_exists = existing_rooms.iter().any(|marker| marker.0 == room_id);
        if already_exists {
            continue;
        }
        let Some(config) = room_assets.get(room_handle) else {
            continue;
        };
        let image_handle = asset_server.load(&config.image_path);

        root.with_children(|parent| {
            spawn_room(parent, room_id, config, image_handle);
        });
    }
}

fn spawn_room(
    parent: &mut ChildSpawnerCommands,
    id: AssetId<RoomConfig>,
    config: &RoomConfig,
    image_handle: Handle<Image>,
) {
    let mut sprite = Sprite::from_image(image_handle);
    sprite.custom_size = Some(Vec2::splat(ROOM_SPRITE_SIZE as f32) * PIXEL_SCALE);
    parent
        .spawn((
            Name::new(config.name.clone()),
            RoomId(id),
            Transform::from_translation(config.translation.extend(0.0)),
            sprite,
        ))
        .with_children(|room| {
            spawn_walls(room, &config.walls);
            spawn_triggers(room, &config.triggers);
            spawn_trigger_targets(room, &config.trigger_targets);
            spawn_ghost_spawners(room, &config.ghost_spawners);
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
        let mut waypoints = spawner.waypoints.clone();
        if waypoints.is_empty() {
            waypoints.push(spawner.position);
        }
        parent.spawn((
            Ghost::with_waypoints(spawner.position, waypoints),
            Transform::from_translation(spawn_pos),
        ));
    }
}
