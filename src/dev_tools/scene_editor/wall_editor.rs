use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use bevy_rapier2d::prelude::*;

use crate::{
    MainCamera, PausableSystems,
    dev_tools::scene_editor::{
        EditorMode, EditorState, NoclipState, closest_room_to_camera, drag_selected,
        draw_checkbox_controls, draw_cuboid_transform_inspector, draw_selection_gizmo,
        draw_status_footer, nudge_selected, select_target,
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
    camera_q: Single<&GlobalTransform, With<MainCamera>>,
    mut walls_q: Query<(&mut Transform, &mut Collider, &ChildOf), With<Wall>>,
    rooms_q: Query<(Entity, &Name, &GlobalTransform), (With<RoomId>, Without<Wall>)>,
    mut commands: Commands,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut room_list: Vec<(Entity, String)> = rooms_q
        .iter()
        .map(|(e, n, _)| (e, n.as_str().to_string()))
        .collect();
    room_list.sort_by(|a, b| a.1.cmp(&b.1));

    let active_room =
        closest_room_to_camera(&camera_q, &rooms_q).or_else(|| room_list.first().cloned());

    egui::Window::new("Wall Editor (F2)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        if ui.button("+ New Wall").clicked()
            && let Some((spawn_room, _)) = &active_room
        {
            let entity = commands
                .spawn((
                    Wall,
                    Transform::default(),
                    Collider::cuboid(32.0, 32.0),
                    ChildOf(*spawn_room),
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
