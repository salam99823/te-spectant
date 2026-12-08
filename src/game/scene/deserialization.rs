use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    prelude::*,
    reflect::TypePath,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallConfig {
    pub half_extents: Vec2,
    pub position: Vec2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerTargetConfig {
    pub name: String,
    pub position: Vec2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerConfig {
    pub name: String,
    pub target_name: String,
    pub half_extents: Vec2,
    pub position: Vec2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhostSpawnerConfig {
    pub position: Vec2,
    #[serde(default)]
    pub waypoints: Vec<Vec2>,
}

#[derive(Asset, Debug, Clone, TypePath, Serialize, Deserialize)]
pub struct ItemConfig {
    pub name: String,
    #[serde(default)]
    pub kind: crate::game::storage::ItemKind,
    pub image_path: String,
    #[serde(skip)]
    #[dependency]
    pub image: Handle<Image>,
    #[serde(default)]
    pub texture_layout: Option<Vec2>,
}

#[derive(Asset, Debug, Clone, TypePath, Serialize, Deserialize)]
pub struct StorageConfig {
    pub name: String,
    pub position: Vec2,
    pub half_extents: Vec2,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[dependency]
    pub items: Vec<ItemConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RitualSpotConfig {
    pub position: Vec2,
    pub half_extents: Vec2,
}

#[derive(Asset, Debug, Clone, TypePath, Serialize, Deserialize)]
pub struct RoomConfig {
    pub name: String,
    pub image_path: String,
    #[serde(skip)]
    #[dependency]
    pub image: Handle<Image>,
    pub translation: Vec2,
    pub walls: Vec<WallConfig>,
    pub triggers: Vec<TriggerConfig>,
    pub trigger_targets: Vec<TriggerTargetConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ghost_spawners: Vec<GhostSpawnerConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[dependency]
    pub storages: Vec<StorageConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ritual_spot: Option<RitualSpotConfig>,
}

#[derive(Asset, Debug, Clone, TypePath, Serialize, Deserialize)]
pub struct MansionConfig {
    #[serde(rename = "rooms")]
    pub rooms_paths: Vec<String>,
    #[serde(skip)]
    #[dependency]
    pub rooms: Vec<Handle<RoomConfig>>,
}

#[derive(Default, TypePath)]
pub struct MansionRonLoader;

impl AssetLoader for MansionRonLoader {
    type Asset = MansionConfig;
    type Error = LoaderError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut b = Vec::new();
        reader.read_to_end(&mut b).await?;
        let mut config: MansionConfig = ron::de::from_bytes(&b)?;
        config.rooms = config.rooms_paths.iter().map(|path| load_context.load(path)).collect();
        Ok(config)
    }

    fn extensions(&self) -> &[&str] {
        &["mansion.ron"]
    }
}

#[derive(Debug, Error)]
pub enum LoaderError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("RON error: {0}")]
    Ron(#[from] ron::error::SpannedError),
}

#[derive(Default, TypePath)]
pub struct RoomRonLoader;

impl AssetLoader for RoomRonLoader {
    type Asset = RoomConfig;
    type Error = LoaderError;
    type Settings = ();

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut b = Vec::new();
        reader.read_to_end(&mut b).await?;
        let mut config: RoomConfig = ron::de::from_bytes(&b)?;
        config.image = load_context.load(&config.image_path);
        for storage in &mut config.storages {
            for item in &mut storage.items {
                item.image = load_context.load(&item.image_path);
            }
        }
        Ok(config)
    }

    fn extensions(&self) -> &[&str] {
        &["room.ron", "ron"]
    }
}
