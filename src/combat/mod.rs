pub mod collision;

use bevy::prelude::*;

use crate::states::GameState;

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            (
                collision::food_player_collision_system,
                collision::food_npc_collision_system,
            )
                .run_if(in_state(GameState::Playing)),
        );
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct HitFeedback<'w> {
    pub(crate) sound: EventWriter<'w, crate::audio::SoundEvent>,
    pub(crate) round: ResMut<'w, crate::score::RoundScores>,
    pub(crate) scores: ResMut<'w, crate::score::CumulativeScores>,
    pub(crate) sprite_assets: Res<'w, crate::sprites::SpriteAssets>,
}

pub fn send_to_detention(commands: &mut Commands, player: Entity) {
    use crate::food::components::{Blocking, EquippedMeleeWeapon, Inventory, ParryWindow};
    use crate::food::launcher::{ChargingShot, EquippedLauncher};
    use crate::player::components::Eliminated;

    commands
        .entity(player)
        .insert((Eliminated, Inventory { held_food: None }))
        .remove::<(
            EquippedLauncher,
            ChargingShot,
            EquippedMeleeWeapon,
            ParryWindow,
            Blocking,
        )>();
}
