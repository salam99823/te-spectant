use bevy::{ecs::query::QueryFilter, prelude::*};
use bevy_inspector_egui::bevy_egui::egui;
use bevy_rapier2d::prelude::*;

use crate::dev_tools::scene_editor::{EditorState, NoclipState};

pub(super) fn closest_room_to_camera<'a, F: QueryFilter>(
    rooms_q: &'a Query<(Entity, &Name, &GlobalTransform), F>,
    camera_gt: &GlobalTransform,
) -> Option<(Entity, &'a str)> {
    let cam_pos = camera_gt.translation().xy();
    rooms_q
        .iter()
        .min_by_key(|(_, _, gt)| gt.translation().xy().distance_squared(cam_pos) as i64)
        .map(|(e, n, _)| (e, n.as_str()))
}

pub(super) fn draw_room_selector<'a>(
    commands: &mut Commands,
    ui: &mut egui::Ui,
    selected: Entity,
    child_of: &ChildOf,
    room_list: &[(Entity, &'a str)],
    room_label: &str,
) -> &'a str {
    let current_room = child_of.parent();
    let room_name = room_list
        .iter()
        .find(|(e, _)| *e == current_room)
        .map(|(_, n)| *n)
        .unwrap_or("Unknown");

    egui::ComboBox::from_label(room_label)
        .selected_text(room_name)
        .show_ui(ui, |ui| {
            for &(room_entity, name) in room_list {
                if ui.selectable_label(room_entity == current_room, name).clicked()
                    && room_entity != current_room
                {
                    commands.entity(selected).insert(ChildOf(room_entity));
                }
            }
        });

    room_name
}

pub(super) fn draw_cuboid_transform_inspector(
    commands: &mut Commands,
    ui: &mut egui::Ui,
    selected: Entity,
    child_of: &ChildOf,
    transform: &mut Transform,
    collider: &mut Collider,
    room_list: &[(Entity, &str)],
    room_label: &str,
) {
    draw_room_selector(commands, ui, selected, child_of, room_list, room_label);

    ui.horizontal(|ui| {
        ui.label("Pos X:");
        ui.add(egui::DragValue::new(&mut transform.translation.x).speed(1.0));
        ui.label("Pos Y:");
        ui.add(egui::DragValue::new(&mut transform.translation.y).speed(1.0));
    });

    if let Some(mut cuboid) = collider.as_cuboid_mut() {
        let mut half = cuboid.half_extents();
        ui.horizontal(|ui| {
            ui.label("Half W:");
            let changed_width = ui
                .add(egui::DragValue::new(&mut half.x).range(1.0..=4000.0).speed(1.0))
                .changed();
            ui.label("Half H:");
            let changed_height = ui
                .add(egui::DragValue::new(&mut half.y).range(1.0..=4000.0).speed(1.0))
                .changed();
            if changed_width || changed_height {
                cuboid.set_half_extents(half);
            }
        });
    }
}

pub(super) fn draw_checkbox_controls(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    noclip: &mut NoclipState,
) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut state.snap_to_grid, "Grid Snap");
        if state.snap_to_grid {
            ui.add(
                egui::DragValue::new(&mut state.grid_size)
                    .range(1.0..=128.0)
                    .speed(1.0)
                    .suffix(" px"),
            );
        }
        ui.checkbox(&mut noclip.enabled, "Noclip (F5)");
    });
}

pub(super) fn draw_status_footer(ui: &mut egui::Ui, state: &EditorState, has_selection: bool) {
    if has_selection {
        ui.separator();
        ui.label("Arrows: Nudge (+Shift: 10px) | Ctrl+C: Duplicate | Del: Delete");
    }

    ui.separator();
    ui.label("Ctrl+S: Save all rooms back to assets/scenes/*.ron");
    if let Some(status) = state.status {
        ui.colored_label(egui::Color32::LIGHT_GREEN, format!("{status}"));
    }
}
