use bevy::prelude::*;

pub use crate::screens::gameplay::GameSystems;

mod animation;
pub mod collision_groups;
pub mod ghost;
pub mod hud;
pub mod movement;
pub mod player;
pub mod ritual;
pub mod scene;
pub mod storage;

pub const PIXEL_SCALE: u32 = 4;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        animation::plugin,
        scene::plugin,
        movement::plugin,
        player::plugin,
        ghost::plugin,
        hud::plugin,
        storage::plugin,
        ritual::plugin,
    ));
}
