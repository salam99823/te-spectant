use bevy::prelude::*;

mod animation;
pub mod collision_groups;
pub mod ghost;
pub mod hud;
pub mod movement;
pub mod player;
pub mod scene;

pub const PIXEL_SCALE: u32 = 4;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        animation::plugin,
        scene::plugin,
        movement::plugin,
        player::plugin,
        ghost::plugin,
        hud::plugin,
    ));
}

/// Runs during active gameplay in `Update`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameSystems;

/// Runs during active gameplay in `FixedUpdate` before physics step.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FixedGameSystems;
