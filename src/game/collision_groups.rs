use bevy_rapier2d::prelude::*;

pub const PLAYER: Group = Group::GROUP_1;
pub const ENEMY: Group = Group::GROUP_2;
pub const WALL: Group = Group::GROUP_3;
pub const TRIGGER: Group = Group::GROUP_4;
pub const INTERACTABLE: Group = Group::GROUP_5;

pub const PLAYER_COLLISION_FILTERS: Group = WALL.union(ENEMY).union(TRIGGER).union(INTERACTABLE);
