//! In-game HUD: health bars and player status text.
//!
//! `setup_hud` spawns one health-bar group per lobby slot. `update_hud` runs each
//! frame, matching `HealthBarFill::player_id` to `Player::id` to set bar width.

use bevy::prelude::*;

use crate::food::components::Inventory;
use crate::food::launcher::EquippedLauncher;
use crate::lobby::Lobby;
use crate::npc::components::Caught;
use crate::player::components::{Health, Player};
use crate::score::RoundScores;

#[derive(Component)]
pub struct HudRoot;

#[derive(Component)]
pub struct HealthBar {
    #[allow(dead_code)]
    pub player_id: u8, // stored for future direct HealthBar queries; update_hud uses HealthBarFill
}

#[derive(Component)]
pub struct HealthBarFill {
    pub player_id: u8,
}

#[derive(Component)]
pub struct PlayerStatusText {
    pub player_id: u8,
}

#[derive(Component)]
pub struct PlayerScoreText {
    pub player_id: u8,
}

pub fn setup_hud(mut commands: Commands, lobby: Res<Lobby>) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            HudRoot,
        ))
        .with_children(|parent| {
            // Top bar: all players' health
            parent
                .spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|top| {
                    for slot in &lobby.slots {
                        spawn_player_hud(top, slot.player_id + 1, slot.color);
                    }
                });
        });
}

fn spawn_player_hud(parent: &mut ChildBuilder, player_id: u8, color: Color) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                Text::new(format!("Player {}", player_id)),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(color),
            ));

            col.spawn((
                Node {
                    width: Val::Px(150.0),
                    height: Val::Px(16.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.2, 0.2)),
                HealthBar { player_id },
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.8, 0.2)),
                    HealthBarFill { player_id },
                ));
            });

            col.spawn((
                Text::new(""),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.7, 0.7, 0.7)),
                PlayerStatusText { player_id },
            ));

            col.spawn((
                Text::new("0 pts | 0 slips"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.7, 0.3)),
                PlayerScoreText { player_id },
            ));
        });
}

pub fn update_hud(
    players: Query<(
        &Player,
        &Health,
        &Inventory,
        Option<&EquippedLauncher>,
        Option<&Caught>,
    )>,
    mut health_fills: Query<(&HealthBarFill, &mut Node)>,
    mut status_texts: Query<(&PlayerStatusText, &mut Text), Without<PlayerScoreText>>,
    mut score_texts: Query<(&PlayerScoreText, &mut Text), Without<PlayerStatusText>>,
    scores: Res<RoundScores>,
) {
    for (player, health, inventory, launcher, caught) in &players {
        let health_pct = (health.0 / 100.0 * 100.0).clamp(0.0, 100.0);
        for (fill, mut node) in &mut health_fills {
            if fill.player_id == player.id {
                node.width = Val::Percent(health_pct);
            }
        }

        let mut status = String::new();
        if caught.is_some() {
            status.push_str("STUNNED! ");
        }
        if let Some(food) = &inventory.held_food {
            status.push_str(&format!("Holding: {:?} ", food));
        }
        if let Some(l) = launcher {
            status.push_str(&format!("[{:?} x{}]", l.launcher_type, l.uses_remaining));
        }
        if status.is_empty() {
            status.push_str("Empty handed");
        }

        for (text_marker, mut text) in &mut status_texts {
            if text_marker.player_id == player.id {
                **text = status.clone();
            }
        }

        let idx = (player.id - 1) as usize;
        let entry = &scores.entries[idx];
        let score_str = format!(
            "{} pts | {} slips",
            entry.damage_dealt as u32, entry.detention_slips
        );
        for (text_marker, mut text) in &mut score_texts {
            if text_marker.player_id == player.id {
                **text = score_str.clone();
            }
        }
    }
}
