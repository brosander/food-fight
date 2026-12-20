use bevy::prelude::*;

use super::components::{Caught, Facing, NpcState};
use crate::audio::SoundEvent;
use crate::map::Wall;
use crate::player::components::{Eliminated, Health, Player, ROUND_HEALTH};
use crate::states::Gameplay;

const WARNING_SECS: f32 = 0.85;
const CHASE_SECS: f32 = 2.6;
const COOLDOWN_SECS: f32 = 5.0;
const CHASE_SPEED: f32 = 235.0;
const TAG_RADIUS: f32 = 26.0;
const NPC_CLEARANCE: f32 = 16.0;

#[derive(Component)]
pub(super) struct TeacherChase(Phase);

enum Phase {
    Scanning(Timer),
    Warning { target: Entity, timer: Timer },
    Pursuing { target: Entity, timer: Timer },
}

fn timer(seconds: f32) -> Timer {
    Timer::from_seconds(seconds, TimerMode::Once)
}

impl Default for TeacherChase {
    fn default() -> Self {
        Self(Phase::Scanning(timer(1.5)))
    }
}

#[derive(Component)]
pub(super) struct ChaseNotice;

pub(super) fn spawn_notice(commands: &mut Commands) {
    commands.spawn((
        ChaseNotice,
        Gameplay,
        Text::default(),
        TextFont::from_font_size(23.0),
        TextLayout::new_with_justify(JustifyText::Center),
        TextColor(Color::srgb(1.0, 0.89, 0.53)),
        BackgroundColor(Color::srgba(0.13, 0.08, 0.08, 0.9)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(48.0),
            left: Val::Percent(25.0),
            right: Val::Percent(25.0),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
            ..default()
        },
        GlobalZIndex(2),
    ));
}

pub(super) fn clear_notice(mut notices: Query<&mut Visibility, With<ChaseNotice>>) {
    for mut visibility in &mut notices {
        *visibility = Visibility::Hidden;
    }
}

type TargetPlayers<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Player,
        &'static Transform,
        &'static mut Health,
        Option<&'static Caught>,
    ),
    (Without<Eliminated>, Without<TeacherChase>),
>;

pub(super) fn teacher_chase(
    mut commands: Commands,
    time: Res<Time>,
    mut sound: EventWriter<SoundEvent>,
    mut teachers: Query<(
        &mut TeacherChase,
        &mut NpcState,
        &mut Transform,
        &mut Facing,
    )>,
    mut players: TargetPlayers,
    walls: Query<(&Transform, &Wall), (Without<TeacherChase>, Without<Player>)>,
    mut notices: Query<(&mut Text, &mut Visibility), With<ChaseNotice>>,
) {
    let Ok((mut chase, mut state, mut transform, mut facing)) = teachers.get_single_mut() else {
        return;
    };
    let origin = transform.translation.truncate();
    let blocked = |from, to, clearance| {
        walls.iter().any(|(wall_transform, wall)| {
            intersects(
                from,
                to,
                wall_transform.translation.truncate(),
                wall.half_size + Vec2::splat(clearance),
            )
        })
    };

    let (target, warn) = match &mut chase.0 {
        Phase::Scanning(delay) => {
            if !delay.tick(time.delta()).finished() {
                return;
            }
            let Some(target) = most_damaged(
                players
                    .iter()
                    .map(|(entity, player, _, health, _)| (entity, player.id, health.0)),
            ) else {
                return;
            };
            let Ok((_, player, player_transform, _, _)) = players.get(target) else {
                return;
            };
            let position = player_transform.translation.truncate();
            if blocked(origin, position, 0.0) {
                return;
            }

            facing.0 = (position - origin).normalize_or_zero();
            chase.0 = Phase::Warning {
                target,
                timer: timer(WARNING_SECS),
            };
            *state = NpcState::Suspicious {
                timer: timer(WARNING_SECS),
            };
            for (mut text, mut visibility) in &mut notices {
                text.0 = format!("WHISTLE! · PLAYER {}: GET TO COVER!", player.id);
                *visibility = Visibility::Visible;
            }
            sound.send(SoundEvent::TeacherWhistle);
            return;
        }
        Phase::Warning { target, timer } => (*target, !timer.tick(time.delta()).finished()),
        Phase::Pursuing { target, timer } => {
            if timer.tick(time.delta()).finished() {
                stop(&mut chase, &mut state, &mut notices);
                return;
            }
            (*target, false)
        }
    };
    let Ok((_, player, player_transform, mut health, caught)) = players.get_mut(target) else {
        stop(&mut chase, &mut state, &mut notices);
        return;
    };
    let destination = player_transform.translation.truncate();
    if health.0 <= 0.0 || blocked(origin, destination, 0.0) {
        stop(&mut chase, &mut state, &mut notices);
        return;
    }
    if warn {
        return;
    }
    if matches!(&chase.0, Phase::Warning { .. }) {
        chase.0 = Phase::Pursuing {
            target,
            timer: timer(CHASE_SECS),
        };
        *state = NpcState::Chasing { target };
        for (mut text, _) in &mut notices {
            text.0 = format!("TEACHER CHASING PLAYER {}", player.id);
        }
    }

    let offset = destination - origin;
    let distance = offset.length();
    if distance <= TAG_RADIUS {
        health.0 = 0.0;
        if let Some(caught) = caught {
            commands.entity(caught.notice).despawn();
            commands.entity(target).remove::<Caught>();
        }
        crate::combat::send_to_detention(&mut commands, target);
        sound.send(SoundEvent::PlayerCaught);
        stop(&mut chase, &mut state, &mut notices);
        return;
    }
    facing.0 = offset / distance;
    let next = origin + facing.0 * (CHASE_SPEED * time.delta_secs()).min(distance);
    if !blocked(origin, next, NPC_CLEARANCE) {
        transform.translation = next.extend(transform.translation.z);
    }
}

fn stop(
    chase: &mut TeacherChase,
    state: &mut NpcState,
    notices: &mut Query<(&mut Text, &mut Visibility), With<ChaseNotice>>,
) {
    chase.0 = Phase::Scanning(timer(COOLDOWN_SECS));
    *state = NpcState::Returning { waypoint_index: 0 };
    for (_, mut visibility) in notices {
        *visibility = Visibility::Hidden;
    }
}

fn most_damaged(players: impl Iterator<Item = (Entity, u8, f32)>) -> Option<Entity> {
    players
        .filter(|(_, _, health)| *health > 0.0 && *health < ROUND_HEALTH)
        .min_by(|(_, id_a, hp_a), (_, id_b, hp_b)| hp_a.total_cmp(hp_b).then(id_a.cmp(id_b)))
        .map(|(entity, _, _)| entity)
}

fn intersects(from: Vec2, to: Vec2, center: Vec2, half: Vec2) -> bool {
    let low = center - half;
    let high = center + half;
    let delta = to - from;
    let (mut enter, mut exit) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        if delta[axis] == 0.0 {
            if from[axis] < low[axis] || from[axis] > high[axis] {
                return false;
            }
            continue;
        }
        let a = (low[axis] - from[axis]) / delta[axis];
        let b = (high[axis] - from[axis]) / delta[axis];
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
        if enter > exit {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::food::components::{FoodType, Inventory};
    use std::time::Duration;

    fn step(app: &mut App, millis: u64) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(millis));
        app.update();
    }

    fn scene() -> (App, Entity, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_event::<SoundEvent>()
            .add_systems(Update, teacher_chase);
        app.world_mut()
            .spawn((ChaseNotice, Text::default(), Visibility::Hidden));
        let teacher = app
            .world_mut()
            .spawn((
                TeacherChase::default(),
                NpcState::Patrolling { waypoint_index: 0 },
                Transform::default(),
                Facing(Vec2::X),
            ))
            .id();
        let player = |app: &mut App, id: u8, health, position: Vec2| {
            app.world_mut()
                .spawn((
                    Player { id, speed: 200.0 },
                    Health(health),
                    Transform::from_translation(position.extend(0.0)),
                    Inventory {
                        held_food: Some(FoodType::Pizza),
                    },
                ))
                .id()
        };
        let other = player(&mut app, 2, 60.0, Vec2::new(0.0, 20.0));
        let targeted = player(&mut app, 1, 30.0, Vec2::new(20.0, 0.0));
        (app, teacher, targeted, other)
    }

    #[test]
    fn selection_ignores_unhurt_and_ties_break_by_player_id() {
        let (_app, _, a, b) = scene();
        assert_eq!(
            most_damaged([(b, 2, 12.0), (a, 1, 12.0)].into_iter()),
            Some(a)
        );
        assert_eq!(most_damaged([(b, 2, 80.0), (a, 1, 0.0)].into_iter()), None);
    }

    #[test]
    fn whistle_locks_target_and_only_a_post_warning_tag_eliminates() {
        let (mut app, teacher, a, b) = scene();
        step(&mut app, 1_500);
        assert!(matches!(
            &app.world().get::<TeacherChase>(teacher).unwrap().0,
            Phase::Warning { target, .. } if *target == a
        ));
        assert!(app.world().get::<Eliminated>(a).is_none());
        let mut notice = app
            .world_mut()
            .query_filtered::<(&Text, &Visibility), With<ChaseNotice>>();
        let (label, visible) = notice.single(app.world());
        assert!(label.0.contains("PLAYER 1"));
        assert_eq!(*visible, Visibility::Visible);
        app.world_mut().get_mut::<Health>(b).unwrap().0 = 5.0;
        step(&mut app, 500);
        assert!(app.world().get::<Eliminated>(a).is_none());
        step(&mut app, 351);
        assert!(app.world().get::<Eliminated>(a).is_some());
        assert!(app.world().get::<Inventory>(a).unwrap().held_food.is_none());
        assert!(app.world().get::<Eliminated>(b).is_none());
        assert_eq!(*notice.single(app.world()).1, Visibility::Hidden);
        step(&mut app, 1_000);
        assert!(matches!(
            &app.world().get::<TeacherChase>(teacher).unwrap().0,
            Phase::Scanning(_)
        ));
    }

    #[test]
    fn cover_and_timeout_end_a_chase_without_a_tag() {
        for use_cover in [false, true] {
            let (mut app, teacher, a, _) = scene();
            app.world_mut()
                .get_mut::<Transform>(a)
                .unwrap()
                .translation
                .x = 240.0;
            step(&mut app, 1_500);
            step(&mut app, 851);
            assert!(matches!(
                &app.world().get::<TeacherChase>(teacher).unwrap().0,
                Phase::Pursuing { target, .. } if *target == a
            ));
            let origin = app.world().get::<Transform>(teacher).unwrap().translation.x;
            assert!(origin > 0.0 && origin < 240.0);
            if use_cover {
                app.world_mut().spawn((
                    Transform::from_xyz(220.0, 0.0, 0.0),
                    Wall {
                        half_size: Vec2::splat(8.0),
                    },
                ));
            }
            step(&mut app, if use_cover { 16 } else { 2_601 });
            assert!(app.world().get::<Eliminated>(a).is_none());
            assert!(matches!(
                app.world().get::<NpcState>(teacher).unwrap(),
                NpcState::Returning { .. }
            ));
        }
    }

    #[test]
    fn table_intersection_is_segment_bounded() {
        let half = Vec2::new(1.0, 2.0);
        assert!(intersects(
            Vec2::NEG_X * 5.0,
            Vec2::X * 5.0,
            Vec2::ZERO,
            half
        ));
        assert!(!intersects(
            Vec2::NEG_X * 5.0,
            Vec2::NEG_X * 2.0,
            Vec2::ZERO,
            half
        ));
        assert!(!intersects(
            Vec2::new(-5.0, 3.0),
            Vec2::new(5.0, 3.0),
            Vec2::ZERO,
            half
        ));
    }
}
