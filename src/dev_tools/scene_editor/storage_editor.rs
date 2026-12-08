use bevy::{ecs::relationship::RelatedSpawnerCommands, prelude::*};
use bevy_inspector_egui::bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use bevy_rapier2d::prelude::*;

use crate::{
    MainCamera,
    dev_tools::scene_editor::{
        EditorMode, EditorState, NoclipState, closest_room_to_camera, drag_selected,
        draw_checkbox_controls, draw_cuboid_transform_inspector, draw_selection_gizmo,
        draw_status_footer, nudge_selected, select_target,
    },
    game::{
        GameSystems,
        collision_groups::{INTERACTABLE, PLAYER},
        player::Player,
        scene::RoomHandle,
        storage::{Item, ItemImagePath, ItemKind, Storage, StorageCapacity, StoredIn},
    },
    screens::Screen,
};

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_add_room_storage_selectable);

    app.add_systems(
        Update,
        (
            select_target::<RoomStorageSelectable>,
            drag_selected::<RoomStorageSelectable>,
            nudge_selected::<RoomStorageSelectable>,
            draw_storage_gizmos,
            draw_selection_gizmo::<RoomStorageSelectable>,
        )
            .chain()
            .run_if(in_state(EditorMode::Storage))
            .in_set(GameSystems::Update),
    );

    app.add_systems(
        EguiPrimaryContextPass,
        storage_editor_ui
            .run_if(in_state(Screen::Gameplay).and_then(in_state(EditorMode::Storage))),
    );
}

#[derive(Component)]
#[component(immutable)]
pub struct RoomStorageSelectable;

fn on_add_room_storage_selectable(
    add: On<Add<Storage>>,
    mut commands: Commands,
    player_q: Query<(), With<Player>>,
) {
    if !player_q.contains(add.entity) {
        commands.entity(add.entity).insert(RoomStorageSelectable);
    }
}

fn draw_storage_gizmos(
    state: Res<EditorState>,
    storages_q: Query<(Entity, &GlobalTransform, &Collider), With<RoomStorageSelectable>>,
    mut gizmos: Gizmos,
) {
    for (entity, storage_gt, collider) in &storages_q {
        if state.selected == Some(entity) {
            continue;
        }
        let Some(cuboid) = collider.as_cuboid() else {
            continue;
        };
        gizmos.rect_2d(
            Isometry2d::from_translation(storage_gt.translation().xy()),
            cuboid.half_extents() * 2.0,
            Color::srgb(0.95, 0.55, 0.15),
        );
    }
}

fn storage_editor_ui(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut state: ResMut<EditorState>,
    mut noclip: ResMut<NoclipState>,
    camera_q: Single<&GlobalTransform, With<MainCamera>>,
    mut storages_q: Query<
        (
            &mut Name,
            &mut Transform,
            &mut Collider,
            &Storage,
            &mut StorageCapacity,
            &ChildOf,
        ),
        With<RoomStorageSelectable>,
    >,
    mut items_q: Query<
        (&mut Name, &mut ItemKind, &mut ItemImagePath, &mut Sprite),
        (With<Item>, Without<RoomStorageSelectable>),
    >,
    rooms_q: Query<
        (Entity, &Name, &GlobalTransform),
        (
            With<RoomHandle>,
            Without<RoomStorageSelectable>,
            Without<Item>,
        ),
    >,
    mut contexts: EguiContexts,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut room_list: Vec<(Entity, &str)> =
        rooms_q.iter().map(|(e, n, _)| (e, n.as_str())).collect();
    room_list.sort_by(|a, b| a.1.cmp(b.1));

    let active_room =
        closest_room_to_camera(&rooms_q, &camera_q).or_else(|| room_list.first().copied());

    egui::Window::new("Storage Editor (F6)").show(ctx, |ui| {
        draw_checkbox_controls(ui, &mut state, &mut noclip);

        if ui.button("+ New Storage").clicked()
            && let Some((spawn_room, _)) = active_room
        {
            let entity = commands
                .spawn((
                    Name::new("Cabinet"),
                    Transform::default(),
                    Collider::cuboid(24.0, 24.0),
                    Sensor,
                    CollisionGroups::new(INTERACTABLE, PLAYER),
                    Storage::default(),
                    StorageCapacity(0),
                    DespawnOnExit(Screen::Gameplay),
                    ChildOf(spawn_room),
                ))
                .id();
            state.selected = Some(entity);
        }

        ui.separator();

        let mut has_selection = false;
        if let Some(selected) = state.selected
            && let Ok((mut name, mut transform, mut collider, storage, mut capacity, child_of)) =
                storages_q.get_mut(selected)
        {
            has_selection = true;
            ui.strong(format!("Selected Storage: {selected:?}"));

            let mut name_str = name.as_str().to_string();
            ui.horizontal(|ui| {
                ui.label("Name:");
                if ui.text_edit_singleline(&mut name_str).changed() {
                    *name = Name::new(name_str);
                }
            });

            draw_cuboid_transform_inspector(
                &mut commands,
                ui,
                selected,
                child_of,
                &mut transform,
                &mut collider,
                &room_list,
                "Owning Room",
            );

            ui.separator();
            ui.horizontal(|ui| {
                ui.strong(format!("Items ({})", storage.items().len()));
                if ui.button("+ Add Item").clicked() {
                    let default_kind = ItemKind::Chalk;
                    let default_path = "images/items.png".to_string();
                    let image_handle = asset_server.load(&default_path);
                    let layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
                        UVec2::splat(16),
                        5,
                        1,
                        None,
                        None,
                    ));
                    let sprite = Sprite::from_atlas_image(
                        image_handle,
                        TextureAtlas {
                            layout,
                            index: default_kind.atlas_index(),
                        },
                    );
                    commands.entity(selected).with_related_entities(
                        |rel: &mut RelatedSpawnerCommands<StoredIn>| {
                            rel.spawn((
                                Name::new(default_kind.display_name()),
                                default_kind,
                                ItemImagePath(default_path),
                                sprite,
                                Visibility::Hidden,
                                Item,
                                DespawnOnExit(Screen::Gameplay),
                            ));
                        },
                    );
                    capacity.0 = storage.items().len() + 1;
                }
            });

            let mut item_to_remove = None;
            let current_count = storage.items().len();
            for (idx, &item_entity) in storage.items().iter().enumerate() {
                let Ok((mut item_name, mut item_kind, mut image_path, mut sprite)) =
                    items_q.get_mut(item_entity)
                else {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.label(format!("#{idx}"));
                    egui::ComboBox::from_id_salt(("item_kind", item_entity))
                        .selected_text(item_kind.display_name())
                        .width(85.0)
                        .show_ui(ui, |ui| {
                            for kind in ItemKind::ALL {
                                if ui
                                    .selectable_value(&mut *item_kind, kind, kind.display_name())
                                    .changed()
                                {
                                    *item_name = Name::new(kind.display_name());
                                    if let Some(atlas) = sprite.texture_atlas.as_mut() {
                                        atlas.index = kind.atlas_index();
                                    }
                                }
                            }
                        });
                    let mut i_name = item_name.as_str().to_string();
                    if ui.add(egui::TextEdit::singleline(&mut i_name).desired_width(90.0)).changed()
                    {
                        *item_name = Name::new(i_name);
                    }
                    if ui
                        .add(egui::TextEdit::singleline(&mut image_path.0).desired_width(120.0))
                        .changed()
                    {
                        sprite.image = asset_server.load(&image_path.0);
                    }
                    if ui.small_button("X").clicked() {
                        item_to_remove = Some(item_entity);
                    }
                });
            }

            if let Some(item_entity) = item_to_remove {
                commands.entity(item_entity).despawn();
                capacity.0 = current_count.saturating_sub(1);
            }
        } else {
            ui.label("Click any storage (orange box) to select & edit.");
        }

        draw_status_footer(ui, &state, has_selection);
    });

    Ok(())
}
