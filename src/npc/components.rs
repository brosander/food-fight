//! NPC entity components.
//!
//! `NpcState` drives the state machine: Patrolling → Suspicious → Chasing → Returning.
//! `NpcAuthority` holds detection parameters (radius, FOV angle, catch radius).
//! `Caught` is applied to *players* caught by an NPC, not to the NPC itself.

use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcRole {
    Teacher,
    Principal,
    LunchLady,
    #[allow(dead_code)]
    Janitor, // planned fourth NPC role
}

#[derive(Component)]
pub struct NpcAuthority {
    pub role: NpcRole,
    pub detection_radius: f32,
    /// FOV in radians (e.g., PI/3 for 60 degrees each side of facing direction).
    pub detection_angle: f32,
    pub move_speed: f32,
    pub catch_radius: f32,
}

#[derive(Component)]
pub enum NpcState {
    Patrolling { waypoint_index: usize },
    Suspicious { timer: Timer },
    Chasing { target: Entity },
    Returning { waypoint_index: usize },
}

#[derive(Component)]
pub struct PatrolPath {
    pub waypoints: Vec<Vec2>,
}

/// NPC wanders randomly within a radius of a fixed center point.
#[derive(Component)]
pub struct WanderZone {
    pub center: Vec2,
    pub radius: f32,
}

/// Current random destination for a wandering NPC.
#[derive(Component)]
pub struct WanderTarget(pub Vec2);

/// Facing direction of the NPC (normalized).
#[derive(Component)]
pub struct Facing(pub Vec2);

/// Marker on players who are doing suspicious things.
#[derive(Component)]
pub struct Suspicious;

/// Applied to players caught by an NPC.
#[derive(Component)]
pub struct Caught {
    pub stun_timer: Timer,
    pub notice: Entity,
}

/// Applied to any NPC authority figure when struck by a food projectile.
/// While present, the NPC chases at 240 px/s (1.2× player speed).
#[derive(Component)]
pub struct Enraged;
