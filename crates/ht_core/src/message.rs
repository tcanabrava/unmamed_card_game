//! Serializable localization messages shared by rules, saves and front ends. No Bevy types.
use fluent::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use std::sync::OnceLock;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Message {
    Raw(String),
    Message {
        id: String,
        args: Vec<(String, Argument)>,
        fallback: Option<Box<Message>>,
    },
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Text(Message),
    Number(f64),
}
impl From<Message> for Argument {
    fn from(value: Message) -> Self {
        Self::Text(value)
    }
}
impl From<String> for Argument {
    fn from(value: String) -> Self {
        Self::Text(value.into())
    }
}
impl From<&str> for Argument {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}
impl From<&String> for Argument {
    fn from(value: &String) -> Self {
        Self::Text(value.as_str().into())
    }
}
macro_rules! numbers {($($ty:ty),*)=>{$(impl From<$ty> for Argument {fn from(v:$ty)->Self {Self::Number(v as f64)}})*};}
numbers!(i32, u32, usize, u64, f32, f64);
impl From<String> for Message {
    /// Plain text is never an id: use [`msg`] for catalog entries.
    fn from(value: String) -> Self {
        Self::Raw(value)
    }
}
impl From<&str> for Message {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}
impl From<&String> for Message {
    fn from(value: &String) -> Self {
        value.as_str().into()
    }
}
impl From<&Message> for Message {
    fn from(value: &Message) -> Self {
        value.clone()
    }
}

/// Shared by the forecast, campaign narration and Routes. A card's printed
/// power alone cannot describe blocks, overkill or the opponent's perk.
pub fn battle_effect(kind: ht_battle::CardKind, result: &ht_battle::Resolution) -> Message {
    use ht_battle::CardKind::*;
    if result.ignored {
        return msg("discourse-ignored");
    }
    let mut effect = match kind {
        CashIn | DoubleStrike | Attack => msg("discourse-hit")
            .arg("damage", result.damage)
            .arg("blocked", result.blocked),
        Expose => msg("discourse-expose").arg("power", result.weakened),
        Defense => msg("discourse-shield").arg("power", result.shield),
        PowerTrip => msg("discourse-growth").arg("power", result.growth),
        WebSearch => msg("discourse-search").arg("power", result.temporary),
    };
    if result.combo_gained > 0 {
        effect = msg("discourse-chain").arg("effect", effect).arg("bonus", result.combo_gained);
    }
    if kind != Defense && result.shield > 0 {
        effect = msg("discourse-bonus-shield").arg("effect", effect).arg("shield", result.shield);
    }
    if result.triggered == ht_battle::Passive::Surcharge {
        effect = msg("discourse-surcharge").arg("effect", effect);
    }
    if result.reply_bonus > 0 {
        effect = msg("discourse-first-hit")
            .arg("effect", effect)
            .arg("bonus", result.reply_bonus);
    }
    if result.triggered == ht_battle::Passive::Review && result.phase_shield == 0 {
        effect = msg("discourse-phase-appealed").arg("effect", effect);
    }
    if result.new_phase && result.phase_shield == 0 && result.triggered != ht_battle::Passive::Review {
        effect = msg("discourse-second-wind").arg("effect", effect);
    }
    for (key, n) in [
        ("discourse-healed", result.healed),
        ("discourse-stolen", result.stolen),
        ("discourse-phase", result.phase_shield),
        ("discourse-hangover", result.self_weak),
        ("discourse-silence", if kind == Defense { result.weakened } else { 0 }),
    ] {
        if n > 0 {
            effect = msg(key).arg("effect", effect).arg("n", n);
        }
    }
    effect
}

/// Short label on the fan and full rule for the focused card.
pub fn battle_twist(twist: ht_battle::Twist) -> Option<(Message, Message)> {
    use ht_battle::Twist;
    let key = match twist {
        Twist::None => return None,
        Twist::File => "file",
        Twist::Appeal => "appeal",
        Twist::Espresso => "espresso",
        Twist::Recover => "recover",
        Twist::Credit => "credit",
        Twist::Plagiarise => "plagiarise",
        Twist::Recruit => "recruit",
        Twist::Rally => "rally",
    };
    Some((msg(format!("twist-{key}")), msg(format!("twist-{key}-rule"))))
}

pub fn battle_passive(passive: ht_battle::Passive) -> Option<Message> {
    use ht_battle::Passive;
    Some(msg(match passive {
        Passive::None => return None,
        Passive::Impound => "battle-passive-impound",
        Passive::BrokenPromise => "battle-passive-promise",
        Passive::CreditTheft => "battle-passive-theft",
        Passive::Hangover => "battle-passive-hangover",
        Passive::Silence => "battle-passive-silence",
        Passive::TouristPrice => "battle-passive-tourist",
        Passive::SoundBite => "battle-passive-sound-bite",
        Passive::SpareChange => "battle-passive-spare-change",
        Passive::RepeatCustomer => "battle-passive-repeat-customer",
        Passive::LightFingers => "battle-passive-light-fingers",
        Passive::MatchedGiving => "battle-passive-matched-giving",
        Passive::FinePrint => "battle-passive-fine-print",
        Passive::Review => "battle-passive-review",
        Passive::Viva => "battle-passive-viva",
        Passive::Tenure => "battle-passive-tenure",
        Passive::Deposit => "battle-passive-deposit",
        Passive::RedTape => "battle-passive-red-tape",
        Passive::Overtime => "battle-passive-overtime",
        Passive::Surcharge => "battle-passive-surcharge",
        Passive::Foreclosure => "battle-passive-foreclosure",
        Passive::NotListening => "battle-passive-not-listening",
        Passive::FiveMinutes => "battle-passive-five-minutes",
    }))
}

/// What two enemies do for each other, seen from the one being aimed at.
pub fn battle_trick(fight: &ht_battle::Fight) -> Option<Message> {
    use ht_battle::Trick::*;
    let other = fight.partner.as_ref()?;
    Some(msg(match (fight.trick, other.trick) {
        (Shelter, _) => "battle-trick-shelter",
        (_, Shelter) => "battle-trick-sheltered",
        (Distraction, _) => "battle-trick-distraction",
        (_, Distraction) => "battle-trick-distracted",
        (Notes, _) => "battle-trick-notes",
        (_, Notes) => "battle-trick-noted",
        (None, None) => return Option::None,
    }))
}

/// Only show seasonal risks that can affect this deal.
pub fn battle_pressure(fight: &ht_battle::Fight, attacks: bool) -> Vec<Message> {
    let rules = fight.pressure;
    let mut hints: Vec<_> = battle_trick(fight).into_iter().collect();
    if rules.cold_every > 0 {
        let next = fight
            .round
            .saturating_add(rules.cold_every - fight.round % rules.cold_every);
        hints.push(msg("battle-winter-cold").arg("round", next));
    }
    if attacks && rules.deadline > 0 && fight.cards_left > 0 {
        hints.push(
            msg("battle-spring-deadline").arg("bonus", fight.deadline_bonus()),
        );
    }
    if rules.inherit_guard && fight.enemy_state.shield > 0 {
        hints.push(msg("battle-autumn-guard"));
    }
    if rules.viva_growth > 0 && fight.passive == ht_battle::Passive::Review {
        hints.push(msg("battle-autumn-viva").arg("growth", rules.viva_growth));
    }
    if let Some(second) = fight.second {
        let hp = fight.initial_resolve / 2;
        // The supervisor's own line already announces the Viva.
        if fight.passive != ht_battle::Passive::Review
            && let Some(rule) = battle_passive(second.passive)
        {
            hints.push(msg("battle-second-rule").arg("hp", hp).arg("rule", rule));
        }
        if second.heal > 0 {
            hints.push(msg("battle-second-heal").arg("hp", hp).arg("n", second.heal));
        }
    }
    hints
}

/// One line under the opponent's name. Only advertise a first-hit penalty
/// when the committed reply actually contains an attack.
pub fn battle_tactic(fight: &ht_battle::Fight, attacks: bool) -> Option<Message> {
    use ht_battle::Passive::*;
    let player = &fight.player_state;
    let bonus = fight.first_hit_bonus();
    let line = match fight.passive {
        Tenure if attacks && fight.required_attacks() > 0 => {
            let required = fight.required_attacks();
            if bonus == 0 {
                msg("battle-tenure-met")
            } else {
                msg("battle-tenure-due")
                    .arg("played", player.attack_cards)
                    .arg("need", required)
            }
        }
        Impound if attacks && bonus > 0 => msg("battle-second-offence"),
        Deposit if attacks && fight.rent_increase() > 0 => msg(if bonus > 0 {
            "battle-rent-due"
        } else {
            "battle-rent-disputed"
        }),
        BrokenPromise if attacks && bonus > 0 => msg("battle-promise-due"),
        Overtime if player.actions_used >= 3 && player.last_was_recover => {
            msg("battle-clocked-out")
        }
        _ => return battle_passive(fight.passive),
    };
    Some(line.arg("bonus", bonus))
}

pub fn msg(id: impl Into<String>) -> Message {
    Message::Message {
        id: id.into(),
        args: vec![],
        fallback: None,
    }
}
impl Message {
    pub fn arg(mut self, key: &str, value: impl Into<Argument>) -> Self {
        if let Self::Message { args, .. } = &mut self {
            args.push((key.into(), value.into()));
        }
        self
    }
    pub fn fallback(mut self, value: impl Into<Message>) -> Self {
        if let Self::Message { fallback, .. } = &mut self {
            *fallback = Some(Box::new(value.into()));
        }
        self
    }
}
/// Text authored in the data files. English comes from the data itself (the
/// fallback); a translation overrides it with a `<kind>-<id>-<field>` entry.
pub fn content(kind: &str, id: &str, field: &str, fallback: impl Into<Message>) -> Message {
    msg(format!("{kind}-{}-{field}", id.replace('_', "-"))).fallback(fallback)
}
pub fn text_list(parts: impl IntoIterator<Item = Message>) -> Message {
    parts
        .into_iter()
        .reduce(|head, tail| msg("list-pair").arg("head", head).arg("tail", tail))
        .unwrap_or_else(|| msg("effect-none"))
}

/// Joins whole sentences, which bring their own full stops.
pub fn sentences(parts: impl IntoIterator<Item = Message>) -> Message {
    parts
        .into_iter()
        .reduce(|head, tail| msg("sentence-pair").arg("head", head).arg("tail", tail))
        .unwrap_or_default()
}

impl Default for Message {
    fn default() -> Self {
        Self::Raw(String::new())
    }
}
impl Message {
    pub fn english(&self) -> String {
        match self {
            Self::Raw(s) => s.clone(),
            Self::Message { id, args, fallback } => {
                let bundle = english_bundle();
                let mut values = FluentArgs::new();
                for (key, value) in args {
                    values.set(
                        key.clone(),
                        match value {
                            Argument::Number(n) => FluentValue::from(*n),
                            Argument::Text(s) => FluentValue::from(s.english()),
                        },
                    );
                }
                if let Some(pattern) = bundle.get_message(id).and_then(|m| m.value()) {
                    let mut errors = vec![];
                    
                    bundle
                        .format_pattern(pattern, Some(&values), &mut errors)
                        .into_owned()
                } else {
                    fallback
                        .as_ref()
                        .map_or_else(|| format!("⟦{id}⟧"), |s| s.english())
                }
            }
        }
    }
    pub fn starts_with(&self, s: &str) -> bool {
        self.english().starts_with(s)
    }
    pub fn contains(&self, s: &str) -> bool {
        self.english().contains(s)
    }
}
impl std::fmt::Display for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.english())
    }
}
impl std::error::Error for Message {}
impl PartialEq<&str> for Message {
    fn eq(&self, s: &&str) -> bool {
        self.english() == *s
    }
}
impl From<Message> for String {
    fn from(m: Message) -> Self {
        m.english()
    }
}
impl From<&Message> for Argument {
    fn from(m: &Message) -> Self {
        Self::Text(m.clone())
    }
}
macro_rules! refs {($($ty:ty),*)=>{$(impl From<&$ty> for Argument {fn from(v:&$ty)->Self {Self::Number(*v as f64)}})*};}
refs!(i32, u32, usize, u64, f32, f64);
pub fn signed(value: impl std::borrow::Borrow<i32>) -> Message {
    let value = *value.borrow();
    msg("signed-number")
        .arg("sign", if value < 0 { "minus" } else { "plus" })
        .arg("value", value.unsigned_abs())
}
fn english_bundle() -> &'static FluentBundle<FluentResource> {
    static ENGLISH: OnceLock<FluentBundle<FluentResource>> = OnceLock::new();
    ENGLISH.get_or_init(|| {
        let mut bundle = FluentBundle::new_concurrent(vec!["en-US".parse().unwrap()]);
        bundle.set_use_isolating(false);
        for source in [
            include_str!("../../../assets/locales/en-US/ui.ftl"),
            include_str!("../../../assets/locales/en-US/dialogue.ftl"),
            include_str!("../../../assets/locales/en-US/core.ftl"),
        ] {
            bundle
                .add_resource(
                    FluentResource::try_new(source.to_owned())
                        .expect("valid English Fluent resource"),
                )
                .expect("unique Fluent message IDs");
        }
        bundle
    })
}

impl From<&&str> for Argument {
    fn from(s: &&str) -> Self {
        Self::Text((*s).into())
    }
}
impl PartialEq<str> for Message {
    fn eq(&self, s: &str) -> bool {
        self.english() == s
    }
}
impl PartialEq<String> for Message {
    fn eq(&self, s: &String) -> bool {
        self.english() == *s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_catalog_loads_and_formats_arguments() {
        // Bevy's bundles register no Fluent functions, so the catalog must not call any.
        for source in ["ui", "dialogue", "core"] {
            let path = format!("{}/../../assets/locales/en-US/{source}.ftl", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains("NUMBER(") && !text.contains("DATETIME("), "{source}.ftl");
        }
        assert_eq!(msg("map-tooltip-unexplored"), "Unexplored stop");
        assert_eq!(signed(-3).english(), msg("signed-number").arg("sign", "minus").arg("value", 3).english());
        assert_eq!(msg("no-such-id").fallback("plain").english(), "plain");
        assert_eq!(Message::from("@map-tooltip-unexplored"), "@map-tooltip-unexplored");
    }
}

#[cfg(test)]
mod narration_tests {
    use super::*;
    use std::sync::Arc;
    fn assert_formats(message: &Message) {
        let Message::Message { id, args, fallback } = message else {
            return;
        };
        let mut values = FluentArgs::new();
        for (key, value) in args {
            values.set(
                key.clone(),
                match value {
                    Argument::Number(n) => FluentValue::from(*n),
                    Argument::Text(text) => {
                        assert_formats(text);
                        FluentValue::from(text.english())
                    }
                },
            );
        }
        let bundle = english_bundle();
        if let Some(pattern) = bundle.get_message(id).and_then(|m| m.value()) {
            let mut errors = vec![];
            let _ = bundle.format_pattern(pattern, Some(&values), &mut errors);
            assert!(errors.is_empty(), "{id}: {errors:?}; args: {args:?}");
        } else {
            let fallback = fallback
                .as_ref()
                .unwrap_or_else(|| panic!("Missing Fluent id: {id}"));
            assert_formats(fallback);
        }
    }
    #[test]
    fn campaign_narration_and_dice_supply_every_required_fluent_argument() {
        let data = Arc::new(
            crate::data::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap(),
        );
        for nationality in crate::game::Nationality::ALL {
            for seed in 0..8 {
                let mut game =
                    crate::game::Game::new_campaign(data.clone(), seed, nationality).unwrap();
                let mut bot = crate::rng::Rng::new(seed + 1234);
                for _ in 0..400 {
                    for message in game.drain_messages() {
                        assert_formats(&message);
                    }
                    if let Some(roll) = &game.dice_roll {
                        assert_formats(&roll.explanation);
                    }
                    if !crate::bot::smart_step(&mut game, &mut bot) {
                        break;
                    }
                }
            }
        }
    }
}
