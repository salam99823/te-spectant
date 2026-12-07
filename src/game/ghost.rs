use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
    sprite::Anchor,
};
use bevy_rapier2d::prelude::*;

#[cfg(feature = "dev")]
use crate::dev_tools::scene_editor::EditorMode;
use crate::{
    AppSystems, PausableSystems,
    asset_tracking::LoadResource,
    game::{
        GameSystems, PIXEL_SCALE,
        collision_groups::{ENEMY, PLAYER},
        movement::MovementController,
        player::{Player, Sanity},
        scene::{ROOM_CUSTOM_HALF_SIZE, RoomId},
    },
};

const GHOST_SPRITE_SIZE: u32 = 32;
const GHOST_CUSTOM_SIZE: u32 = GHOST_SPRITE_SIZE * PIXEL_SCALE;
const DETECTION_RADIUS: f32 = 380.0;
const WAYPOINT_REACH_DIST: f32 = 16.0;
const CATCH_SANITY_LOSS: f32 = 25.0;
const CATCH_COOLDOWN_SECS: f32 = 1.5;

pub(super) fn plugin(app: &mut App) {
    app.load_resource::<GhostAssets>();
    app.add_systems(
        Update,
        (
            tick_ghost_timers.in_set(AppSystems::TickTimers),
            (
                #[cfg(feature = "dev")]
                update_ghost_ai.run_if(not(in_state(EditorMode::Ghost))),
                #[cfg(not(feature = "dev"))]
                update_ghost_ai,
                update_ghost_facing,
                animate_ghost_float,
                check_ghost_player_catch,
            )
                .chain()
                .in_set(AppSystems::Update),
        )
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );
}

#[derive(Resource, Asset, Clone, Reflect)]
#[reflect(Resource)]
pub struct GhostAssets {
    #[dependency]
    pub sprite: Handle<Image>,
}

impl FromWorld for GhostAssets {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            sprite: assets.load("images/ghost.png"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
pub enum GhostBehavior {
    #[default]
    Patrol,
    Chase,
}

#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
#[require(
    Name::new("Ghost"),
    Transform,
    MovementController {
        intent: Vec2::ZERO,
        max_speed: 210.0,
        acceleration: 1400.0,
    },
    RigidBody::Dynamic,
    Sensor,
    ActiveEvents::COLLISION_EVENTS,
    CollisionGroups::new(ENEMY, PLAYER),
    Collider::ball(24.0),
)]
#[component(on_add = add_ghost_sprite)]
pub struct Ghost {
    pub behavior: GhostBehavior,
    /// Room-local spawn position (restored when entering Ghost Editor).
    pub spawn_position: Vec2,
    /// Room-local patrol waypoints.
    pub waypoints: Vec<Vec2>,
    pub current_waypoint: usize,
    /// Cooldown timer after catching the player so sanity isn't drained every frame.
    pub catch_cooldown: Timer,
}

impl Ghost {
    pub fn with_waypoints(spawn_position: Vec2, mut waypoints: Vec<Vec2>) -> Self {
        if waypoints.is_empty() {
            waypoints.push(spawn_position);
        }
        let mut timer = Timer::from_seconds(CATCH_COOLDOWN_SECS, TimerMode::Once);
        timer.finish();
        Self {
            behavior: GhostBehavior::Patrol,
            spawn_position,
            waypoints,
            current_waypoint: 0,
            catch_cooldown: timer,
        }
    }
}

impl Default for Ghost {
    fn default() -> Self {
        Self::with_waypoints(Vec2::ZERO, vec![Vec2::ZERO])
    }
}

fn add_ghost_sprite(mut world: DeferredWorld, hooks: HookContext) {
    let entity = hooks.entity;
    let sprite_handle = world.resource::<GhostAssets>().sprite.clone();
    let mut texture_atlas_layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();

    let layout = TextureAtlasLayout::from_grid(UVec2::splat(GHOST_SPRITE_SIZE), 1, 4, None, None);
    let texture_atlas_layout = texture_atlas_layouts.add(layout);

    let mut sprite = Sprite::from_atlas_image(
        sprite_handle,
        TextureAtlas {
            layout: texture_atlas_layout,
            index: 0,
        },
    );
    sprite.custom_size = Some(Vec2::splat(GHOST_CUSTOM_SIZE as f32));
    sprite.color = Color::srgba(1.0, 1.0, 1.0, 0.85);

    world.commands().entity(entity).insert(sprite);
}

fn tick_ghost_timers(time: Res<Time>, mut ghost_q: Query<&mut Ghost>) {
    for mut ghost in &mut ghost_q {
        ghost.catch_cooldown.tick(time.delta());
    }
}

fn update_ghost_ai(
    player_q: Query<&GlobalTransform, With<Player>>,
    rooms_q: Query<&GlobalTransform, (With<RoomId>, Without<Ghost>)>,
    mut ghost_q: Query<(
        &Transform,
        &GlobalTransform,
        Option<&ChildOf>,
        &mut Ghost,
        &mut MovementController,
    )>,
) {
    let Ok(player_gt) = player_q.single() else {
        return;
    };
    let player_world_pos = player_gt.translation().xy();

    for (local_tf, ghost_gt, child_of, mut ghost, mut controller) in &mut ghost_q {
        let ghost_world_pos = ghost_gt.translation().xy();

        let player_in_same_room = child_of
            .and_then(|parent| rooms_q.get(parent.parent()).ok())
            .map(|room_gt| {
                let offset = (player_world_pos - room_gt.translation().xy()).abs();
                offset.x <= ROOM_CUSTOM_HALF_SIZE as f32 && offset.y <= ROOM_CUSTOM_HALF_SIZE as f32
            })
            .unwrap_or(false);

        let to_player = player_world_pos - ghost_world_pos;
        let dist_to_player = to_player.length();

        ghost.behavior = if player_in_same_room && dist_to_player <= DETECTION_RADIUS {
            GhostBehavior::Chase
        } else {
            GhostBehavior::Patrol
        };

        match ghost.behavior {
            GhostBehavior::Chase => {
                controller.intent = to_player.normalize_or_zero();
            }
            GhostBehavior::Patrol => {
                if ghost.waypoints.is_empty() {
                    controller.intent = Vec2::ZERO;
                    continue;
                }
                let target = ghost.waypoints[ghost.current_waypoint];
                let to_waypoint = target - local_tf.translation.xy();

                if to_waypoint.length() <= WAYPOINT_REACH_DIST {
                    ghost.current_waypoint = (ghost.current_waypoint + 1) % ghost.waypoints.len();
                    controller.intent = Vec2::ZERO;
                } else {
                    controller.intent = to_waypoint.normalize_or_zero();
                }
            }
        }
    }
}

fn update_ghost_facing(mut ghost_q: Query<(&MovementController, &mut Sprite), With<Ghost>>) {
    for (controller, mut sprite) in &mut ghost_q {
        if controller.intent == Vec2::ZERO {
            continue;
        }
        let Some(atlas) = sprite.texture_atlas.as_mut() else {
            continue;
        };

        // Frame 0: front-left, 1: front-right, 2: back-left, 3: back-right
        let is_back = controller.intent.y > 0.1;
        let is_left = controller.intent.x < -0.1;

        atlas.index = match (is_back, is_left) {
            (false, true) => 0,
            (false, false) => 1,
            (true, true) => 2,
            (true, false) => 3,
        };
    }
}

fn animate_ghost_float(
    time: Res<Time>,
    mut ghost_q: Query<(Entity, &Ghost, &mut Sprite, &mut Anchor)>,
) {
    let t = time.elapsed_secs();
    for (entity, ghost, mut sprite, mut anchor) in &mut ghost_q {
        // Offset phase per entity so multiple ghosts don't bob in robotic unison
        let phase = entity.index().index() as f32 * 1.7;
        let speed = match ghost.behavior {
            GhostBehavior::Patrol => 3.0,
            GhostBehavior::Chase => 5.5,
        };
        let bob = (t * speed + phase).sin() * 0.08;
        *anchor = Anchor(Vec2::new(0.0, bob));

        // Subtle spectral alpha pulse
        let alpha = 0.78 + (t * 2.5 + phase).cos() * 0.12;
        sprite.color.set_alpha(alpha);
    }
}

fn check_ghost_player_catch(
    mut collision_events: MessageReader<CollisionEvent>,
    mut ghost_q: Query<&mut Ghost>,
    mut player_q: Query<&mut Sanity, With<Player>>,
) {
    for event in collision_events.read() {
        let CollisionEvent::Started(e1, e2, _) = event else {
            continue;
        };

        let (ghost_entity, player_entity) = if ghost_q.contains(*e1) && player_q.contains(*e2) {
            (*e1, *e2)
        } else if ghost_q.contains(*e2) && player_q.contains(*e1) {
            (*e2, *e1)
        } else {
            continue;
        };

        let Ok(mut ghost) = ghost_q.get_mut(ghost_entity) else {
            continue;
        };
        if !ghost.catch_cooldown.is_finished() {
            continue;
        }

        let Ok(mut sanity) = player_q.get_mut(player_entity) else {
            continue;
        };

        ghost.catch_cooldown.reset();
        sanity.current = (sanity.current - CATCH_SANITY_LOSS).max(0.0);
        info!(
            "Ghost caught player! Sanity: {}/{}",
            sanity.current, sanity.max
        );

        if sanity.current <= 0.0 {
            info!("Sanity depleted! Player lost.");
        }
    }
}
