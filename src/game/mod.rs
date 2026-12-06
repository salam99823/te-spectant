use bevy::prelude::*;

use crate::screens::Screen;

mod animation;
pub mod collision_groups;
mod movement;
pub mod player;
pub mod scene;

const PIXEL_SCALE: f32 = 4.0;

/// Runs if current screen state is Gameplay and EGUI don't want any input
#[derive(SystemSet, Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct GameSystems;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        animation::plugin,
        scene::plugin,
        movement::plugin,
        player::plugin,
    ));
    app.configure_sets(Update, GameSystems.run_if(in_state(Screen::Gameplay)));
}
