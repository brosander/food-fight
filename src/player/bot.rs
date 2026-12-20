use bevy::prelude::*;

use crate::food::components::{Inventory, Throwable};
use crate::food::launcher::{EquippedLauncher, LauncherPickup, LauncherType};
use crate::input::{ButtonState, ControllerInput};
use crate::map::Wall;
use crate::npc::components::Caught;

use super::components::{Eliminated, Player};

const WALK_CLEARANCE: f32 = 16.0;
const THROW_CLEARANCE: f32 = 4.0;

#[derive(Component)]
pub struct Bot {
    reaction: f32,
    charge: f32,
    temper: f32,
}

impl Bot {
    pub fn new(slot: u8) -> Self {
        let temper = f32::from(slot) * 0.11;
        Self {
            reaction: temper,
            charge: 0.0,
            temper,
        }
    }
}

type Targets = (With<Player>, Without<Caught>, Without<Eliminated>);
type Pickups = Or<(With<Throwable>, With<LauncherPickup>)>;

pub fn bot_input_system(
    time: Res<Time>,
    mut bots: Query<(
        Entity,
        &Transform,
        &Inventory,
        &mut Bot,
        &mut ControllerInput,
        Option<&Caught>,
        Option<&Eliminated>,
        Option<&EquippedLauncher>,
    )>,
    players: Query<(Entity, &Player, &Transform), Targets>,
    pickups: Query<&Transform, Pickups>,
    walls: Query<(&Transform, &Wall)>,
) {
    if bots.is_empty() {
        return;
    }

    let walls: Vec<_> = walls
        .iter()
        .map(|(tf, wall)| (tf.translation.truncate(), wall.half_size))
        .collect();
    for (entity, tf, inventory, mut bot, mut input, caught, eliminated, launcher) in &mut bots {
        *input = ControllerInput::default();
        if caught.is_some() || eliminated.is_some() {
            bot.charge = 0.0;
            continue;
        }

        let pos = tf.translation.truncate();
        let delta = time.delta_secs();
        bot.reaction = (bot.reaction - delta).max(0.0);
        let target = players
            .iter()
            .filter(|(id, _, _)| *id != entity)
            .map(|(_, player, tf)| (player.id, tf.translation.truncate()))
            .min_by(|(a_id, a), (b_id, b)| {
                pos.distance_squared(*a)
                    .total_cmp(&pos.distance_squared(*b))
                    .then_with(|| a_id.cmp(b_id))
            })
            .map(|(_, target)| target);
        let Some(target) = target else { continue };
        input.aim_stick = (target - pos).normalize_or_zero();

        if bot.charge > 0.0 {
            bot.charge = (bot.charge - delta).max(0.0);
            input.fire.pressed = bot.charge > 0.0;
            input.fire.just_released = !input.fire.pressed;
            continue;
        }

        if inventory.held_food.is_none() && launcher.is_none() {
            if let Some(item) = pickups
                .iter()
                .map(|tf| tf.translation.truncate())
                .min_by(|a, b| {
                    pos.distance_squared(*a)
                        .total_cmp(&pos.distance_squared(*b))
                })
            {
                if pos.distance_squared(item) < 64.0 * 64.0 {
                    if bot.reaction <= 0.0 {
                        input.pickup_food.just_pressed = true;
                        bot.reaction = 0.33 + bot.temper;
                    }
                } else {
                    input.move_stick = steer(pos, item, &walls);
                }
            }
            continue;
        }

        let distance_sq = pos.distance_squared(target);
        if distance_sq > 150.0 * 150.0 || !clear(pos, target, &walls, THROW_CLEARANCE) {
            input.move_stick = steer(pos, target, &walls);
        } else if distance_sq < 95.0 * 95.0 {
            let away = (pos - target).normalize_or_zero();
            let retreat = pos + away * 55.0;
            if retreat
                .abs()
                .cmple(crate::map::ARENA_HALF - Vec2::splat(28.0))
                .all()
                && clear(pos, retreat, &walls, WALK_CLEARANCE)
            {
                input.move_stick = away * 0.68;
            }
        }
        if bot.reaction <= 0.0
            && distance_sq < 285.0 * 285.0
            && input.aim_stick != Vec2::ZERO
            && clear(pos, target, &walls, THROW_CLEARANCE)
        {
            input.fire = ButtonState {
                pressed: true,
                just_pressed: true,
                just_released: false,
            };
            let mut recovery: f32 = 0.44;
            if let Some(launcher) = launcher {
                recovery = recovery.max(launcher.launcher_type.stats().cooldown_secs);
                if launcher.launcher_type == LauncherType::LunchTrayCatapult {
                    bot.charge = 0.7;
                    recovery += bot.charge;
                }
            }
            bot.reaction = recovery + bot.temper;
        }
    }
}

fn steer(pos: Vec2, goal: Vec2, walls: &[(Vec2, Vec2)]) -> Vec2 {
    if clear(pos, goal, walls, WALK_CLEARANCE) {
        return (goal - pos).normalize_or_zero();
    }

    let bounds = crate::map::ARENA_HALF - Vec2::splat(30.0);
    let mut points = vec![pos, goal];
    for &(center, half) in walls {
        let corner = half + Vec2::splat(WALK_CLEARANCE + 3.0);
        for direction in [
            Vec2::ONE,
            Vec2::NEG_ONE,
            Vec2::new(-1.0, 1.0),
            Vec2::new(1.0, -1.0),
        ] {
            let pt = center + direction * corner;
            if pt.abs().cmple(bounds).all() && clear(pt, pt, walls, WALK_CLEARANCE) {
                points.push(pt);
            }
        }
    }
    let mut costs = vec![f32::INFINITY; points.len()];
    let mut visited = vec![false; points.len()];
    let mut first = vec![0; points.len()];
    costs[0] = 0.0;
    while let Some(idx) = (0..points.len())
        .filter(|&idx| !visited[idx] && costs[idx].is_finite())
        .min_by(|&a, &b| costs[a].total_cmp(&costs[b]))
    {
        if idx == 1 {
            return (points[first[1]] - pos).normalize_or_zero();
        }
        visited[idx] = true;
        for other in 1..points.len() {
            if !visited[other] && clear(points[idx], points[other], walls, WALK_CLEARANCE) {
                let cost = costs[idx] + points[idx].distance(points[other]);
                if cost < costs[other] {
                    costs[other] = cost;
                    first[other] = if idx == 0 { other } else { first[idx] };
                }
            }
        }
    }

    Vec2::ZERO
}

fn clear(start: Vec2, end: Vec2, walls: &[(Vec2, Vec2)], clearance: f32) -> bool {
    !walls.iter().any(|&(center, half)| {
        let half = half + Vec2::splat(clearance);
        let origin = start - center;
        let delta = end - start;
        let mut enter: f32 = 0.0;
        let mut exit: f32 = 1.0;
        for axis in 0..2 {
            if delta[axis].abs() <= f32::EPSILON {
                if origin[axis].abs() >= half[axis] {
                    return false;
                }
                continue;
            }
            let near = (-half[axis] - origin[axis]) / delta[axis];
            let far = (half[axis] - origin[axis]) / delta[axis];
            enter = enter.max(near.min(far));
            exit = exit.min(near.max(far));
        }
        exit > enter
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::components::FoodType;

    #[test]
    fn table_blocks_shots_but_bot_can_walk_around_it() {
        let walls = [(Vec2::ZERO, Vec2::new(40.0, 15.0))];
        let start = Vec2::new(-120.0, 0.0);
        let target = Vec2::new(120.0, 0.0);
        assert!(!clear(start, target, &walls, THROW_CLEARANCE));
        let mut pos = start;
        for _ in 0..120 {
            let direction = steer(pos, target, &walls);
            let next = pos + direction * pos.distance(target).min(3.0);
            assert!(clear(pos, next, &walls, WALK_CLEARANCE));
            pos = next;
        }
        assert!(pos.distance(target) < 1.0);
    }

    #[test]
    fn competing_bots_pick_up_once_and_fire_through_the_production_system() {
        use crate::audio::SoundEvent;
        use crate::food::components::{FoodItem, InFlight};
        use crate::food::throwing::{pickup_system, throw_system};
        use crate::sprites::SpriteAssets;

        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(SpriteAssets::default())
            .add_event::<SoundEvent>()
            .add_systems(
                Update,
                (bot_input_system, pickup_system, throw_system).chain(),
            );
        let mut ids = Vec::new();
        for id in 1..=2 {
            ids.push(
                app.world_mut()
                    .spawn((
                        Bot {
                            reaction: 0.0,
                            charge: 0.0,
                            temper: 0.0,
                        },
                        Player { id, speed: 200.0 },
                        ControllerInput::default(),
                        Transform::from_xyz(f32::from(id) * 25.0, 0.0, 0.0),
                        Inventory { held_food: None },
                    ))
                    .id(),
            );
        }
        app.world_mut().spawn((
            Throwable,
            FoodItem {
                food_type: FoodType::Pizza,
                damage: FoodType::Pizza.stats().damage,
            },
            Transform::from_xyz(35.0, 0.0, 0.0),
        ));

        app.update();
        let picked = ids
            .into_iter()
            .filter(|id| {
                app.world()
                    .get::<Inventory>(*id)
                    .unwrap()
                    .held_food
                    .is_some()
            })
            .collect::<Vec<_>>();
        assert_eq!(picked.len(), 1);
        app.world_mut().get_mut::<Bot>(picked[0]).unwrap().reaction = 0.0;
        app.update();

        let world = app.world_mut();
        let shots = world.query::<&InFlight>().iter(world).collect::<Vec<_>>();
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].thrown_by, picked[0]);
        assert_eq!(
            shots[0].damage.to_bits(),
            FoodType::Pizza.stats().damage.to_bits()
        );
        assert!(world
            .get::<Inventory>(picked[0])
            .unwrap()
            .held_food
            .is_none());
    }

    #[test]
    fn bot_uses_normal_input_and_never_targets_detention() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, bot_input_system);
        let bot = app
            .world_mut()
            .spawn((
                Bot {
                    reaction: 0.0,
                    charge: 0.0,
                    temper: 0.0,
                },
                Player {
                    id: 2,
                    speed: 200.0,
                },
                ControllerInput::default(),
                Transform::default(),
                Inventory { held_food: None },
            ))
            .id();
        app.world_mut()
            .spawn((Throwable, Transform::from_xyz(20.0, 0.0, 0.0)));
        app.world_mut().spawn((
            Player {
                id: 1,
                speed: 200.0,
            },
            Transform::from_xyz(100.0, 0.0, 0.0),
        ));
        app.world_mut().spawn((
            Player {
                id: 3,
                speed: 200.0,
            },
            Transform::from_xyz(0.0, 20.0, 0.0),
            Eliminated,
        ));
        app.update();
        assert!(
            app.world()
                .get::<ControllerInput>(bot)
                .unwrap()
                .pickup_food
                .just_pressed
        );
        app.world_mut().get_mut::<Bot>(bot).unwrap().reaction = 0.0;
        app.world_mut().get_mut::<Inventory>(bot).unwrap().held_food = Some(FoodType::Pizza);
        app.update();
        let input = app.world().get::<ControllerInput>(bot).unwrap();
        assert!(input.fire.just_pressed);
        assert_eq!(input.aim_stick, Vec2::X);
        app.world_mut().entity_mut(bot).insert(Eliminated);
        app.update();
        let input = app.world().get::<ControllerInput>(bot).unwrap();
        assert!(!input.fire.just_pressed);
        assert_eq!(input.move_stick, Vec2::ZERO);
    }
}
