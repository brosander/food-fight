//! Player entity components.
//!
//! Core bundle: `Player` + `Health` + `Velocity` + `ControllerLink` +
//! `ControllerInput`. `ControllerLink` binds the entity to a specific controller;
//! `ControllerInput` is populated each frame by the active input backend.

use bevy::prelude::*;

use crate::input::ControllerId;

#[derive(Component)]
pub struct Player {
    pub id: u8,
    pub speed: f32,
}

pub const ROUND_HEALTH: f32 = 80.0;

#[derive(Component)]
pub struct Health(pub f32);

impl Health {
    pub fn fraction(&self) -> f32 {
        (self.0 / ROUND_HEALTH).clamp(0.0, 1.0)
    }
}

#[derive(Component)]
pub struct Velocity(pub Vec2);

/// Links this player to a specific controller for input.
#[derive(Component)]
pub struct ControllerLink(pub ControllerId);

/// Marker for a player who has been eliminated and banished to a corner detention table.
#[derive(Component)]
pub struct Eliminated;

/// World positions of the 4 corner detention tables, indexed by player.id - 1.
/// Order: bottom-left, bottom-right, top-left, top-right.
pub const DETENTION_CORNERS: [Vec2; 4] = [
    crate::map::cafeteria_point(-400.0, -260.0),
    crate::map::cafeteria_point(400.0, -260.0),
    crate::map::cafeteria_point(-400.0, 260.0),
    crate::map::cafeteria_point(400.0, 260.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::components::FoodType;

    #[test]
    fn six_normal_pizza_hits_end_a_round_but_five_do_not() {
        let pizza = FoodType::Pizza.stats().damage;
        let after_five = Health(pizza.mul_add(-5.0, ROUND_HEALTH));
        let after_six = Health(pizza.mul_add(-6.0, ROUND_HEALTH));
        assert!((Health(ROUND_HEALTH).fraction() - 1.0).abs() < f32::EPSILON);
        assert!(after_five.fraction() > 0.0);
        assert!(after_six.fraction() < f32::EPSILON);
    }
}
