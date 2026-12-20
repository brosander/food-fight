use std::time::Duration;

use bevy::prelude::*;

use super::components::{Caught, Enraged, Facing, NpcAuthority, NpcRole, NpcState};
use crate::audio::SoundEvent;
use crate::food::components::Inventory;
use crate::food::launcher::{ChargingShot, EquippedLauncher};
use crate::input::ControllerInput;
use crate::player::components::{Eliminated, Player};
use crate::states::Gameplay;

const PLAYER_SPEED: f32 = 200.0;
const RECOVERY_GRACE: f32 = 1.0;

#[derive(Component)]
pub struct Recovering(Timer);

/// Chasing NPC moves toward target player.
pub fn chase_system(
    time: Res<Time>,
    mut npcs: Query<(
        &NpcAuthority,
        &NpcState,
        &mut Transform,
        &mut Facing,
        Option<&Enraged>,
    )>,
    players: Query<&Transform, (With<Player>, Without<NpcAuthority>, Without<Eliminated>)>,
) {
    for (npc, state, mut npc_tf, mut facing, enraged) in &mut npcs {
        if npc.role == NpcRole::Teacher {
            continue;
        }
        let NpcState::Chasing { target } = state else {
            continue;
        };

        let Ok(player_tf) = players.get(*target) else {
            continue;
        };

        let to_player = player_tf.translation.truncate() - npc_tf.translation.truncate();
        let dist = to_player.length();

        if dist > 1.0 {
            let direction = to_player.normalize();
            facing.0 = direction;
            let speed = if enraged.is_some() {
                PLAYER_SPEED * 1.2 // 240 px/s — 20% faster than a student
            } else {
                npc.move_speed * 1.3
            };
            let movement = direction * speed * time.delta_secs();
            npc_tf.translation.x += movement.x;
            npc_tf.translation.y += movement.y;
        }
    }
}

/// When chasing NPC gets close enough, catch the player.
pub fn catch_system(
    mut commands: Commands,
    mut sound: EventWriter<SoundEvent>,
    npcs: Query<(Entity, &NpcAuthority, &NpcState, &Transform)>,
    players: Query<
        (Entity, &Transform),
        (
            With<Player>,
            Without<Eliminated>,
            Without<Caught>,
            Without<Recovering>,
        ),
    >,
) {
    let mut caught_this_step = Vec::new();
    for (npc_entity, npc, state, npc_tf) in &npcs {
        if npc.role == NpcRole::Teacher {
            continue;
        }
        let NpcState::Chasing { target } = state else {
            continue;
        };

        let Ok((player_entity, player_tf)) = players.get(*target) else {
            continue;
        };

        if caught_this_step.contains(&player_entity) {
            continue;
        }

        let dist = npc_tf
            .translation
            .truncate()
            .distance(player_tf.translation.truncate());

        if dist < npc.catch_radius {
            let stun_duration = match npc.role {
                NpcRole::Teacher | NpcRole::Janitor => 0.0,
                NpcRole::Principal => 5.0,
                NpcRole::LunchLady => 2.0,
            };

            if stun_duration > 0.0 {
                caught_this_step.push(player_entity);
                let notice = commands
                    .spawn((
                        Text2d::new("HOLD A · SHAKE IT OFF"),
                        TextFont::from_font_size(14.0),
                        TextColor(Color::srgb(1.0, 0.91, 0.47)),
                        Transform::from_translation(
                            notice_offset(player_tf.translation.truncate()).extend(20.0),
                        ),
                        Gameplay,
                    ))
                    .id();
                commands
                    .entity(player_entity)
                    .add_child(notice)
                    .insert(Caught {
                        stun_timer: Timer::from_seconds(stun_duration, TimerMode::Once),
                        notice,
                    });
                sound.send(SoundEvent::PlayerCaught);
                // Cool down: enrage ends once the NPC catches their target
                commands.entity(npc_entity).remove::<Enraged>();
            }
        }
    }
}

/// Caught penalty: stuns player, drops items. Removes Caught when timer expires.
pub fn caught_penalty_system(
    mut commands: Commands,
    time: Res<Time>,
    mut caught_players: Query<
        (Entity, &mut Caught, &mut Inventory, &ControllerInput),
        With<Player>,
    >,
) {
    for (entity, mut caught, mut inventory, input) in &mut caught_players {
        let first_frame = caught.stun_timer.elapsed().is_zero();
        advance_stun(
            &mut caught.stun_timer,
            time.delta(),
            input.pickup_food.pressed,
        );

        // Drop held food on first frame of being caught
        if first_frame {
            inventory.held_food = None;
            commands
                .entity(entity)
                .remove::<(EquippedLauncher, ChargingShot)>();
        }

        if caught.stun_timer.finished() {
            commands.entity(caught.notice).despawn();
            commands
                .entity(entity)
                .remove::<Caught>()
                .insert(Recovering(Timer::from_seconds(
                    RECOVERY_GRACE,
                    TimerMode::Once,
                )));
        }
    }
}

pub fn expire_recovery(
    mut commands: Commands,
    time: Res<Time>,
    mut recovering: Query<(Entity, &mut Recovering)>,
) {
    for (entity, mut grace) in &mut recovering {
        if grace.0.tick(time.delta()).finished() {
            commands.entity(entity).remove::<Recovering>();
        }
    }
}

fn notice_offset(player: Vec2) -> Vec2 {
    let x = player.x.clamp(-290.0, 290.0) - player.x;
    let y = if player.y > 160.0 { -40.0 } else { 40.0 };
    Vec2::new(x, y)
}

fn advance_stun(timer: &mut Timer, delta: Duration, holding_south: bool) {
    if holding_south && timer.elapsed() >= Duration::from_millis(400) {
        timer.tick(delta.saturating_mul(3));
    } else {
        timer.tick(delta);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_notice_stays_clear_of_arena_edges() {
        let corner = Vec2::new(350.0, 195.0);
        assert_eq!(corner + notice_offset(corner), Vec2::new(290.0, 155.0));
        assert_eq!(notice_offset(Vec2::ZERO), Vec2::Y * 40.0);
    }

    #[test]
    fn one_catch_notice_is_removed_and_the_player_gets_time_to_escape() {
        use crate::food::components::FoodType;

        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .add_event::<SoundEvent>()
            .add_systems(
                Update,
                (catch_system, caught_penalty_system, expire_recovery).chain(),
            );
        let world = app.world_mut();
        let player = world
            .spawn((
                Player {
                    id: 1,
                    speed: 200.0,
                },
                ControllerInput::default(),
                Transform::default(),
                Inventory {
                    held_food: Some(FoodType::Pizza),
                },
            ))
            .id();
        for _ in 0..2 {
            world.spawn((
                NpcAuthority {
                    role: NpcRole::Principal,
                    detection_radius: 100.0,
                    detection_angle: 1.0,
                    move_speed: 70.0,
                    catch_radius: 30.0,
                },
                NpcState::Chasing { target: player },
                Transform::default(),
            ));
        }
        world
            .get_mut::<ControllerInput>(player)
            .unwrap()
            .pickup_food
            .pressed = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(100));
        app.update();

        let notice = app.world().get::<Caught>(player).unwrap().notice;
        assert_eq!(app.world().get::<Children>(player).unwrap().len(), 1);
        assert!(app
            .world()
            .get::<Inventory>(player)
            .unwrap()
            .held_food
            .is_none());

        for _ in 0..22 {
            app.update();
            if app.world().get::<Caught>(player).is_none() {
                break;
            }
        }
        assert!(app.world().get::<Caught>(player).is_none());
        assert!(app.world().get_entity(notice).is_err());
        assert!(app.world().get::<Recovering>(player).is_some());

        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().get::<Caught>(player).is_some());
    }

    #[test]
    fn manual_recovery_is_faster_but_still_serves_the_initial_penalty() {
        let mut active = Timer::from_seconds(3.0, TimerMode::Once);
        let mut passive = active.clone();
        let frame = Duration::from_millis(100);
        for _ in 0..4 {
            advance_stun(&mut active, frame, true);
            advance_stun(&mut passive, frame, false);
        }
        assert_eq!(active.elapsed(), passive.elapsed());
        assert!(!active.finished());

        for _ in 0..9 {
            advance_stun(&mut active, frame, true);
            advance_stun(&mut passive, frame, false);
        }
        assert!(active.finished());
        assert!(!passive.finished());

        for _ in 0..17 {
            advance_stun(&mut passive, frame, false);
        }
        assert!(passive.finished());
    }
}
