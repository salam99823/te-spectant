//! The game over menu.

use bevy::prelude::*;

use crate::{
    screens::{
        Screen,
        gameplay::{GameplayState, RetryGameplay},
    },
    theme::widget,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameplayState::GameOver), spawn_game_over_menu);
}

fn spawn_game_over_menu(mut commands: Commands) {
    commands.spawn((
        widget::ui_root("Game Over Menu"),
        GlobalZIndex(2),
        BackgroundColor(Color::srgba(0.05, 0.0, 0.02, 0.88)),
        DespawnOnExit(GameplayState::GameOver),
        children![
            widget::header("Your mind shattered"),
            widget::button("Retry", retry_on_click),
            widget::button("Quit to title", quit_to_title),
        ],
    ));
}

fn retry_on_click(_: On<PointerClick>, mut commands: Commands) {
    commands.trigger(RetryGameplay);
}

fn quit_to_title(_: On<PointerClick>, mut next_screen: ResMut<NextState<Screen>>) {
    next_screen.set(Screen::Title);
}
