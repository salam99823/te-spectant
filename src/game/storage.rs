use bevy::prelude::*;

const DEFAULT_STORAGE_CAPACITY: usize = 8;

pub(super) fn plugin(app: &mut App) {}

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

    pub fn is_full(&self, capacity: StorageCapacity) -> bool {
        self.0.len() >= capacity.0
    }
}

#[derive(
    Component, FromTemplate, Debug, Clone, Copy, Deref, DerefMut, PartialEq, Eq, Hash, Reflect,
)]
#[reflect(Component)]
#[relationship(relationship_target = Storage)]
pub struct StoredIn(#[entities] pub Entity);

#[derive(Component, FromTemplate, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Component)]
#[require(
    Transform,
    Visibility = Visibility::Hidden,
)]
pub struct Item;
