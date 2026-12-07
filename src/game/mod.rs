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

/// Runs if current screen state is Gameplay
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameSystems;
