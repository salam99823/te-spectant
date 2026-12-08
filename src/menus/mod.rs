//! The game's menus and transitions between them.

use bevy::prelude::*;

mod credits;
mod game_over;
mod main;
mod pause;
mod settings;
mod victory;

pub(super) fn plugin(app: &mut App) {
    app.init_state::<Menu>();

    app.add_plugins((
        credits::plugin,
        game_over::plugin,
        main::plugin,
        pause::plugin,
        settings::plugin,
        victory::plugin,
    ));
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Menu {
    #[default]
    None,
    Main,
    Credits,
    Settings,
    Pause,
}
