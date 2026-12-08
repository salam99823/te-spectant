use bevy::prelude::*;
use bevy_rapier2d::prelude::*;
use leafwing_input_manager::prelude::ActionState;
use serde::{Deserialize, Serialize};

use crate::{
    AppSystems,
    game::{
        GameSystems,
        player::{Player, PlayerAction},
    },
};

const DEFAULT_STORAGE_CAPACITY: usize = 8;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        find_interactable_storage
            .pipe(loot_storage)
            .in_set(AppSystems::Update)
            .in_set(GameSystems::Update),
    );
}

#[derive(Component, FromTemplate, Debug, Clone, PartialEq, Eq, Hash, Reflect)]
#[reflect(Component)]
pub struct Item;

#[derive(
    Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect, Default,
)]
#[reflect(Component)]
pub enum ItemKind {
    Lighter,
    Cross,
    #[default]
    Chalk,
    Candles,
    Bible,
}

impl ItemKind {
    pub const ALL: [Self; 5] = [
        Self::Lighter,
        Self::Cross,
        Self::Chalk,
        Self::Candles,
        Self::Bible,
    ];

    pub fn atlas_index(self) -> usize {
        match self {
            Self::Lighter => 0,
            Self::Cross => 1,
            Self::Chalk => 2,
            Self::Candles => 3,
            Self::Bible => 4,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Lighter => "Lighter",
            Self::Cross => "Cross",
            Self::Chalk => "Chalk",
            Self::Candles => "Candles",
            Self::Bible => "Bible",
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct ItemImagePath(pub String);

#[derive(
    Component, FromTemplate, Debug, Clone, Copy, Deref, DerefMut, PartialEq, Eq, Hash, Reflect,
)]
#[reflect(Component)]
#[relationship(relationship_target = Storage)]
pub struct StoredIn(#[entities] pub Entity);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct StorageCapacity(pub usize);

impl Default for StorageCapacity {
    fn default() -> Self {
        Self(DEFAULT_STORAGE_CAPACITY)
    }
}

#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component)]
#[require(StorageCapacity)]
#[relationship_target(relationship = StoredIn, linked_spawn)]
pub struct Storage(Vec<Entity>);

impl Storage {
    pub fn items(&self) -> &[Entity] {
        &self.0
    }

    #[allow(unused)]
    pub fn is_full(&self, capacity: StorageCapacity) -> bool {
        self.0.len() >= capacity.0
    }
}

fn find_interactable_storage(
    rapier_context: ReadRapierContext,
    player_q: Query<(Entity, &ActionState<PlayerAction>), With<Player>>,
    storages_q: Query<&Storage, Without<Player>>,
) -> Option<(Entity, Entity)> {
    let (player_entity, action) = player_q.single().ok()?;
    if !action.just_pressed(&PlayerAction::Interact) {
        return None;
    }

    let context = rapier_context.single().ok()?;
    for (e1, e2, intersecting) in context.intersection_pairs_with(player_entity) {
        if !intersecting {
            continue;
        }
        let target = if e1 == player_entity { e2 } else { e1 };
        if storages_q.contains(target) {
            return Some((player_entity, target));
        }
    }

    None
}

fn loot_storage(
    In(pair): In<Option<(Entity, Entity)>>,
    mut commands: Commands,
    player_q: Query<(&Storage, &StorageCapacity), With<Player>>,
    storages_q: Query<&Storage, Without<Player>>,
) {
    let Some((player_entity, storage_entity)) = pair else {
        return;
    };
    let Ok((player_storage, &capacity)) = player_q.get(player_entity) else {
        return;
    };
    let Ok(target_storage) = storages_q.get(storage_entity) else {
        return;
    };

    let available_slots = capacity.0.saturating_sub(player_storage.items().len());
    if available_slots == 0 {
        return;
    }

    for &item_entity in target_storage.items().iter().take(available_slots) {
        commands.entity(item_entity).insert(StoredIn(player_entity));
    }
}
