use bevy::prelude::*;

use super::{cafeteria_point, Wall, ARENA_HALF};
use crate::sprites::SpriteAssets;
use crate::states::Gameplay;

/// Spawns the cafeteria map: one background sprite for visuals, invisible Wall
/// entities for collision. All decorative elements (tables, doors, markers) are
/// baked into the background image; only elements that need AABB collision are
/// spawned as separate entities.
pub fn spawn_cafeteria(mut commands: Commands, sprite_assets: Res<SpriteAssets>) {
    // Background — full cafeteria art at z=-1.0 (behind all gameplay entities)
    commands.spawn((
        Sprite {
            image: sprite_assets.cafeteria_bg.clone(),
            custom_size: Some(ARENA_HALF * 2.0),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -1.0),
        Gameplay,
    ));

    // Perimeter walls (collision only — visual is in the background image)
    let bounds_x = 480.0;
    let bounds_y = 320.0;
    let thickness = 16.0;

    spawn_wall(
        &mut commands,
        Vec3::new(0.0, bounds_y - thickness / 2.0, 0.0),
        Vec2::new(bounds_x * 2.0, thickness),
    );
    spawn_wall(
        &mut commands,
        Vec3::new(0.0, -bounds_y + thickness / 2.0, 0.0),
        Vec2::new(bounds_x * 2.0, thickness),
    );
    spawn_wall(
        &mut commands,
        Vec3::new(-bounds_x + thickness / 2.0, 0.0, 0.0),
        Vec2::new(thickness, bounds_y * 2.0),
    );
    spawn_wall(
        &mut commands,
        Vec3::new(bounds_x - thickness / 2.0, 0.0, 0.0),
        Vec2::new(thickness, bounds_y * 2.0),
    );

    // Cafeteria tables
    for row in [-120.0_f32, 120.0] {
        for col in [-250.0_f32, 0.0, 250.0] {
            spawn_wall(
                &mut commands,
                Vec3::new(col, row, 0.0),
                Vec2::new(120.0, 24.0),
            );
        }
    }

    // Lunch counter
    spawn_wall(
        &mut commands,
        Vec3::new(0.0, 260.0, 0.0),
        Vec2::new(400.0, 20.0),
    );

    // Pillars
    spawn_wall(
        &mut commands,
        Vec3::new(-380.0, 0.0, 0.0),
        Vec2::new(24.0, 80.0),
    );
    spawn_wall(
        &mut commands,
        Vec3::new(380.0, 0.0, 0.0),
        Vec2::new(24.0, 80.0),
    );
}

/// Spawns a collision-only wall entity (no visual — baked into cafeteria_bg).
fn spawn_wall(commands: &mut Commands, position: Vec3, size: Vec2) {
    commands.spawn((
        Transform::from_translation(cafeteria_point(position.x, position.y).extend(position.z)),
        Wall {
            half_size: cafeteria_point(size.x, size.y) / 2.0,
        },
        Gameplay,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::components::{MeleeWeaponPickup, Throwable};
    use crate::food::launcher::{setup_launcher_spawns, LauncherPickup};
    use crate::food::spawning::{setup_food_spawns, setup_melee_spawns};
    use crate::lobby::SPAWN_POSITIONS;
    use crate::map::{CAMERA_CENTER_Y, CAMERA_SCALE};
    use crate::player::components::DETENTION_CORNERS;
    use std::collections::{HashSet, VecDeque};

    #[test]
    fn compact_cafeteria_has_paths_to_every_spawn_and_pickup() {
        let mut app = App::new();
        app.insert_resource(SpriteAssets::default()).add_systems(
            Startup,
            (
                spawn_cafeteria,
                setup_food_spawns,
                setup_melee_spawns,
                setup_launcher_spawns,
            ),
        );
        app.update();

        let world = app.world_mut();
        let walls: Vec<_> = world
            .query::<(&Transform, &Wall)>()
            .iter(world)
            .map(|(position, wall)| (position.translation.truncate(), wall.half_size))
            .collect();
        assert_eq!(walls.len(), 13);
        let targets: Vec<_> = world
            .query_filtered::<&Transform, Or<(
                With<Throwable>,
                With<MeleeWeaponPickup>,
                With<LauncherPickup>,
            )>>()
            .iter(world)
            .map(|transform| transform.translation.truncate())
            .collect();
        assert_eq!(targets.len(), 11);

        let walkable = |point: Vec2| {
            (point.abs() + Vec2::splat(16.0)).cmple(ARENA_HALF).all()
                && walls.iter().all(|&(center, half)| {
                    !(point - center).abs().cmplt(half + Vec2::splat(16.0)).all()
                })
        };
        let sample = |(x, y): (i16, i16)| Vec2::new(f32::from(x), f32::from(y)) * 8.0;
        let mut seen = HashSet::from([(0, 0)]);
        let mut queue = VecDeque::from([(0, 0)]);
        assert!(walkable(Vec2::ZERO));
        while let Some((x, y)) = queue.pop_front() {
            for next in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if walkable(sample(next)) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        for point in SPAWN_POSITIONS
            .into_iter()
            .chain(DETENTION_CORNERS)
            .chain(targets)
        {
            assert!(walkable(point), "blocked spawn or pickup: {point}");
            assert!(
                seen.iter()
                    .any(|&p| sample(p).distance_squared(point) <= 64.0),
                "spawn or pickup is in a disconnected pocket: {point}"
            );
        }
    }

    #[test]
    fn zoom_fits_the_entire_room_below_the_hud_at_1280_by_800() {
        assert!((1.0 / CAMERA_SCALE - 1.5).abs() < f32::EPSILON);
        let left_margin = 640.0 - ARENA_HALF.x / CAMERA_SCALE;
        let top_margin = 400.0 - (ARENA_HALF.y - CAMERA_CENTER_Y) / CAMERA_SCALE;
        let bottom_margin = 400.0 - (ARENA_HALF.y + CAMERA_CENTER_Y) / CAMERA_SCALE;
        assert!(left_margin >= 60.0 && top_margin >= 110.0 && bottom_margin >= 14.0);
    }
}
