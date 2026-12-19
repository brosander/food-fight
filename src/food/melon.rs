use bevy::prelude::*;

use super::components::{InFlight, SplatEffect};
use crate::audio::SoundEvent;
use crate::input::ControllerInput;
use crate::map::{Wall, ARENA_HALF};
use crate::npc::components::Caught;
use crate::player::components::{Eliminated, Player, ROUND_HEALTH};
use crate::sprites::{launcher_atlas_index, SpriteAssets};
use crate::states::Gameplay;

const WARNING_SECS: f32 = 0.75;
const SPEED: f32 = 430.0;
const RANGE: f32 = 410.0;
const CART_HALF: Vec2 = Vec2::new(29.0, 17.0);
const FAN: [f32; 5] = [-0.16, -0.08, 0.0, 0.08, 0.16];

#[derive(Component)]
pub struct MelonScenery;

#[derive(Component)]
pub struct Windup {
    owner: Entity,
    origin: Vec2,
    aim: Vec2,
    timer: Timer,
}

#[derive(Component)]
pub struct Seed(Entity);

#[derive(Component, Default)]
pub struct LunchCart {
    velocity: Vec2,
    shielding: Option<Entity>,
}

pub fn setup_cart(mut commands: Commands, art: Res<SpriteAssets>) {
    commands.spawn((
        Sprite {
            image: art.lunch_cart.clone(),
            custom_size: Some(CART_HALF * 2.0),
            ..default()
        },
        Transform::from_xyz(-75.0, 14.0, 1.0),
        LunchCart::default(),
        MelonScenery,
        Gameplay,
    ));
}

pub fn warn(commands: &mut Commands, art: &SpriteAssets, owner: Entity, origin: Vec2, aim: Vec2) {
    let aim = aim.normalize_or_zero();
    commands.spawn((
        Sprite {
            image: art.seed_lane.clone(),
            custom_size: Some(Vec2::new(RANGE, 2.0 * RANGE * FAN[4].tan())),
            color: Color::WHITE.with_alpha(0.65),
            ..default()
        },
        Transform::from_translation((origin + aim * RANGE * 0.5).extend(0.25))
            .with_rotation(Quat::from_rotation_z(aim.to_angle())),
        Windup {
            owner,
            origin,
            aim,
            timer: Timer::from_seconds(WARNING_SECS, TimerMode::Once),
        },
        MelonScenery,
        Gameplay,
    ));
}

pub fn release_bursts(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<SpriteAssets>,
    mut sound: EventWriter<SoundEvent>,
    eligible: Query<(), (With<Player>, Without<Eliminated>, Without<Caught>)>,
    mut warnings: Query<(Entity, &mut Windup, &mut Sprite)>,
) {
    for (id, mut windup, mut stripe) in &mut warnings {
        if eligible.get(windup.owner).is_err() {
            commands.entity(id).despawn();
            continue;
        }
        windup.timer.tick(time.delta());
        if !windup.timer.finished() {
            stripe.color = Color::WHITE.with_alpha(windup.timer.fraction().mul_add(0.35, 0.65));
            continue;
        }
        for angle in FAN {
            let direction = Vec2::from_angle(angle).rotate(windup.aim);
            commands.spawn((
                Sprite {
                    image: art.launcher_image.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: art.launcher_layout.clone(),
                        index: launcher_atlas_index(5, 2),
                    }),
                    custom_size: Some(Vec2::splat(13.0)),
                    ..default()
                },
                Transform::from_translation(windup.origin.extend(2.0)),
                InFlight {
                    thrown_by: windup.owner,
                    direction,
                    speed: SPEED,
                    damage: ROUND_HEALTH,
                    max_range: RANGE,
                    distance_traveled: 0.0,
                },
                Seed(id),
                Gameplay,
            ));
        }
        sound.send(SoundEvent::LauncherFire);
        commands.entity(id).despawn();
    }
}

pub fn roll_cart(
    time: Res<Time>,
    mut carts: Query<(&mut Transform, &mut LunchCart), (Without<Player>, Without<Wall>)>,
    players: Query<
        (&Transform, &ControllerInput),
        (With<Player>, Without<Caught>, Without<Eliminated>),
    >,
    walls: Query<(&Transform, &Wall)>,
) {
    let dt = time.delta_secs();
    for (mut tf, mut cart) in &mut carts {
        if cart.shielding.is_some() {
            continue;
        }
        let center = tf.translation.truncate();
        let mut shove = Vec2::ZERO;
        for (body, input) in &players {
            let towards = center - body.translation.truncate();
            let stick = input.move_stick.clamp_length_max(1.0);
            if towards.abs().cmple(CART_HALF + Vec2::splat(17.0)).all()
                && stick.dot(towards.normalize_or_zero()) > 0.35
            {
                shove += stick;
            }
        }
        cart.velocity = if shove.length_squared() > 0.0 {
            shove.clamp_length_max(1.0) * 165.0
        } else {
            cart.velocity * (-4.0 * dt).exp()
        };
        let next =
            (center + cart.velocity * dt).clamp(-ARENA_HALF + CART_HALF, ARENA_HALF - CART_HALF);
        if walls.iter().any(|(wall, shape)| {
            segment_entry(
                center,
                next,
                wall.translation.truncate(),
                shape.half_size + CART_HALF,
            )
            .is_some()
        }) {
            cart.velocity = Vec2::ZERO;
        } else {
            tf.translation = next.extend(tf.translation.z);
        }
    }
}

// Returns the entry fraction along the segment, including a start inside the box.
fn segment_entry(start: Vec2, end: Vec2, center: Vec2, half: Vec2) -> Option<f32> {
    let mut near = 0.0_f32;
    let mut far = 1.0_f32;
    let start = start - center;
    let delta = end - center - start;
    for (p, d, h) in [(start.x, delta.x, half.x), (start.y, delta.y, half.y)] {
        if d.abs() < f32::EPSILON {
            if p.abs() > h {
                return None;
            }
        } else {
            let a = (-h - p) / d;
            let b = (h - p) / d;
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return None;
            }
        }
    }
    Some(near)
}

pub fn intercept_seeds(
    mut commands: Commands,
    time: Res<Time>,
    mut sound: EventWriter<SoundEvent>,
    seeds: Query<(Entity, &Transform, &InFlight, &Seed)>,
    walls: Query<(&Transform, &Wall)>,
    mut carts: Query<(&Transform, &mut LunchCart)>,
) {
    for (entity, tf, flight, seed) in &seeds {
        let end = tf.translation.truncate();
        let start = end
            - flight.direction * (flight.speed * time.delta_secs()).min(flight.distance_traveled);
        let first_wall = walls
            .iter()
            .filter_map(|(wall, shape)| {
                segment_entry(
                    start,
                    end,
                    wall.translation.truncate(),
                    shape.half_size + Vec2::splat(4.0),
                )
            })
            .min_by(f32::total_cmp);
        let mut blocked = first_wall.is_some();
        for (cart_tf, mut cart) in &mut carts {
            if cart.shielding.is_some_and(|id| id != seed.0) {
                continue;
            }
            let contact = segment_entry(
                start,
                end,
                cart_tf.translation.truncate(),
                CART_HALF + Vec2::splat(4.0),
            );
            if contact.is_some_and(|at| first_wall.is_none_or(|wall| at < wall)) {
                blocked = true;
                if cart.shielding.is_none() {
                    cart.shielding = Some(seed.0);
                    cart.velocity = flight.direction * 10.0;
                    sound.send(SoundEvent::FoodHit);
                }
                break;
            }
        }
        if blocked {
            commands.entity(entity).despawn();
        }
    }
}

pub fn spend_cart(
    mut commands: Commands,
    seeds: Query<&Seed>,
    mut carts: Query<(Entity, &LunchCart, &mut Transform, &mut Sprite)>,
) {
    for (entity, cart, mut tf, mut sprite) in &mut carts {
        if let Some(burst) = cart.shielding {
            sprite.color = Color::srgb(1.0, 0.58, 0.64);
            if !seeds.iter().any(|seed| seed.0 == burst) {
                tf.translation += cart.velocity.extend(0.0);
                tf.rotate_z(-0.32);
                commands
                    .entity(entity)
                    .remove::<LunchCart>()
                    .insert(SplatEffect {
                        lifetime: Timer::from_seconds(0.45, TimerMode::Once),
                    });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::collision::food_player_collision_system;
    use crate::food::launcher::{launcher_fire_system, EquippedLauncher, LauncherType};
    use crate::food::trajectory::straight_trajectory_system;
    use crate::input::ButtonState;
    use crate::player::components::Health;
    use crate::score::{CumulativeScores, RoundScores};
    use std::time::Duration;

    fn game() -> App {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(SpriteAssets::default())
            .init_resource::<RoundScores>()
            .init_resource::<CumulativeScores>()
            .add_event::<SoundEvent>()
            .add_systems(
                Update,
                (
                    launcher_fire_system,
                    release_bursts,
                    roll_cart,
                    straight_trajectory_system,
                    intercept_seeds,
                    food_player_collision_system,
                    spend_cart,
                )
                    .chain(),
            );
        app
    }

    fn student(app: &mut App, id: u8, pos: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Player { id, speed: 200.0 },
                ControllerInput::default(),
                Health(ROUND_HEALTH),
                Transform::from_translation(pos.extend(1.0)),
            ))
            .id()
    }

    fn tick(app: &mut App, count: usize) {
        for _ in 0..count {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(20));
            app.update();
        }
    }

    fn arm(app: &mut App, shooter: Entity) {
        let mut timer = Timer::from_seconds(0.2, TimerMode::Once);
        timer.tick(Duration::from_millis(250));
        app.world_mut().entity_mut(shooter).insert((
            EquippedLauncher {
                launcher_type: LauncherType::SeedStorm,
                cooldown_timer: timer,
                uses_remaining: 1,
            },
            ControllerInput {
                aim_stick: Vec2::X,
                fire: ButtonState {
                    pressed: true,
                    just_pressed: true,
                    ..default()
                },
                ..default()
            },
        ));
    }

    fn cart_at(app: &mut App, center: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                LunchCart::default(),
                Sprite::default(),
                Transform::from_translation(center.extend(1.0)),
            ))
            .id()
    }

    #[test]
    fn one_trigger_warns_then_splats_once_without_hitting_shooter_or_off_lane_player() {
        let mut app = game();
        let shooter = student(&mut app, 1, Vec2::ZERO);
        let target = student(&mut app, 2, Vec2::new(80.0, 0.0));
        let safe = student(&mut app, 3, Vec2::new(80.0, 80.0));
        arm(&mut app, shooter);
        tick(&mut app, 1);
        assert!(app.world().get::<EquippedLauncher>(shooter).is_none());
        assert_eq!(
            app.world_mut().query::<&Windup>().iter(app.world()).count(),
            1
        );
        tick(&mut app, 35);
        assert_eq!(
            app.world_mut().query::<&Seed>().iter(app.world()).count(),
            0
        );
        assert!(app.world().get::<Eliminated>(target).is_none());
        tick(&mut app, 3);
        assert_eq!(
            app.world_mut().query::<&Seed>().iter(app.world()).count(),
            FAN.len()
        );
        tick(&mut app, 70);
        assert!(app.world().get::<Eliminated>(target).is_some());
        assert!(app.world().get::<Eliminated>(shooter).is_none());
        assert!(app.world().get::<Eliminated>(safe).is_none());
        let score = app.world().resource::<RoundScores>().entries[0];
        assert_eq!(score.detention_slips, 1);
        assert_eq!(score.damage_dealt, ROUND_HEALTH);
    }

    #[test]
    fn cart_holds_for_whole_burst_then_next_burst_gets_through() {
        let mut app = game();
        let shooter = student(&mut app, 1, Vec2::ZERO);
        let target = student(&mut app, 2, Vec2::new(110.0, 0.0));
        let cart = cart_at(&mut app, Vec2::new(62.0, 0.0));
        arm(&mut app, shooter);
        tick(&mut app, 105);
        assert!(app.world().get::<Eliminated>(target).is_none());
        assert!(app.world().get::<LunchCart>(cart).is_none());
        assert!(app.world().get::<SplatEffect>(cart).is_some());
        arm(&mut app, shooter);
        tick(&mut app, 105);
        assert!(app.world().get::<Eliminated>(target).is_some());
    }

    #[test]
    fn tables_intercept_before_cart_or_student_and_can_be_flanked() {
        let mut app = game();
        let shooter = student(&mut app, 1, Vec2::ZERO);
        let target = student(&mut app, 2, Vec2::new(110.0, 0.0));
        let cart = cart_at(&mut app, Vec2::new(70.0, 0.0));
        app.world_mut().spawn((
            Transform::from_xyz(30.0, 0.0, 0.0),
            Wall {
                half_size: Vec2::new(10.0, 35.0),
            },
        ));
        arm(&mut app, shooter);
        tick(&mut app, 105);
        assert!(app.world().get::<Eliminated>(target).is_none());
        assert!(app
            .world()
            .get::<LunchCart>(cart)
            .unwrap()
            .shielding
            .is_none());
        app.world_mut()
            .get_mut::<Transform>(shooter)
            .unwrap()
            .translation
            .y = 65.0;
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .y = 65.0;
        arm(&mut app, shooter);
        tick(&mut app, 105);
        assert!(app.world().get::<Eliminated>(target).is_some());
    }

    #[test]
    fn walking_shoves_cart_but_not_through_table_and_eliminated_students_cannot_push() {
        let mut app = game();
        let p = student(&mut app, 1, Vec2::new(-30.0, 0.0));
        let cart = cart_at(&mut app, Vec2::ZERO);
        app.world_mut()
            .get_mut::<ControllerInput>(p)
            .unwrap()
            .move_stick = Vec2::X;
        app.world_mut().spawn((
            Transform::from_xyz(60.0, 0.0, 0.0),
            Wall {
                half_size: Vec2::splat(10.0),
            },
        ));
        tick(&mut app, 1);
        assert!(app.world().get::<Transform>(cart).unwrap().translation.x > 0.0);
        tick(&mut app, 35);
        assert!(app.world().get::<Transform>(cart).unwrap().translation.x < 21.0);
        app.world_mut().entity_mut(p).insert(Eliminated);
        let fresh = cart_at(&mut app, Vec2::ZERO);
        tick(&mut app, 1);
        assert_eq!(
            app.world().get::<Transform>(fresh).unwrap().translation.x,
            0.0
        );
    }

    #[test]
    fn losing_the_shooter_cancels_the_telegraph() {
        let mut app = game();
        let shooter = student(&mut app, 1, Vec2::ZERO);
        let target = student(&mut app, 2, Vec2::new(50.0, 0.0));
        arm(&mut app, shooter);
        tick(&mut app, 2);
        app.world_mut().entity_mut(shooter).insert(Eliminated);
        tick(&mut app, 100);
        assert!(app.world().get::<Eliminated>(target).is_none());
        assert_eq!(
            app.world_mut().query::<&Windup>().iter(app.world()).count(),
            0
        );
    }
}
