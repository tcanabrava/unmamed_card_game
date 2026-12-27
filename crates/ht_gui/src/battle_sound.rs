//! Short, original one-shots. The same clock drives contact poses, HP and audio.
use crate::battle_feedback::{BattlePlayback, CONTACT, Clip, SECOND};
use bevy::{audio::Volume, prelude::*};
use ht_battle::{CardKind, Side, Standing};
use ht_battle_view::BattleView;

#[derive(Resource, Default)]
pub(crate) struct Muted(pub bool);

const SOUNDS: [&str; 19] = [
    "flick",
    "guard",
    "stamp",
    "grit",
    "rush",
    "coin",
    "hit",
    "tear",
    "block",
    "miss",
    "combo",
    "win",
    "loss",
    "book",
    "keys",
    "tape",
    "tray",
    "clock",
    "heartbeat",
];

#[derive(Debug, PartialEq)]
pub(crate) enum Cue {
    Sample(&'static str, f32),
    EnemyThrow,
}

impl Cue {
    // Routes uses the opponent's display name in Fight. The stage identifies
    // the same prop as battle_fx::strike in both game modes.
    fn sample(self, opponent: &str) -> (&'static str, f32) {
        match self {
            Self::Sample(name, speed) => (name, speed),
            Self::EnemyThrow => match opponent.rsplit('/').next().unwrap_or_default() {
                "bad_professor.png" | "thesis_supervisor.png" => ("book", 1.),
                "landlord.png" => ("keys", 1.),
                "politician.png" => ("tape", 1.),
                "beggar.png" => ("coin", 1.),
                "fake_collector.png" => ("coin", 0.84),
                "pickpocket.png" => ("flick", 0.75),
                "petition_scammer.png" => ("flick", 1.28),
                "shift_manager.png" => ("clock", 1.),
                "expensive_waiter.png" => ("tray", 1.),
                "christmas_vendor.png" => ("coin", 1.15),
                "aggressive_drunk.png" => ("tray", 0.76),
                "housing_office.png" => ("stamp", 1.22),
                _ => ("flick", 0.92),
            },
        }
    }
}

/// Testing a half-open interval also covers frames that cross both hits.
pub(crate) fn collect(clip: &Clip, old: f32, cues: &mut Vec<Cue>) {
    let crosses = |time| old < time && time <= clip.elapsed;
    let play = &clip.play;
    use CardKind::*;
    use Cue::Sample;
    let kind = play.card.kind;
    if crosses(crate::battle_fx::release_time(kind)) {
        match kind {
            CashIn => cues.push(Sample("coin", 1.)),
            Attack if play.side == Side::Enemy => cues.push(Cue::EnemyThrow),
            Attack | DoubleStrike | Expose => cues.push(Sample("flick", 1.)),
            _ => {}
        }
    }
    if crosses(CONTACT) {
        match kind {
            Defense => cues.push(Sample("guard", 1.)),
            PowerTrip => cues.push(Sample("grit", 1.)),
            WebSearch => cues.push(Sample("rush", 1.)),
            Expose => cues.push(Sample("stamp", 1.)),
            _ => {}
        }
    }
    for (i, hit) in play.result.hits.iter().enumerate() {
        if !crosses(CONTACT + SECOND * i as f32) {
            continue;
        }
        if hit.blocked > 0 {
            cues.push(Sample("block", 1.));
        }
        if hit.damage > 0 {
            if kind == DoubleStrike {
                cues.push(Sample("tear", if i == 0 { 0.9 } else { 1.23 }));
            } else {
                cues.push(Sample("hit", if hit.damage >= 5 { 0.84 } else { 1. }));
            }
            if clip.finisher().is_some() && clip.first_damage_index() == Some(i) {
                cues.push(Sample("combo", 1.));
            }
        } else if hit.blocked == 0 {
            cues.push(Sample("miss", 1.));
        }
    }
    if clip.saved_by_shield() && crosses(clip.last_contact() + 0.09) {
        cues.push(Sample("combo", 1.18));
    }
    if crosses(clip.last_contact() + 0.30) {
        match play.after.standing() {
            Standing::Won => cues.push(Sample("win", 1.)),
            Standing::Lost => cues.push(Sample("loss", 1.)),
            Standing::Continues => {}
        }
    }
}

pub(crate) fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    view: Res<BattleView>,
    mut muted: ResMut<Muted>,
) {
    if view.stage.is_some() && keys.just_pressed(KeyCode::F7) {
        muted.0 = !muted.0;
    }
}

#[derive(Component)]
pub(crate) struct OneShot;

#[derive(Component)]
pub(crate) struct Heartbeat;

pub(crate) fn play(
    mut commands: Commands,
    view: Res<BattleView>,
    mut playback: ResMut<BattlePlayback>,
    muted: Res<Muted>,
    health: Res<crate::battle_health::CriticalHealth>,
    server: Res<AssetServer>,
    mut bank: Local<std::collections::HashMap<&'static str, Handle<AudioSource>>>,
    playing: Query<(Entity, Has<AudioSink>, Has<Heartbeat>), With<OneShot>>,
) {
    // When no audio device is present Bevy never attaches a sink.
    for (entity, started, heartbeat) in &playing {
        if muted.0 || !started || (heartbeat && (!health.active() || health.quiet)) {
            commands.entity(entity).despawn();
        }
    }
    if view.stage.is_some() && bank.is_empty() {
        for name in SOUNDS {
            bank.insert(name, server.load(format!("battle/sounds/{name}.ogg")));
        }
    }
    if health.beat
        && !muted.0
        && view.stage.is_some()
        && let Some(handle) = bank.get("heartbeat").filter(|h| server.is_loaded(h.id()))
    {
        commands.spawn((
            OneShot,
            Heartbeat,
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.44)),
        ));
    }
    for cue in playback.motion.sounds.drain(..) {
        let Some(stage) = view.stage.as_ref().filter(|_| !muted.0) else {
            continue;
        };
        let (name, speed) = cue.sample(&stage.opponent);
        if let Some(handle) = bank.get(name).filter(|h| server.is_loaded(h.id())) {
            commands.spawn((
                OneShot,
                AudioPlayer::new(handle.clone()),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::Linear(0.55))
                    .with_speed(speed),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::Decodable;
    use ht_battle::{Card, Fight};

    #[test]
    fn shield_then_lethal_hit_plays_one_combo_and_one_victory() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 1, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.player_state.combo = 3;
        fight.enemy_state.shield = 4;
        let play = fight
            .play_recorded(Side::Player, Card::new(CardKind::DoubleStrike, 1))
            .unwrap();
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play,
            elapsed: 0.,
        };
        for times in [&[0.9][..], &[0.1, CONTACT, CONTACT + SECOND, 0.9][..]] {
            let mut cues = vec![];
            let mut old = 0.;
            for &time in times {
                clip.elapsed = time;
                collect(&clip, old, &mut cues);
                old = time;
            }
            assert_eq!(
                cues.into_iter()
                    .map(|cue| cue.sample("").0)
                    .collect::<Vec<_>>(),
                ["flick", "block", "tear", "combo", "win"]
            );
        }
    }

    #[test]
    fn enemy_prop_uses_stage_art_in_both_modes() {
        for (actor, sound) in [
            ("landlord", "keys"),
            ("politician", "tape"),
            ("bad_professor", "book"),
            ("shift_manager", "clock"),
            ("expensive_waiter", "tray"),
            ("police", "flick"),
        ] {
            let path = format!("battle/characters/{actor}.png");
            assert_eq!(Cue::EnemyThrow.sample(&path).0, sound);
            assert!(SOUNDS.contains(&sound));
        }
    }

    #[test]
    fn all_effects_decode_and_have_headroom() {
        for name in SOUNDS {
            let path = format!(
                "{}/../../assets/battle/sounds/{name}.ogg",
                env!("CARGO_MANIFEST_DIR")
            );
            let source = AudioSource {
                bytes: std::fs::read(path).unwrap().into(),
            };
            let peak = source.decoder().map(f32::abs).fold(0., f32::max);
            assert!((0.05..0.95).contains(&peak), "{name} peak {peak}");
        }
    }
}
