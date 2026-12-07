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
        scene::{
            RoomId,
            transition::{
                PLAYER_START_TARGET, TransitionTrigger, TransitionTriggerTarget, TriggerTargetName,
                UnresolvedTargetMarker,
            },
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
    camera_q: Single<&GlobalTransform, With<MainCamera>>,
    mut triggers_q: Query<
        (
            Entity,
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
        (Entity, &Name, &GlobalTransform),
        (
            With<RoomId>,
            Without<TransitionTrigger>,
            Without<TransitionTriggerTarget>,
        ),
    >,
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

    let mut target_entries: Vec<(String, String)> = targets_q
        .iter()
        .map(|(t_name, _, child_of)| {
            let owner_name = room_list
                .iter()
                .find(|(e, _)| *e == child_of.parent())
                .map(|(_, n)| n.clone())
                .unwrap_or_default();
            (t_name.as_str().to_string(), owner_name)
        })
        .collect();
    target_entries.sort_by(|a, b| a.0.cmp(&b.0));

    egui::Window::new("Trigger & Target Editor (F3)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        ui.horizontal(|ui| {
            if ui.button("+ New Trigger").clicked()
                && let Some((spawn_room, _)) = &active_room
            {
                let (default_target, dest_room) = target_entries
                    .first()
                    .cloned()
                    .unwrap_or_else(|| (String::new(), "Room".to_string()));
                let trigger_name = if dest_room.is_empty() {
                    "DoorToRoom".to_string()
                } else {
                    format!("DoorTo{dest_room}")
                };
                let entity = commands
                    .spawn((
                        Name::new(trigger_name),
                        Transform::default(),
                        Collider::cuboid(32.0, 32.0),
                        TransitionTrigger(Entity::PLACEHOLDER),
                        TriggerTargetName(default_target.clone()),
                        UnresolvedTargetMarker(default_target),
                        ChildOf(*spawn_room),
                    ))
                    .id();
                state.selected = Some(entity);
            }

            if ui.button("+ New Target").clicked()
                && let Some((spawn_room, spawn_room_name)) = &active_room
            {
                let entity = commands
                    .spawn((
                        Name::new(format!("{spawn_room_name}From")),
                        TransitionTriggerTarget,
                        Transform::default(),
                        ChildOf(*spawn_room),
                    ))
                    .id();
                state.selected = Some(entity);
            }
        });

        ui.separator();

        let mut has_selection = false;

        if let Some(selected) = state.selected {
            if let Ok((_, mut name, mut transform, mut collider, mut target_name, child_of)) =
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
                        for (t_name, _) in &target_entries {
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

                if let Some((_, dest_room)) =
                    target_entries.iter().find(|(t, _)| *t == target_name.0)
                    && !dest_room.is_empty()
                {
                    ui.horizontal(|ui| {
                        ui.label("Auto-Name:");
                        let door_preset = format!("DoorTo{dest_room}");
                        if ui.button(&door_preset).clicked() {
                            *name = Name::new(door_preset);
                        }
                        let ladder_preset = format!("LadderTo{dest_room}");
                        if ui.button(&ladder_preset).clicked() {
                            *name = Name::new(ladder_preset);
                        }
                    });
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
                let current_room = child_of.parent();
                let room_name = room_list
                    .iter()
                    .find(|(e, _)| *e == current_room)
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("Room");
                let old_name = name.as_str().to_string();
                let mut name_str = old_name.clone();

                let mut apply_target_rename = |new_name: String| {
                    *name = Name::new(new_name.clone());
                    for (trig_entity, _, _, _, mut trig_target, _) in &mut triggers_q {
                        if trig_target.0 == old_name {
                            trig_target.0 = new_name.clone();
                            commands
                                .entity(trig_entity)
                                .insert(UnresolvedTargetMarker(new_name.clone()));
                        }
                    }
                };

                ui.horizontal(|ui| {
                    ui.label("Target Name:");
                    if ui.text_edit_singleline(&mut name_str).changed() {
                        apply_target_rename(name_str.clone());
                    }
                });

                egui::ComboBox::from_label("Auto-Name From")
                    .selected_text("Pick source room...")
                    .show_ui(ui, |ui| {
                        for (r_entity, src_name) in &room_list {
                            if *r_entity == current_room {
                                continue;
                            }
                            let generated = format!("{room_name}From{src_name}");
                            if ui.selectable_label(false, &generated).clicked() {
                                apply_target_rename(generated);
                            }
                        }
                    });

                if ui.button("Set as PlayerStart").clicked() {
                    apply_target_rename(PLAYER_START_TARGET.to_string());
                }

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
