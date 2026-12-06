use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use bevy_rapier2d::prelude::*;

use crate::{
    PausableSystems,
    dev_tools::scene_editor::{
        EditorMode, EditorState, NoclipState, drag_selected, draw_checkbox_controls,
        draw_cuboid_transform_inspector, draw_selection_gizmo, draw_status_footer, nudge_selected,
        select_target,
    },
    game::{
        GameSystems,
        scene::{RoomId, Wall},
    },
    screens::Screen,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            select_target::<Wall>,
            drag_selected::<Wall>,
            nudge_selected::<Wall>,
            draw_selection_gizmo::<Wall>,
        )
            .chain()
            .run_if(in_state(EditorMode::Wall))
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );

    app.add_systems(
        EguiPrimaryContextPass,
        wall_editor_ui.run_if(in_state(Screen::Gameplay).and_then(in_state(EditorMode::Wall))),
    );
}

fn wall_editor_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut noclip: ResMut<NoclipState>,
    mut walls_q: Query<(&mut Transform, &mut Collider, &ChildOf), With<Wall>>,
    rooms_q: Query<(Entity, &Name), With<RoomId>>,
    mut commands: Commands,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let room_list: Vec<(Entity, String)> = rooms_q
        .iter()
        .map(|(e, n)| (e, n.as_str().to_string()))
        .collect();

    egui::Window::new("Wall Editor (F2)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        if ui.button("+ New Wall").clicked()
            && let Some((first_room, _)) = room_list.first()
        {
            let entity = commands
                .spawn((
                    Wall,
                    Transform::default(),
                    Collider::cuboid(32.0, 32.0),
                    ChildOf(*first_room),
                ))
                .id();
            state.selected = Some(entity);
        }

        ui.separator();

        let mut has_selection = false;
        if let Some(selected) = state.selected
            && let Ok((mut transform, mut collider, child_of)) = walls_q.get_mut(selected)
        {
            has_selection = true;
            ui.label(format!("Selected: {selected:?}"));
            draw_cuboid_transform_inspector(
                ui,
                &mut commands,
                selected,
                child_of,
                &mut transform,
                &mut collider,
                &room_list,
                "Room",
            );
        } else {
            ui.label("Click any wall collider to select & drag.");
        }

        draw_status_footer(ui, &state, has_selection);
    });

    Ok(())
}
