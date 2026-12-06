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
        scene::{
            RoomId,
            hot_reload::UnresolvedTargetMarker,
            transition::{TransitionTrigger, TransitionTriggerTarget, TriggerTargetName},
        },
    },
    screens::Screen,
};

#[derive(Component)]
pub struct TriggerEditorSelectable;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            tag_trigger_editor_entities,
            select_target::<TriggerEditorSelectable>,
            drag_selected::<TriggerEditorSelectable>,
            nudge_selected::<TriggerEditorSelectable>,
            draw_trigger_and_target_gizmos,
            draw_selection_gizmo::<TransitionTrigger>,
        )
            .chain()
            .run_if(in_state(EditorMode::Trigger))
            .in_set(GameSystems)
            .in_set(PausableSystems),
    );

    app.add_systems(
        EguiPrimaryContextPass,
        trigger_editor_ui
            .run_if(in_state(Screen::Gameplay).and_then(in_state(EditorMode::Trigger))),
    );
}

/// Automatically marks both triggers and trigger targets so one unified pick/drag/nudge pipeline handles both.
fn tag_trigger_editor_entities(
    mut commands: Commands,
    untagged_q: Query<
        Entity,
        (
            Or<(With<TransitionTrigger>, With<TransitionTriggerTarget>)>,
            Without<TriggerEditorSelectable>,
        ),
    >,
) {
    for entity in &untagged_q {
        commands.entity(entity).insert(TriggerEditorSelectable);
    }
}

fn draw_trigger_and_target_gizmos(
    state: Res<EditorState>,
    mut gizmos: Gizmos,
    triggers_q: Query<
        (Entity, &TransitionTrigger, &GlobalTransform, &Collider),
        With<TransitionTrigger>,
    >,
    targets_q: Query<(Entity, &GlobalTransform), With<TransitionTriggerTarget>>,
) {
    // Draw all targets as cyan circles + crosshairs
    for (entity, target_gt) in &targets_q {
        let pos = target_gt.translation().xy();
        let is_selected = state.selected == Some(entity);
        let color = if is_selected {
            Color::srgb(1.0, 0.9, 0.0)
        } else {
            Color::srgb(0.0, 0.9, 1.0)
        };
        let radius = if is_selected { 20.0 } else { 14.0 };
        gizmos.circle_2d(Isometry2d::from_translation(pos), radius, color);
        gizmos.line_2d(
            pos - Vec2::X * (radius + 6.0),
            pos + Vec2::X * (radius + 6.0),
            color,
        );
        gizmos.line_2d(
            pos - Vec2::Y * (radius + 6.0),
            pos + Vec2::Y * (radius + 6.0),
            color,
        );
    }

    // Draw all triggers + link lines to their resolved target points
    for (entity, trigger, trigger_gt, collider) in &triggers_q {
        let trigger_pos = trigger_gt.translation().xy();

        if state.selected != Some(entity)
            && let Some(cuboid) = collider.as_cuboid()
        {
            gizmos.rect_2d(
                Isometry2d::from_translation(trigger_pos),
                cuboid.half_extents() * 2.0,
                Color::srgb(0.2, 0.85, 0.4),
            );
        }

        if let Ok((_, target_gt)) = targets_q.get(trigger.0) {
            let line_color = if state.selected == Some(entity) || state.selected == Some(trigger.0)
            {
                Color::srgb(1.0, 0.9, 0.0)
            } else {
                Color::srgba(0.0, 0.9, 1.0, 0.45)
            };
            gizmos.line_2d(trigger_pos, target_gt.translation().xy(), line_color);
        }
    }
}

fn trigger_editor_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut noclip: ResMut<NoclipState>,
    mut triggers_q: Query<
        (
            &mut Name,
            &mut Transform,
            &mut Collider,
            &mut TriggerTargetName,
            &ChildOf,
        ),
        (With<TransitionTrigger>, Without<TransitionTriggerTarget>),
    >,
    mut targets_q: Query<
        (&mut Name, &mut Transform, &ChildOf),
        (With<TransitionTriggerTarget>, Without<TransitionTrigger>),
    >,
    rooms_q: Query<
        (Entity, &Name),
        (
            With<RoomId>,
            Without<TransitionTrigger>,
            Without<TransitionTriggerTarget>,
        ),
    >,
    mut commands: Commands,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let room_list: Vec<(Entity, String)> = rooms_q
        .iter()
        .map(|(e, n)| (e, n.as_str().to_string()))
        .collect();
    let target_names: Vec<String> = targets_q
        .iter()
        .map(|(n, _, _)| n.as_str().to_string())
        .collect();

    egui::Window::new("Trigger & Target Editor (F3)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        ui.horizontal(|ui| {
            if ui.button("+ New Trigger").clicked()
                && let Some((first_room, _)) = room_list.first()
            {
                let default_target = target_names.first().cloned().unwrap_or_default();
                let entity = commands
                    .spawn((
                        Name::new("NewTrigger"),
                        Transform::default(),
                        Collider::cuboid(32.0, 32.0),
                        TransitionTrigger(Entity::PLACEHOLDER),
                        TriggerTargetName(default_target.clone()),
                        UnresolvedTargetMarker(default_target),
                        ChildOf(*first_room),
                    ))
                    .id();
                state.selected = Some(entity);
            }

            if ui.button("+ New Target").clicked()
                && let Some((first_room, first_room_name)) = room_list.first()
            {
                let entity = commands
                    .spawn((
                        Name::new(format!("{first_room_name}_Spawn")),
                        TransitionTriggerTarget,
                        Transform::default(),
                        ChildOf(*first_room),
                    ))
                    .id();
                state.selected = Some(entity);
            }
        });

        ui.separator();

        let mut has_selection = false;

        if let Some(selected) = state.selected {
            if let Ok((mut name, mut transform, mut collider, mut target_name, child_of)) =
                triggers_q.get_mut(selected)
            {
                has_selection = true;
                ui.strong("Selected: TransitionTrigger");

                let mut name_str = name.as_str().to_string();
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    if ui.text_edit_singleline(&mut name_str).changed() {
                        *name = Name::new(name_str);
                    }
                });

                let mut target_changed = false;
                egui::ComboBox::from_label("Target Point")
                    .selected_text(&target_name.0)
                    .show_ui(ui, |ui| {
                        for t_name in &target_names {
                            if ui
                                .selectable_value(&mut target_name.0, t_name.clone(), t_name)
                                .changed()
                            {
                                target_changed = true;
                            }
                        }
                    });
                if target_changed {
                    commands
                        .entity(selected)
                        .insert(UnresolvedTargetMarker(target_name.0.clone()));
                }

                draw_cuboid_transform_inspector(
                    ui,
                    &mut commands,
                    selected,
                    child_of,
                    &mut transform,
                    &mut collider,
                    &room_list,
                    "Owning Room",
                );
            } else if let Ok((mut name, mut transform, child_of)) = targets_q.get_mut(selected) {
                has_selection = true;
                ui.strong("Selected: TransitionTriggerTarget");

                let old_name = name.as_str().to_string();
                let mut name_str = old_name.clone();
                ui.horizontal(|ui| {
                    ui.label("Target Name:");
                    if ui.text_edit_singleline(&mut name_str).changed() {
                        *name = Name::new(name_str.clone());
                        for (_, _, _, mut trig_target, _) in &mut triggers_q {
                            if trig_target.0 == old_name {
                                trig_target.0 = name_str.clone();
                            }
                        }
                    }
                });

                let current_room = child_of.parent();
                let room_name = room_list
                    .iter()
                    .find(|(e, _)| *e == current_room)
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("Unknown");
                egui::ComboBox::from_label("Owning Room")
                    .selected_text(room_name)
                    .show_ui(ui, |ui| {
                        for (room_entity, r_name) in &room_list {
                            if ui
                                .selectable_label(*room_entity == current_room, r_name.as_str())
                                .clicked()
                                && *room_entity != current_room
                            {
                                commands.entity(selected).insert(ChildOf(*room_entity));
                            }
                        }
                    });

                ui.horizontal(|ui| {
                    ui.label("Pos X:");
                    ui.add(egui::DragValue::new(&mut transform.translation.x).speed(1.0));
                    ui.label("Pos Y:");
                    ui.add(egui::DragValue::new(&mut transform.translation.y).speed(1.0));
                });
            } else {
                ui.label("Click any trigger (green box) or target (cyan crosshair).");
            }
        } else {
            ui.label("Click any trigger (green box) or target (cyan crosshair).");
        }
        draw_status_footer(ui, &state, has_selection);
    });
    Ok(())
}
