use bevy::prelude::*;

use crate::screens::Screen;

mod animation;
pub mod collision_groups;
pub mod ghost;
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
    ));
    app.configure_sets(Update, GameSystems.run_if(in_state(Screen::Gameplay)));
}

/// Runs if current screen state is Gameplay
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameSystems;
