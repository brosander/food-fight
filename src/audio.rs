use bevy::prelude::*;

use crate::states::GameState;

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<SoundEvent>()
            .add_systems(Startup, load_sound_assets)
            .add_systems(Update, play_sounds)
            .add_systems(OnEnter(GameState::RoundOver), play_round_over);
    }
}

/// Game sound effect events. Send one of these to play the corresponding sound.
#[derive(Event, Clone, Copy)]
pub enum SoundEvent {
    FoodPickup,
    LauncherPickup,
    FoodThrow,
    LauncherFire,
    FoodHit,
    PlayerCaught,
    TeacherWhistle,
}

#[derive(Resource)]
pub struct SoundAssets {
    pub food_pickup: Handle<AudioSource>,
    pub launcher_pickup: Handle<AudioSource>,
    pub food_throw: Handle<AudioSource>,
    pub launcher_fire: Handle<AudioSource>,
    pub food_hit: Handle<AudioSource>,
    pub player_caught: Handle<AudioSource>,
    pub teacher_whistle: Handle<AudioSource>,
    pub round_over: Handle<AudioSource>,
}

fn load_sound_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(SoundAssets {
        food_pickup: asset_server.load("sounds/food_pickup.ogg"),
        launcher_pickup: asset_server.load("sounds/launcher_pickup.ogg"),
        food_throw: asset_server.load("sounds/food_throw.ogg"),
        launcher_fire: asset_server.load("sounds/launcher_fire.ogg"),
        food_hit: asset_server.load("sounds/food_hit.ogg"),
        player_caught: asset_server.load("sounds/player_caught.ogg"),
        teacher_whistle: asset_server.load("sounds/teacher_whistle.ogg"),
        round_over: asset_server.load("sounds/round_over.ogg"),
    });
}

fn play_sounds(
    mut commands: Commands,
    mut events: EventReader<SoundEvent>,
    sounds: Res<SoundAssets>,
) {
    for event in events.read() {
        let source = match event {
            SoundEvent::FoodPickup => sounds.food_pickup.clone(),
            SoundEvent::LauncherPickup => sounds.launcher_pickup.clone(),
            SoundEvent::FoodThrow => sounds.food_throw.clone(),
            SoundEvent::LauncherFire => sounds.launcher_fire.clone(),
            SoundEvent::FoodHit => sounds.food_hit.clone(),
            SoundEvent::PlayerCaught => sounds.player_caught.clone(),
            SoundEvent::TeacherWhistle => sounds.teacher_whistle.clone(),
        };
        commands.spawn((AudioPlayer(source), PlaybackSettings::DESPAWN));
    }
}

fn play_round_over(mut commands: Commands, sounds: Res<SoundAssets>) {
    commands.spawn((
        AudioPlayer(sounds.round_over.clone()),
        PlaybackSettings::DESPAWN,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_spawn_the_expected_one_shot_players() {
        let mut app = App::new();
        let sources: [Handle<AudioSource>; 8] =
            std::array::from_fn(|i| Handle::weak_from_u128(i as u128 + 1));
        app.add_event::<SoundEvent>()
            .insert_resource(SoundAssets {
                food_pickup: sources[0].clone(),
                launcher_pickup: sources[1].clone(),
                food_throw: sources[2].clone(),
                launcher_fire: sources[3].clone(),
                food_hit: sources[4].clone(),
                player_caught: sources[5].clone(),
                teacher_whistle: sources[6].clone(),
                round_over: sources[7].clone(),
            })
            .add_systems(Update, play_sounds);
        for (event, expected) in [
            SoundEvent::FoodPickup,
            SoundEvent::LauncherPickup,
            SoundEvent::FoodThrow,
            SoundEvent::LauncherFire,
            SoundEvent::FoodHit,
            SoundEvent::PlayerCaught,
            SoundEvent::TeacherWhistle,
        ]
        .into_iter()
        .zip(&sources)
        {
            app.world_mut().send_event(event);
            app.update();
            assert_one_shot(&mut app, expected);
        }
        app.add_systems(Update, play_round_over);
        app.update();
        assert_one_shot(&mut app, &sources[7]);
    }

    fn assert_one_shot(app: &mut App, expected: &Handle<AudioSource>) {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        let (entity, player, settings) = query.single(world);
        assert_eq!(player.0.id(), expected.id());
        assert!(matches!(settings.mode, bevy::audio::PlaybackMode::Despawn));
        world.despawn(entity);
    }
}
