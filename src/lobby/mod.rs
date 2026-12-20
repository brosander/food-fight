//! Lobby system: join/leave/ready flow and player entity spawning.
//!
//! Owns the [`Lobby`] resource (`Vec<PlayerSlot>`), which tracks which controllers
//! have joined and their ready state. On `OnEnter(Playing)` (first time only, guarded
//! by `GameSessionActive`), `spawn_players_from_lobby` creates player entities with
//! `ControllerLink`, `ControllerInput`, `Health`, `Inventory`, and sprite components.

pub mod ui;

use bevy::prelude::*;

use crate::food::components::Inventory;
use crate::input::{ControllerId, ControllerInput, ControllerRegistry};
use crate::player::{bot::Bot, components::*};
use crate::sprites::{
    player_atlas_index, AnimationState, FrameRange, PlayerSpriteId, SpriteAssets,
};
use crate::states::{GameSessionActive, GameState, Gameplay};

pub struct LobbyPlugin;

impl Plugin for LobbyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lobby>()
            .add_systems(OnEnter(GameState::Lobby), ui::setup_lobby_ui)
            .add_systems(OnExit(GameState::Lobby), ui::cleanup_lobby_ui)
            .add_systems(
                Update,
                (
                    solo_start_system,
                    lobby_join_system,
                    lobby_leave_system,
                    lobby_ready_system,
                    keyboard_quick_start_system,
                    ui::update_lobby_ui,
                )
                    .chain()
                    .run_if(in_state(GameState::Lobby)),
            )
            .add_systems(
                OnEnter(GameState::Playing),
                spawn_players_from_lobby.run_if(not(resource_exists::<GameSessionActive>)),
            );
    }
}

pub const PLAYER_COLORS: [Color; 4] = [
    Color::srgb(0.2, 0.6, 1.0), // Blue
    Color::srgb(1.0, 0.3, 0.3), // Red
    Color::srgb(0.3, 1.0, 0.3), // Green
    Color::srgb(1.0, 0.9, 0.2), // Yellow
];

pub const SPAWN_POSITIONS: [Vec2; 4] = [
    Vec2::new(-76.0, 49.0),
    Vec2::new(76.0, 49.0),
    Vec2::new(-76.0, -49.0),
    Vec2::new(76.0, -49.0),
];

#[derive(Resource, Default)]
pub struct Lobby {
    pub slots: Vec<PlayerSlot>,
}

pub struct PlayerSlot {
    pub player_id: u8,
    pub controller_id: Option<ControllerId>,
    pub ready: bool,
    pub color: Color,
    pub display_name: String,
}

fn solo_start_system(
    mut lobby: ResMut<Lobby>,
    registry: Res<ControllerRegistry>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(controller) = registry.controllers.iter().find(|controller| {
        controller.input.pickup_launcher.just_pressed
            && (lobby.slots.is_empty()
                || (lobby.slots.len() == 1 && lobby.slots[0].controller_id == Some(controller.id)))
    }) else {
        return;
    };

    lobby.slots = PLAYER_COLORS
        .into_iter()
        .enumerate()
        .map(|(idx, color)| PlayerSlot {
            player_id: idx as u8,
            controller_id: (idx == 0).then_some(controller.id),
            ready: true,
            color,
            display_name: if idx == 0 {
                "You".to_string()
            } else {
                format!("Bot {idx}")
            },
        })
        .collect();
    next_state.set(GameState::Playing);
}

fn lobby_join_system(mut lobby: ResMut<Lobby>, registry: Res<ControllerRegistry>) {
    if lobby.slots.iter().any(|slot| slot.controller_id.is_none()) {
        return;
    }
    for controller in &registry.controllers {
        if !controller.input.join.just_pressed {
            continue;
        }

        let already_joined = lobby
            .slots
            .iter()
            .any(|slot| slot.controller_id == Some(controller.id));
        if already_joined {
            continue;
        }

        if lobby.slots.len() >= 4 {
            continue;
        }

        let player_id = lobby.slots.len() as u8;
        let color = PLAYER_COLORS[player_id as usize];

        lobby.slots.push(PlayerSlot {
            player_id,
            controller_id: Some(controller.id),
            ready: false,
            color,
            display_name: format!("Player {}", player_id + 1),
        });

        info!(
            "Player {} joined! ({} players in lobby)",
            player_id + 1,
            lobby.slots.len()
        );
    }
}

fn lobby_leave_system(mut lobby: ResMut<Lobby>, registry: Res<ControllerRegistry>) {
    if lobby.slots.iter().any(|slot| slot.controller_id.is_none()) {
        return;
    }
    let mut to_remove = Vec::new();

    for controller in &registry.controllers {
        if controller.input.leave.just_pressed {
            to_remove.push(controller.id);
        }
    }

    for id in to_remove {
        if let Some(pos) = lobby.slots.iter().position(|s| s.controller_id == Some(id)) {
            let removed = lobby.slots.remove(pos);
            info!("Player {} left the lobby", removed.display_name);

            // Re-assign IDs and colors
            for (i, slot) in lobby.slots.iter_mut().enumerate() {
                slot.player_id = i as u8;
                slot.color = PLAYER_COLORS[i];
                slot.display_name = format!("Player {}", i + 1);
            }
        }
    }
}

fn lobby_ready_system(
    mut lobby: ResMut<Lobby>,
    registry: Res<ControllerRegistry>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    for controller in &registry.controllers {
        if controller.input.pause.just_pressed {
            if let Some(slot) = lobby
                .slots
                .iter_mut()
                .find(|s| s.controller_id == Some(controller.id))
            {
                slot.ready = !slot.ready;
                info!("{} ready: {}", slot.display_name, slot.ready);
            }
        }
    }

    // Check if all players are ready (minimum 1 for testing)
    let all_ready = !lobby.slots.is_empty() && lobby.slots.iter().all(|s| s.ready);

    if all_ready {
        info!("All players ready! Starting game...");
        next_state.set(GameState::Playing);
    }
}

/// Keyboard shortcut: press Space to auto-join all connected controllers and start immediately.
fn keyboard_quick_start_system(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut lobby: ResMut<Lobby>,
    registry: Res<ControllerRegistry>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if lobby.slots.iter().any(|slot| slot.controller_id.is_none())
        || !keyboard.just_pressed(KeyCode::Space)
    {
        return;
    }

    // Auto-join all connected controllers that aren't already in the lobby
    for controller in &registry.controllers {
        let already_joined = lobby
            .slots
            .iter()
            .any(|slot| slot.controller_id == Some(controller.id));
        if already_joined || lobby.slots.len() >= 4 {
            continue;
        }

        let player_id = lobby.slots.len() as u8;
        let color = PLAYER_COLORS[player_id as usize];

        lobby.slots.push(PlayerSlot {
            player_id,
            controller_id: Some(controller.id),
            ready: true,
            color,
            display_name: format!("Player {}", player_id + 1),
        });

        info!(
            "Quick start: Player {} joined with controller {:?}",
            player_id + 1,
            controller.id
        );
    }

    if !lobby.slots.is_empty() {
        info!(
            "Quick start: {} players, launching game!",
            lobby.slots.len()
        );
        next_state.set(GameState::Playing);
    } else {
        info!("Quick start: no controllers connected — cannot start");
    }
}

fn spawn_players_from_lobby(
    mut commands: Commands,
    lobby: Res<Lobby>,
    sprite_assets: Res<SpriteAssets>,
) {
    for slot in &lobby.slots {
        let player_id = slot.player_id as usize;
        let idle_start = player_atlas_index(0, 4);
        let idle_end = player_atlas_index(0, 5);

        let mut entity = commands.spawn((
            Sprite {
                image: sprite_assets.player_images[player_id].clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprite_assets.player_layout.clone(),
                    index: idle_start,
                }),
                custom_size: Some(Vec2::splat(48.0)),
                anchor: bevy::sprite::Anchor::Custom(Vec2::new(0.0, 16.0 / 48.0 - 0.5)),
                ..default()
            },
            Transform::from_translation(SPAWN_POSITIONS[slot.player_id as usize].extend(1.0)),
            Player {
                id: slot.player_id + 1,
                speed: 200.0,
            },
            Health(ROUND_HEALTH),
            Velocity(Vec2::ZERO),
            ControllerInput::default(),
            Inventory { held_food: None },
            PlayerSpriteId(slot.player_id),
            AnimationState::new(
                "idle",
                FrameRange {
                    start: idle_start,
                    end: idle_end,
                    fps: 3.0,
                    looping: true,
                },
            ),
            Gameplay,
        ));
        if let Some(controller) = slot.controller_id {
            entity.insert(ControllerLink(controller));
        } else {
            entity.insert(Bot::new(slot.player_id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{ButtonState, RegisteredController};

    #[test]
    fn match_spawns_each_controller_with_round_health_and_centered_feet() {
        let mut app = App::new();
        let controller_a = app.world_mut().spawn_empty().id();
        let controller_b = app.world_mut().spawn_empty().id();
        let controllers = [controller_a, controller_b];
        app.insert_resource(Lobby {
            slots: controllers
                .into_iter()
                .enumerate()
                .map(|(slot, id)| PlayerSlot {
                    player_id: slot as u8,
                    controller_id: Some(ControllerId::Bevy(id)),
                    color: PLAYER_COLORS[slot],
                    display_name: format!("Player {}", slot + 1),
                    ready: true,
                })
                .collect(),
        })
        .insert_resource(SpriteAssets::default())
        .add_systems(Update, spawn_players_from_lobby);
        app.update();

        let world = app.world_mut();
        let mut players = world.query::<(&Player, &Health, &Sprite, &Transform, &ControllerLink)>();
        assert_eq!(players.iter(world).count(), controllers.len());
        for (player, health, sprite, transform, controller) in players.iter(world) {
            let slot = usize::from(player.id - 1);
            assert_eq!(controller.0, ControllerId::Bevy(controllers[slot]));
            assert_eq!(transform.translation.truncate(), SPAWN_POSITIONS[slot]);
            assert_eq!(health.0.to_bits(), ROUND_HEALTH.to_bits());
            assert_eq!(sprite.custom_size, Some(Vec2::splat(48.0)));
            assert_eq!(sprite.anchor.as_vec().x.to_bits(), 0.0_f32.to_bits());
            assert_eq!(transform.scale, Vec3::ONE);
            assert!(f32::mul_add(sprite.anchor.as_vec().y + 0.5, 48.0, -16.0).abs() < 0.001);
        }
    }

    #[test]
    fn native_west_button_enters_actual_solo_game_state() {
        let mut app = App::new();
        app.add_plugins((
            bevy::state::app::StatesPlugin,
            crate::input::InputPlugin,
            LobbyPlugin,
        ))
        .insert_state(GameState::Lobby)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(SpriteAssets::default());

        let mut controller = Gamepad::default();
        controller.digital_mut().press(GamepadButton::West);
        let controller = app.world_mut().spawn(controller).id();
        app.update();
        app.update();

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Playing
        );
        let world = app.world_mut();
        assert_eq!(world.query::<&Bot>().iter(world).count(), 3);
        assert_eq!(
            world.query::<&ControllerLink>().single(world).0,
            ControllerId::Bevy(controller)
        );
    }

    #[test]
    fn solo_button_spawns_one_controller_and_three_bots_and_preserves_couch() {
        let mut app = App::new();
        app.init_resource::<Lobby>()
            .init_resource::<ControllerRegistry>()
            .init_resource::<NextState<GameState>>()
            .insert_resource(SpriteAssets::default())
            .add_systems(
                Update,
                (
                    solo_start_system,
                    lobby_join_system,
                    spawn_players_from_lobby,
                )
                    .chain(),
            );
        let human = app.world_mut().spawn_empty().id();
        let other = app.world_mut().spawn_empty().id();
        let player = |entity, solo, join| RegisteredController {
            id: ControllerId::Bevy(entity),
            input: ControllerInput {
                pickup_launcher: ButtonState {
                    just_pressed: solo,
                    ..default()
                },
                join: ButtonState {
                    just_pressed: join,
                    ..default()
                },
                ..default()
            },
        };
        app.world_mut()
            .resource_mut::<ControllerRegistry>()
            .controllers = vec![player(human, true, false), player(other, false, true)];
        app.update();

        let world = app.world_mut();
        assert_eq!(world.query::<&Player>().iter(world).count(), 4);
        assert_eq!(world.query::<&Bot>().iter(world).count(), 3);
        assert_eq!(
            world.query::<&ControllerLink>().single(world).0,
            ControllerId::Bevy(human),
        );

        world.resource_mut::<Lobby>().slots.clear();
        world.resource_mut::<ControllerRegistry>().controllers =
            vec![player(human, false, true), player(other, false, true)];
        app.update();
        app.world_mut()
            .resource_mut::<ControllerRegistry>()
            .controllers = vec![player(human, true, false), player(other, false, false)];
        app.update();
        let lobby = app.world().resource::<Lobby>();
        assert_eq!(lobby.slots.len(), 2);
        assert!(lobby.slots.iter().all(|slot| slot.controller_id.is_some()));
    }

    #[test]
    fn five_controllers_are_capped_at_four_and_cannot_join_twice() {
        let mut app = App::new();
        app.init_resource::<Lobby>()
            .init_resource::<ControllerRegistry>()
            .add_systems(Update, lobby_join_system);
        for _ in 0..5 {
            let entity = app.world_mut().spawn_empty().id();
            app.world_mut()
                .resource_mut::<ControllerRegistry>()
                .controllers
                .push(RegisteredController {
                    id: ControllerId::Bevy(entity),
                    input: ControllerInput {
                        join: ButtonState {
                            just_pressed: true,
                            ..default()
                        },
                        ..default()
                    },
                });
        }
        app.update();
        app.update();
        let lobby = app.world().resource::<Lobby>();
        assert_eq!(lobby.slots.len(), 4);
        for (i, slot) in lobby.slots.iter().enumerate() {
            assert_eq!(usize::from(slot.player_id), i);
            assert!(!slot.ready);
        }
    }
}
