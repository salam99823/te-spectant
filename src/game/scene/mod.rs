use bevy::prelude::*;
use bevy_rapier2d::prelude::*;

use crate::{
    AppSystems, MainCamera,
    game::{
        PIXEL_SCALE,
        collision_groups::{PLAYER, WALL},
        ghost::Ghost,
        player::Player,
        scene::{
            deserialization::{
                GhostSpawnerConfig, MansionConfig, MansionRonLoader, RoomConfig, RoomRonLoader,
                TriggerConfig, TriggerTargetConfig, WallConfig,
            },
            transition::{
                PLAYER_START_TARGET, TransitionTrigger, TransitionTriggerTarget, TriggerTargetName,
                UnresolvedTargetMarker,
            },
        },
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
        .register_asset_loader(RoomRonLoader);

    app.add_systems(
        Update,
        (
            (load_mansion_handles, spawn_initial_rooms)
                .chain()
                .run_if(resource_exists::<CurrentMansionLoad>),
            finish_spawning.run_if(
                resource_exists::<CurrentMansionLoad>
                    .and_then(|res: Res<CurrentMansionLoad>| res.rooms_spawned)
                    .and_then(any_with_component::<RoomId>)
                    .and_then(not(any_with_component::<UnresolvedTargetMarker>)),
            ),
        )
            .in_set(AppSystems::Update)
            .run_if(in_state(GameplayState::Spawning)),
    );
}

#[derive(Resource)]
pub struct CurrentMansionLoad {
    pub mansion_handle: Handle<MansionConfig>,
    pub room_handles: Vec<Handle<RoomConfig>>,
    /// Scene root
    pub spawned_root: Option<Entity>,
    pub rooms_spawned: bool,
    pub player_start_world: Vec2,
}

#[derive(Component, Deref, DerefMut, Debug, Clone, Copy, Default)]
#[require(Transform, Visibility)]
#[component(immutable)]
pub struct RoomId(pub AssetId<RoomConfig>);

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

#[derive(Component, Debug, Clone, Copy, Default)]
#[require(
    Name::new("Scene"),
    Transform,
    Visibility,
    DespawnOnExit<Screen> = DespawnOnExit(Screen::Gameplay)
)]
#[component(immutable)]
pub struct RootMarker;

pub fn spawn_root(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mansion_handle = asset_server.load::<MansionConfig>("scenes/mansion.ron");

    let root = commands.spawn(RootMarker).id();
    commands.insert_resource(CurrentMansionLoad {
        mansion_handle,
        room_handles: Vec::new(),
        spawned_root: Some(root),
        rooms_spawned: false,
        player_start_world: Vec2::ZERO,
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
        state.room_handles.push(asset_server.load::<RoomConfig>(room_path));
    }
}

fn spawn_initial_rooms(
    mut commands: Commands,
    mut state: ResMut<CurrentMansionLoad>,
    room_assets: Res<Assets<RoomConfig>>,
    asset_server: Res<AssetServer>,
) {
    if state.rooms_spawned || state.room_handles.is_empty() {
        return;
    }
    if !state.room_handles.iter().all(|h| asset_server.is_loaded(h)) {
        return;
    }
    let Some(root_entity) = state.spawned_root else {
        return;
    };

    let mut player_start_world = Vec2::ZERO;
    commands.entity(root_entity).with_children(|parent| {
        for room_handle in &state.room_handles {
            let room_id = room_handle.id();
            let Some(config) = room_assets.get(room_handle) else {
                continue;
            };
            let image_handle = asset_server.load(&config.image_path);
            if let Some(target) =
                config.trigger_targets.iter().find(|t| t.name == PLAYER_START_TARGET)
            {
                player_start_world = config.translation + target.position;
            }
            spawn_room(parent, room_id, config, image_handle);
        }
    });

    state.player_start_world = player_start_world;
    state.rooms_spawned = true;
}

fn finish_spawning(
    mut commands: Commands,
    state: Res<CurrentMansionLoad>,
    mut collision_events: MessageReader<CollisionEvent>,
    mut next_gameplay_state: ResMut<NextState<GameplayState>>,
    targets_q: Query<(&Name, &Transform, &ChildOf), With<TransitionTriggerTarget>>,
    rooms_q: Query<&Transform, (With<RoomId>, Without<TransitionTriggerTarget>)>,
    mut camera_q: Query<
        &mut Transform,
        (
            With<MainCamera>,
            Without<RoomId>,
            Without<TransitionTriggerTarget>,
        ),
    >,
) {
    collision_events.clear();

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

    if let Some(root_entity) = state.spawned_root {
        let start_tf = Transform::from_translation(start_pos.extend(0.0));
        commands.entity(root_entity).with_child((
            Player,
            start_tf,
            GlobalTransform::from(start_tf),
        ));
    }

    if let Ok(mut cam_tf) = camera_q.single_mut() {
        cam_tf.translation.x = start_pos.x;
        cam_tf.translation.y = start_pos.y;
    }

    commands.remove_resource::<CurrentMansionLoad>();
    next_gameplay_state.set(GameplayState::Playing);
}

fn spawn_room(
    parent: &mut ChildSpawnerCommands,
    id: AssetId<RoomConfig>,
    config: &RoomConfig,
    image_handle: Handle<Image>,
) {
    let mut sprite = Sprite::from_image(image_handle);
    sprite.custom_size = Some(Vec2::splat(ROOM_CUSTOM_SIZE as f32));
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
        parent.spawn((
            Ghost::with_waypoints(spawner.position, spawner.waypoints.clone()),
            Transform::from_translation(spawn_pos),
        ));
    }
}
