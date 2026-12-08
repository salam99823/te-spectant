use bevy::prelude::*;

use crate::{
    screens::{
        Screen,
        gameplay::{GameplayState, RetryGameplay},
    },
    theme::widget,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameplayState::Victory), spawn_victory_menu);
}

fn spawn_victory_menu(mut commands: Commands) {
    commands.spawn((
        widget::ui_root("Victory Menu"),
        GlobalZIndex(2),
        BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.88)),
        DespawnOnExit(GameplayState::Victory),
        children![
            widget::header("The spirit has been banished"),
            widget::button("Play Again", retry_on_click),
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
