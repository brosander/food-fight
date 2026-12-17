pub mod collision;
pub mod loading;

use bevy::prelude::*;

use crate::states::{GameSessionActive, GameState};

/// Marker component for solid wall/obstacle entities.
#[derive(Component)]
pub struct Wall {
    pub half_size: Vec2,
}

pub const ARENA_HALF: Vec2 = Vec2::new(384.0, 224.0);
pub const CAMERA_SCALE: f32 = 2.0 / 3.0;
pub const CAMERA_CENTER_Y: f32 = 32.0;

pub const fn cafeteria_point(x: f32, y: f32) -> Vec2 {
    Vec2::new(x * 0.8, y * 0.7)
}

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(GameState::Playing),
            loading::spawn_cafeteria.run_if(not(resource_exists::<GameSessionActive>)),
        )
        .add_systems(
            FixedUpdate,
            (
                collision::wall_collision_system,
                collision::projectile_wall_collision_system,
            )
                .run_if(in_state(GameState::Playing)),
        );
    }
}
