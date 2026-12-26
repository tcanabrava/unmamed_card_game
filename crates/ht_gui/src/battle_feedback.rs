//! Translate exact rules feedback and synchronize visuals with the dice reveal.
use crate::battle_options::{BattleOptions, Timing};
use crate::prelude::*;
use bevy_fluent::Localization;
use ht_battle_view::{BattleImpact, Combatant, FeedbackTheme};
use ht_core::game::{BattleExchange, BattleStat, Signature};
#[derive(Resource, Default)]
pub(crate) struct BattlePlayback {
    pub transition: crate::battle_transition::Transition,
    pub rehearsal: Option<crate::battle_rehearsal::Rehearsal>,
    pub enemy: Option<String>,
    /// Who is on the stage while the last moves are played back.
    pub cast: crate::battle_pair::Cast,
    pending: VecDeque<BattleExchange>,
    pub ending: Option<crate::battle_ending::Ending>,
    pub motion: Motion,
    pub top: f32,
}
impl BattlePlayback {
    /// The hand rebuilds after capture and before the first animation frame.
    /// Its departing card still needs the resources the play just consumed.
    pub fn departing_play(&self) -> Option<(&str, &ht_battle::Modifiers)> {
        let event = self.pending.front().filter(|event| !event.opponent)?;
        Some((
            event.card.as_deref()?,
            &event.play.as_ref()?.before.player_state,
        ))
    }

    /// Follow the move being shown, not the end of the queue.
    pub fn follow_cast(&mut self, data: &GameData) {
        let play = self
            .motion
            .active()
            .map(|clip| &clip.play)
            .or_else(|| self.pending.front()?.play.as_ref());
        if let Some(play) = play {
            let cast = crate::battle_pair::Cast::of(&play.before, data);
            if cast != self.cast {
                self.cast = cast;
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.transition.active() || self.resolving()
    }
    pub fn resolving(&self) -> bool {
        !self.pending.is_empty() || self.ending.is_some() || self.motion.busy()
    }
    pub fn hold_hand(&self) -> bool {
        self.transition.covering()
            || self.ending.is_some()
            || self
                .pending
                .iter()
                .any(|e| e.opponent || e.result.is_some())
            || self
                .motion
                .active()
                .is_some_and(|a| a.play.side == Side::Enemy || a.play.after.resolve <= 0)
    }
    pub fn waits_for_roll(&self, presentation: &Presentation, roller: &DiceRoller) -> bool {
        self.pending
            .front()
            .and_then(|event| event.roll_sequence)
            .is_some_and(|sequence| !presentation.feedback_ready(sequence, roller))
    }
}
pub(crate) fn capture(
    mut state: ResMut<UiState>,
    mut playback: ResMut<BattlePlayback>,
    mut theme: ResMut<FeedbackTheme>,
    fonts: Option<Res<Fonts>>,
    window: Single<&Window>,
    mut identity: Local<Option<(usize, u64, usize)>>,
) {
    let current = (
        Arc::as_ptr(&state.data) as usize,
        state.game.seed,
        state.game.map_index,
    );
    if *identity != Some(current) {
        *playback = BattlePlayback::default();
        *identity = Some(current);
        // Loading or opening a bot fixture must not replay old presentation events.
        state.game.drain_battle_feedback();
    }
    for event in state.game.drain_battle_feedback() {
        playback.enemy = Some(event.enemy.clone());
        playback.pending.push_back(event);
    }
    if !playback.busy() && matches!(state.game.phase, Phase::Encounter(_)) {
        playback.top = crate::battle_view::stage_top(&state);
    }
    if let Some(fonts) = fonts {
        theme.font = fonts.bold.clone();
    }
    theme.viewport = Vec2::new(window.width(), window.height());
    theme.top = playback.top;
}
pub(crate) fn present(
    mut playback: ResMut<BattlePlayback>,
    presentation: Res<Presentation>,
    roller: Res<DiceRoller>,
    time: Res<Time>,
    options: Res<BattleOptions>,
    reduced: Option<Res<ht_battle_view::ReducedMotion>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    state: Res<UiState>,
    catalog: Option<Res<Localization>>,
    mut impacts: MessageWriter<BattleImpact>,
) {
    if options.open {
        return;
    }
    let translate = |message: UiText| {
        catalog
            .as_ref()
            .filter(|catalog| !catalog.is_empty())
            .map_or_else(
                || message.english(),
                |catalog| {
                    message
                        .resolve(catalog)
                        .replace(['\u{2068}', '\u{2069}'], "")
                },
            )
    };
    playback.motion.advance(
        time.delta_secs(),
        options.timing,
        reduced.is_some_and(|r| r.0),
        keys.as_deref(),
        translate,
        &mut impacts,
    );
    if playback.motion.busy() {
        return;
    }
    let was_ending = playback.ending.is_some();
    playback.advance_ending(time.delta_secs(), options.timing, keys.as_deref());
    if was_ending
        && playback.ending.is_none()
        && matches!(state.game.phase, Phase::Bus | Phase::Move { .. } | Phase::Node)
    {
        playback.transition.leave();
    }
    while playback.ending.is_none() {
        let Some(event) = playback.pending.front() else {
            break;
        };
        if event
            .roll_sequence
            .is_some_and(|sequence| !presentation.feedback_ready(sequence, &roller))
        {
            break;
        }
        let mut event = playback.pending.pop_front().unwrap();
        if let Some(play) = event.play.take() {
            let id = event.card.as_ref().unwrap();
            playback.motion.push(id, play, &state.data, translate);
            // Defer rewards and the victory panel until the last contact.
            if event.result.is_some() {
                playback.pending.push_front(event);
            }
            return;
        }
        let Some(result) = event.result else { continue };
        playback.start_ending(result, &event.enemy);
        for change in event.changes {
            let (target, label, harmful) = match change.stat {
                BattleStat::Resolve
                | BattleStat::Shield
                | BattleStat::EnemyShield
                | BattleStat::Growth
                | BattleStat::EnemyGrowth
                | BattleStat::Power
                | BattleStat::EnemyPower
                | BattleStat::Composure => continue,
                BattleStat::Money => (Combatant::Player, "battle-stat-money", change.amount < 0),
                BattleStat::Grades => (Combatant::Player, "battle-stat-grades", change.amount < 0),
                BattleStat::Social => (Combatant::Player, "battle-stat-social", change.amount < 0),
                BattleStat::Credits => {
                    (Combatant::Player, "battle-stat-credits", change.amount < 0)
                }
                BattleStat::Housing => {
                    (Combatant::Player, "battle-stat-housing", change.amount < 0)
                }
                BattleStat::Rent => (Combatant::Player, "battle-stat-rent", change.amount > 0),
                BattleStat::Health => (Combatant::Player, "battle-stat-health", change.amount < 0),
            };
            impacts.write(BattleImpact {
                target,
                amount: change.amount,
                label: translate(msg(label)),
                harmful,
            });
        }
        break;
    }
    if playback.ending.is_none() && playback.pending.is_empty() && !presentation.busy() {
        playback.enemy = None;
        if let Phase::Encounter(enc) = &state.game.phase {
            playback
                .motion
                .remember(&enc.fight, &enc.enemy_plan, enc.initial_resolve);
            playback.motion.other_plan = enc
                .partner
                .as_ref()
                .map_or_else(Vec::new, |other| other.plan.clone());
        }
    }
}

use ht_battle::{CardKind, Fight, PlayedCard, Side, Standing};

pub(crate) const CONTACT: f32 = 0.31;
pub(crate) const SECOND: f32 = 0.15;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Finisher {
    Enemy(Signature),
    Tax,
    Coffee,
    Paperwork,
    Rally,
    Appeal,
}

impl Finisher {
    pub fn title(self) -> UiText {
        msg(match self {
            Self::Enemy(combo) => return combo.name(),
            Self::Tax => "battle-finisher-tax",
            Self::Coffee => "battle-finisher-coffee",
            Self::Paperwork => "battle-finisher-paperwork",
            Self::Rally => "battle-finisher-rally",
            Self::Appeal => "battle-finisher-appeal",
        })
    }
}

pub(crate) struct Clip {
    pub signature: Option<Signature>,
    pub name: String,
    pub reply: Option<crate::enemy_card::Face>,
    pub play: PlayedCard,
    pub elapsed: f32,
}

impl Clip {
    /// Only celebrate a clean block that absorbed an otherwise lethal card.
    /// A double strike must resolve in full before the player sees the save.
    pub fn saved_by_shield(&self) -> bool {
        let p = &self.play;
        p.side == Side::Enemy && p.result.damage == 0 && p.result.blocked >= p.before.patience
    }

    pub fn first_damage_index(&self) -> Option<usize> {
        self.play.result.hits.iter().position(|hit| hit.damage > 0)
    }

    /// Only call out a combo when the attack actually lands.
    pub fn finisher(&self) -> Option<Finisher> {
        let p = &self.play;
        if p.result.damage == 0 {
            return None;
        }
        if p.side == Side::Enemy {
            return self.signature.map(Finisher::Enemy);
        }
        let m = &p.before.player_state;
        match p.card.kind {
            _ if p.result.bonus_damage > 0 && p.card.twist == ht_battle::Twist::Rally => {
                Some(Finisher::Rally)
            }
            _ if p.result.bonus_damage > 0 && p.card.twist == ht_battle::Twist::Appeal => {
                Some(Finisher::Appeal)
            }
            CardKind::CashIn if p.result.shield_spent >= 3 && m.combo >= 3 => Some(Finisher::Tax),
            CardKind::DoubleStrike if m.temporary > 0 && p.result.hits.len() == 2 => {
                Some(Finisher::Coffee)
            }
            _ if m.combo >= 3 => Some(Finisher::Paperwork),
            _ => None,
        }
    }

    /// Hold the action timeline on a finisher or the final life-saving block. Consume the
    /// overshoot too, so the pause lasts the same time at low frame rates.
    fn hit_stop(&mut self, old: f32, remaining: &mut f32) {
        let start = if *remaining > 0. {
            old
        } else {
            let contact = if self.saved_by_shield() {
                self.last_contact()
            } else if let Some(i) = self
                .first_damage_index()
                .filter(|_| self.finisher().is_some())
            {
                CONTACT + i as f32 * SECOND
            } else {
                return;
            };
            if old >= contact || self.elapsed < contact {
                return;
            }
            *remaining = 0.065;
            contact
        };
        let spare = self.elapsed - start;
        self.elapsed = start + (spare - *remaining).max(0.);
        *remaining = (*remaining - spare).max(0.);
    }

    pub fn last_contact(&self) -> f32 {
        CONTACT
            + if self.play.result.hits.len() == 2 {
                SECOND
            } else {
                0.
            }
    }

    pub fn perk_contact(&self) -> f32 {
        let result = &self.play.result;
        // A weakened double strike can miss first and trigger Hangover only
        // when the second hit reaches the student's shield.
        if result.new_phase
            || (result.self_weak > 0 && result.hits.first().is_some_and(|hit| hit.blocked == 0))
        {
            self.last_contact()
        } else {
            CONTACT
        }
    }

    fn duration(&self) -> f32 {
        if self.play.after.standing() != Standing::Continues
            || crate::battle_pair::one_down(&self.play)
        {
            return self.last_contact() + 0.90;
        }
        if self.saved_by_shield() {
            return self.last_contact() + 0.68;
        }
        if self.signature.is_some() || self.finisher().is_some() {
            return self.last_contact() + 0.49;
        }
        if self.play.result.triggered != ht_battle::Passive::None {
            return self.last_contact() + 0.4;
        }
        0.53 + if self.play.result.hits.len() > 1 {
            SECOND
        } else {
            0.
        }
    }

    /// The attack clock starts only once the enemy card has cleared.
    /// Dropping the face here also keeps the last reading frame free of impacts.
    fn advance_clock(
        &mut self,
        dt: f32,
        timing: Timing,
        keys: Option<&ButtonInput<KeyCode>>,
    ) -> bool {
        if let Some(face) = &mut self.reply {
            if face.advance(dt, timing, keys) {
                self.reply = None;
            }
            return false;
        }
        self.elapsed += dt * timing.rate();
        true
    }

    /// Emit resolved changes at contact, including both strikes on a long frame.
    fn impacts(&self, old: f32, tr: impl Fn(UiText) -> String, mut emit: impl FnMut(BattleImpact)) {
        use Combatant::{Opponent, Player};
        let p = &self.play;
        let r = &p.result;
        let (source, target) = match p.side {
            Side::Player => (Player, Opponent),
            Side::Enemy => (Opponent, Player),
        };
        let crossed = |at| old < at && at <= self.elapsed;
        let mut show = |target, amount, label, harmful| {
            emit(BattleImpact {
                target,
                amount,
                label: tr(label),
                harmful,
            });
        };
        for (i, hit) in r.hits.iter().enumerate() {
            if !crossed(CONTACT + i as f32 * SECOND) {
                continue;
            }
            if hit.blocked > 0 {
                show(
                    target,
                    0,
                    msg("battle-impact-blocked").arg("n", hit.blocked),
                    false,
                );
            } else if hit.damage == 0 {
                show(target, 0, msg("battle-impact-miss"), false);
            }
            if hit.damage > 0 {
                show(target, -hit.damage, msg("battle-impact-hp"), true);
            }
        }
        if crossed(self.perk_contact()) {
            if r.phase_shield > 0 {
                show(target, r.phase_shield, msg("battle-impact-shield"), false);
            } else if r.triggered == ht_battle::Passive::Review {
                show(target, 0, msg("battle-appeal-impact"), false);
            }
            if r.new_phase && r.triggered != ht_battle::Passive::Review {
                show(target, 0, msg("battle-impact-phase"), false);
            }
            if r.healed > 0 {
                show(target, r.healed, msg("battle-impact-healed"), false);
            }
            if r.self_weak > 0 {
                show(source, r.self_weak, msg("battle-impact-weak"), true);
            }
        }
        if !crossed(CONTACT) {
            return;
        }
        if r.ignored {
            show(target, 0, msg("battle-impact-ignored"), false);
        }
        // Only show resources actually gained. A capped File or Recruit adds nothing.
        let (before, after) = match p.side {
            Side::Player => (&p.before.player_state, &p.after.player_state),
            Side::Enemy => (&p.before.enemy_state, &p.after.enemy_state),
        };
        for (actor, amount, label, harmful) in [
            (source, r.shield, "battle-impact-shield", false),
            (source, r.growth, "battle-compact-power", false),
            (source, r.temporary, "battle-compact-rush", false),
            (source, r.stolen, "battle-impact-stolen", false),
            (source, after.files - before.files, "twist-file", false),
            (
                source,
                after.allies - before.allies,
                "battle-impact-ally",
                false,
            ),
            (target, r.weakened, "battle-impact-weak", true),
        ] {
            if amount > 0 {
                show(actor, amount, msg(label), harmful);
            }
        }
    }

    /// Show the exact resolved state, withholding the second contact until it lands.
    pub fn frame(&self) -> Fight {
        let p = &self.play;
        if self.elapsed < CONTACT {
            let mut view = p.before.clone();
            view.cards_left = p.after.cards_left;
            view.opening_locked = true;
            if p.result.shield_spent > 0 && self.elapsed >= 0.13 {
                if p.side == Side::Player {
                    view.player_state.shield = 0;
                } else {
                    view.enemy_state.shield = 0;
                }
            }
            return view;
        }
        let mut view = p.after.clone();
        if self.elapsed < CONTACT + SECOND
            && let Some(hit) = p.result.hits.get(1)
        {
            if p.side == Side::Player {
                view.resolve += hit.damage;
                view.enemy_state.shield += hit.blocked;
                if p.result.new_phase {
                    view.passive = p.before.passive;
                    view.second = p.before.second;
                    view.resolve -= p.result.healed;
                    view.enemy_state.shield -= p.result.phase_shield;
                }
            } else {
                view.patience += hit.damage;
                view.player_state.shield += hit.blocked;
                if self.elapsed < self.perk_contact() {
                    view.enemy_state.weak -= p.result.self_weak;
                }
            }
        }
        view
    }
}

#[derive(Default, Resource)]
pub(crate) struct Motion {
    clips: VecDeque<Clip>,
    stop_remaining: f32,
    pub sounds: Vec<crate::battle_sound::Cue>,
    pub plan: Vec<String>,
    /// What the second enemy announced.
    pub other_plan: Vec<String>,
    pub opening: Option<Fight>,
    pub completed: usize,
    pub max_enemy: i32,
}

impl Motion {
    pub fn remember(&mut self, fight: &Fight, plan: &[String], max_enemy: i32) {
        self.max_enemy = max_enemy;
        if self.plan != plan {
            self.plan = plan.to_owned();
        }
        if self.opening.as_ref() != Some(fight) {
            self.opening = Some(fight.clone());
        }
        self.completed = 0;
    }
    pub fn push(
        &mut self,
        id: &str,
        play: PlayedCard,
        data: &GameData,
        tr: impl Fn(UiText) -> String,
    ) {
        let (name, reply) = match play.side {
            Side::Player => (tr(content("card", id, "name", &data.cards[id].name)), None),
            Side::Enemy => {
                let card = &data.enemy_cards[id];
                let name = tr(content("intent", id, "name", &card.name));
                let reply = crate::enemy_card::Face::new(
                    tr(crate::battle_view::move_label(play.card.kind)),
                    tr(content("intent", id, "text", &card.text)),
                    tr(ht_core::message::battle_effect(
                        play.card.kind,
                        &play.result,
                    )),
                );
                (name, Some(reply))
            }
        };
        if play.side == Side::Enemy
            && self.completed == 0
            && !self.clips.iter().any(|clip| clip.play.side == Side::Enemy)
        {
            self.opening = Some(play.before.clone());
        }
        // The second of two enemies has their turn, with their own cards.
        if play.side == Side::Enemy
            && self
                .opening
                .as_ref()
                .is_some_and(|f| f.partner.is_some() && f.enemy != play.before.enemy)
        {
            self.opening = Some(play.before.clone());
            std::mem::swap(&mut self.plan, &mut self.other_plan);
            self.completed = 0;
        }
        // Routes queues the whole reply at once, campaign queues one move
        // at a time. The recorded action number is identical in both.
        let signature = if play.side == Side::Enemy {
            Signature::find(play.before.passive, &self.plan)
                .filter(|(index, _)| {
                    *index == play.before.enemy_state.actions_used as usize
                        && self.plan[*index] == id
                })
                .map(|(_, combo)| combo)
        } else {
            None
        };
        self.clips.push_back(Clip {
            signature,
            name,
            reply,
            play,
            elapsed: 0.,
        });
    }
    pub fn busy(&self) -> bool {
        !self.clips.is_empty()
    }
    pub fn active(&self) -> Option<&Clip> {
        self.clips.front()
    }
    pub fn current_reply_mut(&mut self) -> Option<&mut crate::enemy_card::Face> {
        self.clips.front_mut()?.reply.as_mut()
    }
    pub fn advance(
        &mut self,
        dt: f32,
        timing: Timing,
        reduced: bool,
        keys: Option<&ButtonInput<KeyCode>>,
        tr: impl Fn(UiText) -> String,
        impacts: &mut MessageWriter<BattleImpact>,
    ) {
        let Some(clip) = self.clips.front_mut() else {
            return;
        };
        let old = clip.elapsed;
        if !clip.advance_clock(dt, timing, keys) {
            return;
        }
        if reduced {
            self.stop_remaining = 0.;
        } else {
            clip.hit_stop(old, &mut self.stop_remaining);
        }
        crate::battle_sound::collect(clip, old, &mut self.sounds);
        clip.impacts(old, tr, |impact| {
            impacts.write(impact);
        });
        if clip.elapsed >= clip.duration() {
            if clip.play.side == Side::Enemy {
                self.completed += 1;
            }
            self.clips.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ht_battle::{Card, CardKind};

    #[test]
    fn departing_pass_keeps_the_power_it_had_before_spending_shield() {
        let data = Arc::new(
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap(),
        );
        let mut game = Game::practice_battle(data, 122, "politician").unwrap();
        game.hand[0] = "polite_excuse".into();
        game.hand[1] = "show_student_card".into();
        game.encounter_play(0, &[]).unwrap();
        game.drain_battle_feedback();
        game.encounter_play(0, &[]).unwrap();
        let mut playback = BattlePlayback::default();
        playback.pending.extend(game.drain_battle_feedback());
        let (id, before) = playback.departing_play().unwrap();
        assert_eq!(id, "show_student_card");
        let pass = game.data.cards[id].battle;
        assert_eq!(before.attack(pass), 8);
        let Phase::Encounter(enc) = &game.phase else {
            unreachable!()
        };
        assert_eq!(enc.player_state.attack(pass), 2);
    }

    fn notices(clip: &Clip, old: f32) -> Vec<(Combatant, i32, String)> {
        let mut out = vec![];
        clip.impacts(
            old,
            |m| m.english(),
            |i| out.push((i.target, i.amount, i.label)),
        );
        out
    }

    #[test]
    fn only_a_clean_lethal_block_pauses_on_the_final_hit() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 4, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.begin_enemy_turn();
        for (shield, power, saved) in [(4, 2, true), (3, 2, false), (4, 1, false)] {
            fight.player_state.shield = shield;
            let mut clip = Clip {
                name: String::new(),
                signature: None,
                reply: None,
                play: fight
                    .clone()
                    .play_recorded(Side::Enemy, Card::new(CardKind::DoubleStrike, power))
                    .unwrap(),
                elapsed: CONTACT + 0.02,
            };
            assert_eq!(clip.saved_by_shield(), saved);
            let mut stop = 0.;
            clip.hit_stop(0., &mut stop);
            assert_eq!(stop, 0.);
            clip.elapsed = clip.last_contact() + 0.02;
            clip.hit_stop(CONTACT + 0.02, &mut stop);
            assert_eq!(stop > 0., saved);
            let mut cues = vec![];
            clip.elapsed = clip.duration();
            crate::battle_sound::collect(&clip, 0., &mut cues);
            assert_eq!(
                cues.iter()
                    .filter(|cue| matches!(cue, crate::battle_sound::Cue::Sample("combo", _)))
                    .count(),
                usize::from(saved)
            );
        }
    }

    #[test]
    fn hangover_waits_for_the_first_blocked_hit() {
        use Combatant::{Opponent, Player};
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.begin_enemy_turn();
        f.passive = ht_battle::Passive::Hangover;
        f.enemy_state.weak = 1;
        f.player_state.shield = 2;
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: f
                .play_recorded(Side::Enemy, Card::new(CardKind::DoubleStrike, 1))
                .unwrap(),
            elapsed: CONTACT,
        };
        assert_eq!(notices(&clip, 0.), [(Player, 0, "Miss".into())]);
        assert_eq!(clip.frame().enemy_state.weak, 0);
        clip.elapsed += SECOND;
        assert_eq!(
            notices(&clip, CONTACT),
            [
                (Player, 0, "1 blocked".into()),
                (Opponent, 2, "Weak".into())
            ]
        );
        assert_eq!(clip.frame().enemy_state.weak, 2);
    }

    #[test]
    fn defense_shows_only_resources_actually_gained() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.player_state.files = 2;
        let mut card = Card::new(CardKind::Defense, 3);
        card.twist = ht_battle::Twist::File;
        let mut play = || Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: f.play_recorded(Side::Player, card).unwrap(),
            elapsed: CONTACT,
        };
        let shield = (Combatant::Player, 3, "Shield".into());
        assert_eq!(
            notices(&play(), 0.),
            [shield.clone(), (Combatant::Player, 1, "File".into())]
        );
        assert_eq!(notices(&play(), 0.), [shield]);
    }

    #[test]
    fn finishers_follow_the_damage_that_gets_through() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        let try_move = |kind, combo, temporary, shield, block| {
            let mut f = fight.clone();
            f.player_state.combo = combo;
            f.player_state.temporary = temporary;
            f.player_state.shield = shield;
            f.enemy_state.shield = block;
            Clip {
                name: String::new(),
                signature: None,
                reply: None,
                play: f.play_recorded(Side::Player, Card::new(kind, 1)).unwrap(),
                elapsed: 0.,
            }
        };
        use CardKind::{CashIn, DoubleStrike};
        assert_eq!(try_move(CashIn, 3, 0, 3, 0).finisher(), Some(Finisher::Tax));
        assert_eq!(
            try_move(DoubleStrike, 0, 1, 0, 0).finisher(),
            Some(Finisher::Coffee)
        );
        assert_eq!(try_move(DoubleStrike, 2, 0, 0, 0).finisher(), None);
        let partly_blocked = try_move(DoubleStrike, 3, 0, 0, 4);
        assert_eq!(partly_blocked.finisher(), Some(Finisher::Paperwork));
        assert_eq!(partly_blocked.first_damage_index(), Some(1));
        let blocked = try_move(DoubleStrike, 3, 0, 0, 5);
        assert_eq!(blocked.finisher(), None);
        assert_eq!(blocked.first_damage_index(), None);
    }

    #[test]
    fn hit_stop_waits_for_damage_and_preserves_frame_overshoot() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.player_state.combo = 3;
        f.enemy_state.shield = 4;
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: f
                .play_recorded(Side::Player, Card::new(CardKind::DoubleStrike, 1))
                .unwrap(),
            elapsed: 0.,
        };
        let mut remaining = 0.;
        let mut impacts = Vec::new();
        for (dt, expected) in [
            (CONTACT + 0.02, CONTACT + 0.02),
            (SECOND, CONTACT + SECOND),
            (0.03, CONTACT + SECOND),
            (0.04, CONTACT + SECOND + 0.025),
        ] {
            let old = clip.elapsed;
            clip.elapsed += dt;
            clip.hit_stop(old, &mut remaining);
            impacts.extend(notices(&clip, old));
            assert!((clip.elapsed - expected).abs() < 0.00001);
        }
        assert_eq!(remaining, 0.);
        assert_eq!(
            impacts,
            [
                (Combatant::Opponent, 0, "4 blocked".into()),
                (Combatant::Opponent, -1, "HP".into()),
            ]
        );
        clip.elapsed = 0.8;
        clip.hit_stop(0., &mut remaining);
        assert!((clip.elapsed - 0.735).abs() < 0.00001);
        assert_eq!(remaining, 0.);
    }

    #[test]
    fn supervisor_switches_phase_on_the_last_contact() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.passive = ht_battle::Passive::Review;
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: fight
                .play_recorded(Side::Player, Card::new(CardKind::DoubleStrike, 5))
                .unwrap(),
            elapsed: CONTACT,
        };
        let first = clip.frame();
        assert_eq!(first.passive, ht_battle::Passive::Review);
        assert_eq!(first.enemy_state.shield, 0);
        assert_eq!(notices(&clip, 0.), [(Combatant::Opponent, -5, "HP".into())]);
        clip.elapsed += SECOND;
        let last = clip.frame();
        assert_eq!(last.passive, ht_battle::Passive::Viva);
        assert_eq!(last.enemy_state.shield, 3);
        assert_eq!(
            notices(&clip, CONTACT),
            [
                (Combatant::Opponent, -5, "HP".into()),
                (Combatant::Opponent, 3, "Shield".into()),
            ]
        );
    }

    #[test]
    fn successful_appeal_delays_viva_until_the_last_hit_without_showing_shield() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut fight = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        fight.prepare_round(&mut rng);
        fight.passive = ht_battle::Passive::Review;
        fight.player_state.files = 2;
        let mut card = Card::new(CardKind::DoubleStrike, 3);
        card.twist = ht_battle::Twist::Appeal;
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play: fight.play_recorded(Side::Player, card).unwrap(),
            elapsed: CONTACT,
        };
        assert_eq!(clip.frame().passive, ht_battle::Passive::Review);
        clip.elapsed += SECOND;
        assert_eq!(clip.frame().passive, ht_battle::Passive::Viva);
        assert_eq!(clip.frame().enemy_state.shield, 0);
        assert_eq!(
            notices(&clip, CONTACT),
            [
                (Combatant::Opponent, -3, "HP".into()),
                (Combatant::Opponent, 0, "Appeal upheld".into()),
            ]
        );
    }

    #[test]
    fn shield_and_damage_tick_at_their_own_contacts() {
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec!["reply".into()], &mut rng);
        f.prepare_round(&mut rng);
        f.player_state.combo = 3;
        f.enemy_state.shield = 3;
        let play = f
            .play_recorded(Side::Player, Card::new(CardKind::DoubleStrike, 1))
            .unwrap();
        let mut clip = Clip {
            name: String::new(),
            signature: None,
            reply: None,
            play,
            elapsed: 0.,
        };
        let before = clip.frame();
        assert_eq!(
            (
                before.resolve,
                before.enemy_state.shield,
                before.player_state.combo
            ),
            (20, 3, 3)
        );
        clip.elapsed = CONTACT;
        let first = clip.frame();
        let first_hit = notices(&clip, 0.);
        assert_eq!(
            first_hit,
            [
                (Combatant::Opponent, 0, "3 blocked".into()),
                (Combatant::Opponent, -1, "HP".into()),
            ]
        );
        assert_eq!(
            (
                first.resolve,
                first.enemy_state.shield,
                first.player_state.combo
            ),
            (19, 0, 0)
        );
        clip.elapsed = CONTACT + SECOND;
        assert_eq!(clip.frame().resolve, 18);
        let second_hit = notices(&clip, CONTACT);
        assert_eq!(second_hit, [(Combatant::Opponent, -1, "HP".into())]);
        assert_eq!(notices(&clip, 0.), [first_hit, second_hit].concat());
        assert!(notices(&clip, clip.elapsed).is_empty());
    }

    #[test]
    fn only_a_landed_signature_payoff_plays_the_finisher() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut rng = ht_core::rng::Rng::new(1);
        let plan = vec!["broken_projector".into(), "read_my_book".into()];
        for shield in [0, 6] {
            let mut f = Fight::start("test", 20, 12, plan.clone(), &mut rng);
            f.prepare_round(&mut rng);
            f.passive = ht_battle::Passive::Tenure;
            f.enemy_cards_left = 2;
            f.player_state.shield = shield;
            let mut motion = Motion::default();
            motion.remember(&f, &plan, 20);
            f.begin_enemy_turn();
            for id in &plan {
                let play = f
                    .play_recorded(Side::Enemy, data.enemy_cards[id].battle)
                    .unwrap();
                motion.push(id, play, &data, |m| m.english());
            }
            assert!(motion.clips[0].signature.is_none());
            let payoff = &motion.clips[1];
            assert!(payoff.signature.is_some());
            assert_eq!(payoff.play.result.damage, 6 - shield);
            assert_eq!(
                matches!(payoff.finisher(), Some(Finisher::Enemy(_))),
                shield == 0
            );
        }
    }

    #[test]
    fn every_enemy_move_keeps_its_own_name_punchline_and_resolved_effect() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let mut rng = ht_core::rng::Rng::new(115);
        for (id, card) in &data.enemy_cards {
            let mut fight = Fight::start("test", 20, 12, vec![id.clone()], &mut rng);
            fight.prepare_round(&mut rng);
            fight.player_state.shield = 2;
            fight.begin_enemy_turn();
            let play = fight.play_recorded(Side::Enemy, card.battle).unwrap();
            let expected =
                ht_core::message::battle_effect(card.battle.kind, &play.result).english();
            let mut motion = Motion::default();
            motion.push(id, play, &data, |m| m.english());
            let clip = motion.active().unwrap();
            let face = clip.reply.as_ref().unwrap();
            assert_eq!(clip.name, card.name);
            assert!(!card.text.trim().is_empty(), "{id}");
            assert_eq!(face.joke, card.text);
            assert_eq!(face.effect, expected);
            assert_eq!(face.age, 0.);
        }
    }

    #[test]
    fn reading_and_fast_forward_preserve_both_contacts() {
        let data =
            GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")).unwrap();
        let id = "you_are_late";
        let mut rng = ht_core::rng::Rng::new(1);
        let mut f = Fight::start("test", 20, 12, vec![id.into()], &mut rng);
        f.prepare_round(&mut rng);
        f.begin_enemy_turn();
        let play = f
            .play_recorded(Side::Enemy, data.enemy_cards[id].battle)
            .unwrap();
        let mut motion = Motion::default();
        motion.push(id, play, &data, |m| m.english());
        let mut fast = ButtonInput::default();
        fast.press(KeyCode::Space);
        let mut read = ButtonInput::default();
        read.press(KeyCode::F1);
        let mut clip = motion.clips.pop_front().unwrap();
        let mut normal = motion;
        normal.push(id, clip.play.clone(), &data, |m| m.english());
        let timing = Timing {
            speed_percent: 100,
            read_seconds: Some(1),
        };
        let ordinary = normal.clips.front_mut().unwrap();
        assert!(!ordinary.advance_clock(crate::enemy_card::DEAL, timing, None));
        assert!(!ordinary.advance_clock(0.99, timing, None));
        assert!(ordinary.reply.is_some());
        assert_eq!(ordinary.elapsed, 0.);
        assert_eq!(ordinary.frame().patience, 12);
        assert!(!ordinary.advance_clock(0.2, timing, None));
        assert!(ordinary.reply.is_none());
        let slow = Timing {
            speed_percent: 50,
            read_seconds: Some(5),
        };
        assert!(ordinary.advance_clock(CONTACT, slow, None));
        assert_eq!(ordinary.frame().patience, 12);
        assert!(ordinary.advance_clock(CONTACT, slow, None));
        assert_eq!(ordinary.frame().patience, 11);
        assert!(ordinary.advance_clock(SECOND * 2., slow, None));
        assert_eq!(ordinary.frame().patience, 10);

        assert!(!clip.advance_clock(10., timing, Some(&read)));
        assert!(clip.reply.is_some());
        assert_eq!(clip.frame().patience, 12);
        assert!(!clip.advance_clock(0.2, timing, Some(&fast)));
        assert!(clip.reply.is_none());
        assert_eq!(clip.elapsed, 0.);
        assert!(clip.advance_clock(CONTACT, timing, Some(&fast)));
        assert_eq!(clip.frame().patience, 11);
        assert!(clip.advance_clock(SECOND, timing, Some(&fast)));
        assert_eq!(clip.frame().patience, 10);
    }
}
