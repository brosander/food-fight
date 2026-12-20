pub mod chase;
pub mod components;
pub mod detection;
mod detention;
pub mod patrol;

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::map::cafeteria_point;
use crate::sprites::{atlas_index, AnimationState, FrameRange, SpriteAssets};
use crate::states::{GameSessionActive, GameState, Gameplay};
use components::*;

pub struct NpcPlugin;

impl Plugin for NpcPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(GameState::Playing),
            spawn_npcs.run_if(not(resource_exists::<GameSessionActive>)),
        )
        .add_systems(
            FixedUpdate,
            (
                detection::suspicion_system,
                detection::launcher_alert_system,
                detection::detection_system,
                patrol::patrol_system,
                patrol::returning_system,
                patrol::wander_system,
                chase::chase_system,
                chase::catch_system,
                chase::caught_penalty_system,
                chase::expire_recovery,
            )
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            FixedUpdate,
            detention::teacher_chase
                .after(chase::catch_system)
                .after(chase::caught_penalty_system)
                .after(patrol::wander_system)
                .after(crate::player::movement::movement_system)
                .after(crate::combat::collision::food_player_collision_system)
                .after(crate::food::melee::baguette_swing_system)
                .after(crate::map::collision::wall_collision_system)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(OnEnter(GameState::RoundOver), detention::clear_notice);
    }
}

fn spawn_npcs(mut commands: Commands, sprite_assets: Res<SpriteAssets>) {
    // Teacher: wanders near the starting area between detention chases
    let teacher_start = cafeteria_point(-200.0, 0.0);
    let teacher_idle = atlas_index(0, 6, 7); // patrol_idle
    detention::spawn_notice(&mut commands);
    commands.spawn((
        Sprite {
            image: sprite_assets.teacher_image.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: sprite_assets.teacher_layout.clone(),
                index: teacher_idle,
            }),
            custom_size: Some(Vec2::splat(41.0)),
            ..default()
        },
        Transform::from_xyz(teacher_start.x, teacher_start.y, 1.5),
        NpcAuthority {
            role: NpcRole::Teacher,
            detection_radius: 150.0,
            detection_angle: PI / 3.0,
            move_speed: 80.0,
            catch_radius: 30.0,
        },
        NpcState::Patrolling { waypoint_index: 0 },
        WanderZone {
            center: teacher_start,
            radius: 80.0,
        },
        WanderTarget(teacher_start),
        detention::TeacherChase::default(),
        PatrolPath {
            waypoints: vec![teacher_start],
        },
        Facing(Vec2::Y),
        AnimationState::new(
            "patrol_idle",
            FrameRange {
                start: teacher_idle,
                end: teacher_idle,
                fps: 1.0,
                looping: true,
            },
        ),
        Gameplay,
    ));

    // Principal: slower, wider detection, patrols center area
    let principal_idle = atlas_index(0, 6, 7); // patrol_idle
    commands.spawn((
        Sprite {
            image: sprite_assets.principal_image.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: sprite_assets.principal_layout.clone(),
                index: principal_idle,
            }),
            custom_size: Some(Vec2::splat(46.0)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 1.5),
        NpcAuthority {
            role: NpcRole::Principal,
            detection_radius: 200.0,
            detection_angle: PI / 2.0,
            move_speed: 60.0,
            catch_radius: 35.0,
        },
        NpcState::Patrolling { waypoint_index: 0 },
        PatrolPath {
            waypoints: vec![
                cafeteria_point(0.0, 200.0),
                cafeteria_point(300.0, 0.0),
                cafeteria_point(0.0, -200.0),
                cafeteria_point(-300.0, 0.0),
            ],
        },
        Facing(Vec2::Y),
        AnimationState::new(
            "patrol_idle",
            FrameRange {
                start: principal_idle,
                end: principal_idle,
                fps: 1.0,
                looping: true,
            },
        ),
        Gameplay,
    ));

    // Lunch Lady: stationary near counter
    let ll_idle = atlas_index(0, 0, 6); // idle_stir frame 0
    commands.spawn((
        Sprite {
            image: sprite_assets.lunch_lady_image.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: sprite_assets.lunch_lady_layout.clone(),
                index: ll_idle,
            }),
            custom_size: Some(Vec2::splat(41.0)),
            ..default()
        },
        Transform::from_translation(Vec2::new(0.0, 141.0).extend(1.5)),
        NpcAuthority {
            role: NpcRole::LunchLady,
            detection_radius: 80.0,
            detection_angle: PI, // Full front hemisphere
            move_speed: 70.0,    // Normally stationary (at her waypoint), but can chase
            catch_radius: 40.0,
        },
        NpcState::Patrolling { waypoint_index: 0 },
        PatrolPath {
            waypoints: vec![Vec2::new(0.0, 141.0)],
        },
        Facing(-Vec2::Y),
        AnimationState::new(
            "idle_stir",
            FrameRange {
                start: ll_idle,
                end: atlas_index(0, 1, 6),
                fps: 2.0,
                looping: true,
            },
        ),
        Gameplay,
    ));
}
