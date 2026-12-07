use std::time::Duration;

use bevy::prelude::*;
use rand::prelude::*;

use crate::{
    AppSystems, PausableSystems,
    audio::sound_effect,
    game::{
        GameSystems,
        movement::{FacingDirection, MovementController},
        player::PlayerAssets,
    },
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            update_animation_timer.in_set(AppSystems::TickTimers),
            (
                update_animation_movement,
                update_animation_atlas,
                trigger_step_sound_effect,
            )
                .chain()
                .in_set(AppSystems::Update),
        )
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
pub enum PlayerAnimationState {
    #[default]
    Idling,
    Walking,
}

/// Component that tracks player's animation state.
/// It is tightly bound to the texture atlas we use.
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component)]
pub struct PlayerAnimation {
    timer: Timer,
    frame: usize,
    state: PlayerAnimationState,
    changed: bool,
}

impl PlayerAnimation {
    /// The number of idle frames.
    const IDLE_FRAMES: usize = 1;
    /// The duration of each idle frame.
    const IDLE_INTERVAL: Duration = Duration::from_secs(1);
    /// The number of walking frames.
    const WALKING_FRAMES: usize = 3;
    /// The duration of each walking frame.
    const WALKING_INTERVAL: Duration = Duration::from_millis(200);

    fn idling() -> Self {
        Self {
            timer: Timer::new(Self::IDLE_INTERVAL, TimerMode::Repeating),
            state: PlayerAnimationState::Idling,
            ..default()
        }
    }

    fn walking() -> Self {
        Self {
            timer: Timer::new(Self::WALKING_INTERVAL, TimerMode::Repeating),
            state: PlayerAnimationState::Walking,
            ..default()
        }
    }

    /// Update animation timers.
    pub fn update_timer(&mut self, delta: Duration) {
        self.timer.tick(delta);
        if !self.timer.is_finished() {
            return;
        }
        self.frame = (self.frame + 1)
            % match self.state {
                PlayerAnimationState::Idling => Self::IDLE_FRAMES,
                PlayerAnimationState::Walking => Self::WALKING_FRAMES,
            };
    }

    /// Update animation state if it changes.
    pub fn update_state(&mut self, state: PlayerAnimationState) {
        if self.state == state {
            return;
        }
        match state {
            PlayerAnimationState::Idling => *self = Self::idling(),
            PlayerAnimationState::Walking => *self = Self::walking(),
        }
        self.changed = true;
    }

    /// Whether animation changed this tick.
    pub fn changed(&self) -> bool {
        self.changed || self.timer.is_finished()
    }

    /// Return sprite index in the atlas for the given facing direction.
    pub fn get_atlas_index(&self, facing: FacingDirection) -> usize {
        facing.atlas_row_offset() + self.frame
    }
}

/// Update the animation timer.
fn update_animation_timer(time: Res<Time>, mut query: Query<&mut PlayerAnimation>) {
    for mut animation in &mut query {
        animation.update_timer(time.delta());
    }
}

/// Update the sprite direction and animation state (idling/walking).
fn update_animation_movement(
    mut player_query: Query<(
        &MovementController,
        &mut FacingDirection,
        &mut PlayerAnimation,
    )>,
) {
    for (controller, mut facing, mut animation) in &mut player_query {
        if controller.intent == Vec2::ZERO {
            animation.update_state(PlayerAnimationState::Idling);
        } else {
            let new_facing = FacingDirection::from_vec2(controller.intent);
            if *facing != new_facing {
                *facing = new_facing;
            }
            animation.update_state(PlayerAnimationState::Walking);
        }
    }
}

/// Update the texture atlas to reflect changes in the animation or facing direction.
fn update_animation_atlas(
    mut query: Query<(Ref<FacingDirection>, &mut PlayerAnimation, &mut Sprite)>,
) {
    for (facing, mut animation, mut sprite) in &mut query {
        let Some(atlas) = sprite.texture_atlas.as_mut() else {
            continue;
        };
        if animation.changed() || facing.is_changed() {
            atlas.index = animation.get_atlas_index(*facing);
            animation.changed = false;
        }
    }
}

/// If the player is moving, play a step sound effect synchronized with the
/// animation.
fn trigger_step_sound_effect(
    mut commands: Commands,
    player_assets: If<Res<PlayerAssets>>,
    step_query: Query<&PlayerAnimation>,
) {
    for animation in &step_query {
        if animation.state == PlayerAnimationState::Walking
            && animation.changed()
            && animation.frame == 2
            && let Some(random_step) = player_assets.steps.choose(&mut rand::rng())
        {
            commands.spawn(sound_effect(random_step.clone()));
        }
    }
}
