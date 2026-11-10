//! The rules: a state machine driven by player actions.
//!
//! The front-end (terminal now, Bevy later) looks at `game.phase`, shows the
//! right choices, and calls one action method. Each action returns
//! `Err(reason)` if it isn't allowed right now, and otherwise advances the
//! game until it needs the player again. Narration is collected in a log that
//! the front-end drains with `drain_log()`.

use crate::data::*;
use crate::rng::Rng;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Student {
    pub money: i32,
    pub grades: i32,
    pub social: i32,
    pub ects: i32,
    /// Index into `config.housing`.
    pub housing: usize,
    /// Node where the student lives (where they can rest), if anywhere.
    pub home: Option<String>,
    pub rent: i32,
    pub depressed: bool,
    pub depressed_rounds: u32,
    /// Added to the next bus roll.
    pub bus_bonus: i32,
}

/// A draw pile with a discard pile that is reshuffled in when it runs out.
#[derive(Debug, Clone, Default)]
pub struct Pile {
    pub draw: Vec<String>,
    pub discard: Vec<String>,
}

impl Pile {
    fn new(mut cards: Vec<String>, rng: &mut Rng) -> Self {
        rng.shuffle(&mut cards);
        Pile { draw: cards, discard: Vec::new() }
    }

    fn draw(&mut self, rng: &mut Rng) -> Option<String> {
        if self.draw.is_empty() {
            std::mem::swap(&mut self.draw, &mut self.discard);
            rng.shuffle(&mut self.draw);
        }
        self.draw.pop()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Something was waiting on the node the student arrived at.
    Arrival,
    /// The student chose a node action that is a fight.
    NodeAction,
    /// The police caught the student during the System's turn.
    SystemTurn,
}

#[derive(Debug, Clone)]
pub enum Source {
    NodeEnemy(String),
    Police,
    /// From a node action; carries the action's `on_win` effects.
    Action(Vec<Effect>),
}

#[derive(Debug, Clone)]
pub struct RollInfo {
    pub card: String,
    pub roll: u32,
    pub modifiers: i32,
    pub counter: bool,
    pub system_modifier: Option<String>,
    pub total: i32,
    pub difficulty: i32,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct Encounter {
    pub enemy: String,
    pub resolve: i32,
    pub patience: i32,
    /// The enemy card that will hit the student unless blocked.
    pub intent: String,
    deck: Vec<String>,
    next: usize,
    pub context: Context,
    pub source: Source,
    pub last_roll: Option<RollInfo>,
}

#[derive(Debug, Clone)]
pub struct Exam {
    pub resolve: i32,
    pub patience: i32,
    pub question: String,
    pub options: Vec<String>,
    correct: usize,
    asked: Vec<usize>,
}

#[derive(Debug, Clone)]
pub enum Phase {
    /// Start of the turn: play help/bus cards, then roll the bus.
    Bus,
    /// Pick a destination up to `steps` away.
    Move { steps: u32 },
    /// Pick a node option.
    Node,
    Encounter(Encounter),
    /// Map cleared: choose one of these cards.
    Draft { choices: Vec<String> },
    FinalExam(Exam),
    GameOver { cause: EndingCause, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOptionKind {
    Action(usize),
    Rest,
    Exit,
    Leave,
}

#[derive(Debug, Clone)]
pub struct NodeOption {
    pub label: String,
    pub kind: NodeOptionKind,
    pub available: bool,
}

#[derive(Debug, Clone)]
pub struct ActiveLaw {
    pub law: String,
    pub expires: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EncounterResult {
    Won,
    Lost,
    Fled,
}

pub type ActionResult = Result<(), String>;

#[derive(Debug, Clone)]
pub struct Game {
    pub data: Arc<GameData>,
    pub seed: u64,
    rng: Rng,
    pub round: u32,
    pub map_index: usize,
    pub position: String,
    pub previous: String,
    pub student: Student,
    pub hand: Vec<String>,
    pub deck: Pile,
    /// node id -> enemy id
    pub node_enemies: BTreeMap<String, String>,
    pub police: String,
    /// Rounds left before the Police move again.
    pub police_cooldown: u32,
    pub politician: String,
    /// node id -> law
    pub laws: BTreeMap<String, ActiveLaw>,
    system_events: Pile,
    system_modifiers: Pile,
    pub system_hand: Vec<String>,
    pub memories: Vec<Memory>,
    pub phase: Phase,
    log: Vec<String>,
    pending_end: Option<EndingCause>,
}

impl Game {
    pub fn new(data: Arc<GameData>, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let cfg = &data.config;
        let housing = data.housing_index(&cfg.start_housing).expect("validated on load");
        let ids_of = |kind: SystemKind| -> Vec<String> {
            data.system_cards.values().filter(|c| c.kind == kind).map(|c| c.id.clone()).collect()
        };
        let deck = Pile::new(cfg.starting_deck.clone(), &mut rng);
        let system_events = Pile::new(ids_of(SystemKind::Event), &mut rng);
        let system_modifiers = Pile::new(ids_of(SystemKind::Modifier), &mut rng);

        let mut game = Game {
            seed,
            rng,
            round: 0,
            map_index: 0,
            position: String::new(),
            previous: String::new(),
            student: Student {
                money: cfg.start_money,
                grades: cfg.start_grades,
                social: cfg.start_social,
                ects: 0,
                housing,
                home: None,
                rent: cfg.housing[housing].rent,
                depressed: false,
                depressed_rounds: 0,
                bus_bonus: 0,
            },
            hand: Vec::new(),
            deck,
            node_enemies: BTreeMap::new(),
            police: String::new(),
            police_cooldown: 0,
            politician: String::new(),
            laws: BTreeMap::new(),
            system_events,
            system_modifiers,
            system_hand: Vec::new(),
            memories: Vec::new(),
            phase: Phase::Bus,
            log: Vec::new(),
            pending_end: None,
            data,
        };
        game.load_map(0);
        for _ in 0..game.data.config.hand_start {
            game.draw_card();
        }
        let arrival = game.data.config.final_exam.arrival.clone();
        game.remember(arrival);
        game.start_round();
        game.settle();
        game
    }

    // ------------------------------------------------------------ queries --

    pub fn drain_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    pub fn map(&self) -> &Map {
        &self.data.maps[self.map_index]
    }

    pub fn node_name(&self, id: &str) -> String {
        self.map().node(id).map(|n| n.name.clone()).unwrap_or_else(|| id.to_string())
    }

    pub fn season(&self) -> &Season {
        let len = self.data.config.season_length;
        let i = (self.round.max(1) - 1) / len;
        &self.data.seasons[(i as usize).min(self.data.seasons.len() - 1)]
    }

    pub fn housing(&self) -> &HousingTier {
        &self.data.config.housing[self.student.housing]
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::GameOver { .. })
    }

    pub fn objective_met(&self) -> bool {
        let s = &self.student;
        self.map().objective.iter().all(|o| match o {
            Objective::Ects { at_least } => s.ects >= *at_least,
            Objective::Grades { at_least } => s.grades >= *at_least,
            Objective::Money { at_least } => s.money >= *at_least,
            Objective::Housing { at_least } => {
                self.data.housing_index(at_least).is_some_and(|i| s.housing >= i)
            }
        })
    }

    pub fn objective_text(&self) -> String {
        let parts: Vec<String> = self
            .map()
            .objective
            .iter()
            .map(|o| match o {
                Objective::Ects { at_least } => format!("{at_least} ECTS"),
                Objective::Grades { at_least } => format!("grades {at_least}+"),
                Objective::Money { at_least } => format!("€{at_least}"),
                Objective::Housing { at_least } => {
                    let name = self
                        .data
                        .housing_index(at_least)
                        .map(|i| self.data.config.housing[i].name.clone())
                        .unwrap_or_default();
                    format!("housing: {name} or better")
                }
            })
            .collect();
        format!("{}, then go to {}", parts.join(" + "), self.node_name(&self.map().exit))
    }

    /// Nodes the student can travel to in the current `Move` phase.
    pub fn destinations(&self) -> Vec<(String, u32)> {
        let Phase::Move { steps } = self.phase else { return Vec::new() };
        let mut v: Vec<(String, u32)> = self
            .map()
            .distances(&self.position)
            .into_iter()
            .filter(|(_, d)| *d <= steps)
            .collect();
        v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    pub fn scaled_cost(&self, cost: i32) -> i32 {
        (cost as f32 * self.season().cost_multiplier).round() as i32
    }

    pub fn node_options(&self) -> Vec<NodeOption> {
        let mut v = Vec::new();
        let Some(node) = self.map().node(&self.position) else { return v };
        let blocked = self
            .laws
            .get(&self.position)
            .is_some_and(|l| self.data.laws[&l.law].blocks);
        if !blocked {
            for (i, a) in self.data.node_types[&node.kind].actions.iter().enumerate() {
                let cost = self.scaled_cost(a.cost);
                let label = if cost > 0 { format!("{} (€{cost})", a.label) } else { a.label.clone() };
                v.push(NodeOption {
                    label,
                    kind: NodeOptionKind::Action(i),
                    available: self.student.money >= cost,
                });
            }
        }
        if self.student.home.as_deref() == Some(self.position.as_str()) {
            v.push(NodeOption { label: "Rest at home".into(), kind: NodeOptionKind::Rest, available: true });
        }
        if self.position == self.map().exit {
            let met = self.objective_met();
            let label = if met {
                "Leave for the next chapter".to_string()
            } else {
                format!("Leave for the next chapter (needs {})", self.objective_text())
            };
            v.push(NodeOption { label, kind: NodeOptionKind::Exit, available: met });
        }
        v.push(NodeOption { label: "Do nothing".into(), kind: NodeOptionKind::Leave, available: true });
        v
    }

    /// Short one-line description of a card for UIs.
    pub fn card_label(&self, id: &str) -> String {
        let Some(c) = self.data.cards.get(id) else { return id.to_string() };
        match c.kind {
            CardKind::Action => format!("{} [d20 ≥ {}]", c.name, c.difficulty),
            CardKind::Help => format!("{} [help]", c.name),
            CardKind::Modifier => {
                let mut parts = Vec::new();
                if c.roll_bonus != 0 {
                    parts.push(format!("roll {:+}", c.roll_bonus));
                }
                if c.bus_bonus != 0 {
                    parts.push(format!("bus {:+}", c.bus_bonus));
                }
                format!("{} [{}]", c.name, parts.join(", "))
            }
        }
    }

    pub fn status(&self) -> String {
        let s = &self.student;
        let home = s.home.as_deref().map(|h| format!(" @ {}", self.node_name(h))).unwrap_or_default();
        format!(
            "Round {}/{} · {} · €{} · Grades {}/20 · Social {}/10 · ECTS {} · {}{}{}",
            self.round,
            self.data.config.deadline_rounds,
            self.season().name,
            s.money,
            s.grades,
            s.social,
            s.ects,
            self.housing().name,
            home,
            if s.depressed { " · DEPRESSED" } else { "" },
        )
    }

    // ------------------------------------------------------------ actions --

    /// Bus phase: play a help card or a bus modifier.
    pub fn play_card(&mut self, hand_index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err("You can only play cards like this before rolling the bus.".into());
        }
        let id = self.hand.get(hand_index).ok_or("No such card.")?.clone();
        let data = Arc::clone(&self.data);
        let card = &data.cards[&id];
        match card.kind {
            CardKind::Help => {
                self.discard_from_hand(&[hand_index]);
                let good = card.good.as_ref().expect("validated");
                self.say(format!("You play “{}”. {}", card.name, good.text));
                self.apply_effects(&good.effects, None);
            }
            CardKind::Modifier if card.bus_bonus != 0 => {
                self.discard_from_hand(&[hand_index]);
                self.student.bus_bonus += card.bus_bonus;
                self.say(format!("You play “{}”: bus {:+}.", card.name, card.bus_bonus));
            }
            _ => return Err(format!("“{}” can only be played in an encounter.", card.name)),
        }
        self.settle();
        Ok(())
    }

    pub fn roll_bus(&mut self) -> ActionResult {
        if !matches!(self.phase, Phase::Bus) {
            return Err("Not the time to roll the bus.".into());
        }
        let roll = self.rng.die(6) as i32;
        let season_mod = self.season().bus_modifier;
        let mut steps = roll + season_mod + self.student.bus_bonus;
        let mut msg = format!("Bus: rolled {roll}");
        if season_mod != 0 {
            msg += &format!(", season {season_mod:+}");
        }
        if self.student.bus_bonus != 0 {
            msg += &format!(", bonus {:+}", self.student.bus_bonus);
        }
        if self.student.depressed {
            steps = (steps + 1) / 2;
            msg += ", halved (depressed)";
        }
        let steps = steps.max(0) as u32;
        self.student.bus_bonus = 0;
        self.say(format!("{msg} → you can travel {steps} stop(s)."));
        self.phase = Phase::Move { steps };
        Ok(())
    }

    pub fn travel(&mut self, node: &str) -> ActionResult {
        if !self.destinations().iter().any(|(n, _)| n == node) {
            return Err(format!("You can't reach '{node}' from here."));
        }
        self.previous = std::mem::replace(&mut self.position, node.to_string());
        self.arrive();
        self.settle();
        Ok(())
    }

    pub fn choose_option(&mut self, index: usize) -> ActionResult {
        if !matches!(self.phase, Phase::Node) {
            return Err("There is nothing to choose right now.".into());
        }
        let opt = self.node_options().into_iter().nth(index).ok_or("No such option.")?;
        if !opt.available {
            return Err("You can't do that right now.".into());
        }
        match opt.kind {
            NodeOptionKind::Action(i) => {
                let data = Arc::clone(&self.data);
                let kind = &self.map().node(&self.position).expect("current node").kind;
                let action = &data.node_types[kind].actions[i];
                self.say(format!("▶ {}", action.label));
                let cost = self.scaled_cost(action.cost);
                if cost > 0 {
                    self.apply_effects(&[Effect::Money { amount: -cost }], None);
                }
                if let Some(t) = &action.text {
                    self.say(t.clone());
                }
                if let Some(enemy) = &action.encounter {
                    if self.pending_end.is_none() {
                        self.start_encounter(enemy, Context::NodeAction, Source::Action(action.on_win.clone()));
                    }
                } else {
                    self.apply_effects(&action.effects, None);
                    self.system_turn();
                }
            }
            NodeOptionKind::Rest => {
                self.say("You rest.".to_string());
                let cfg = &self.data.config;
                let (draw, social) = (cfg.rest_draw, cfg.rest_social);
                self.apply_effects(&[Effect::Draw { amount: draw }, Effect::Social { amount: social }], None);
                self.system_turn();
            }
            NodeOptionKind::Exit => {
                let mut pool: Vec<String> = self.data.cards.keys().cloned().collect();
                self.rng.shuffle(&mut pool);
                pool.truncate(self.data.config.draft_choices);
                self.say("Chapter cleared! Choose a card to take with you.".to_string());
                self.phase = Phase::Draft { choices: pool };
            }
            NodeOptionKind::Leave => self.system_turn(),
        }
        self.settle();
        Ok(())
    }

    /// Encounter: play an action or help card, plus roll modifiers.
    pub fn encounter_play(&mut self, card_index: usize, modifiers: &[usize]) -> ActionResult {
        let Phase::Encounter(enc) = &self.phase else { return Err("You are not in an encounter.".into()) };
        let data = Arc::clone(&self.data);
        let cfg = &data.config;

        let mut used: Vec<usize> = modifiers.to_vec();
        used.push(card_index);
        used.sort_unstable();
        used.dedup();
        if used.len() != modifiers.len() + 1 || used.iter().any(|i| *i >= self.hand.len()) {
            return Err("Invalid card choice.".into());
        }
        if modifiers.len() > cfg.max_modifiers {
            return Err(format!("You can use at most {} modifiers.", cfg.max_modifiers));
        }
        let card = &data.cards[&self.hand[card_index]];
        if card.kind == CardKind::Modifier {
            return Err("Pick an action or help card first; modifiers go with it.".into());
        }
        let mut bonus = 0;
        for &m in modifiers {
            let c = &data.cards[&self.hand[m]];
            if c.kind != CardKind::Modifier || c.roll_bonus == 0 {
                return Err(format!("“{}” isn't a roll modifier.", c.name));
            }
            bonus += c.roll_bonus;
        }
        if card.kind == CardKind::Help && !modifiers.is_empty() {
            return Err("Help cards don't roll, so modifiers would be wasted.".into());
        }
        let counter = card.counters.contains(&enc.intent);

        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else { unreachable!() };
        self.discard_from_hand(&used);
        self.say(format!("You play “{}”.", card.name));

        let success = match card.kind {
            CardKind::Help => true,
            _ => {
                let roll = self.rng.die(20);
                let mut total = roll as i32 + bonus + if counter { cfg.counter_bonus } else { 0 };
                let mut success = roll == 20 || (roll != 1 && total >= card.difficulty);
                // The System spoils the roll with the smallest modifier that is enough.
                let mut system_modifier = None;
                if success && roll != 20 {
                    let best = self
                        .system_hand
                        .iter()
                        .enumerate()
                        .filter(|(_, id)| total + data.system_cards[*id].amount < card.difficulty)
                        .max_by_key(|(_, id)| data.system_cards[*id].amount)
                        .map(|(i, _)| i);
                    if let Some(i) = best {
                        let id = self.system_hand.remove(i);
                        let sc = &data.system_cards[&id];
                        total += sc.amount;
                        success = false;
                        self.say(format!("The System plays “{}” ({:+}): {}", sc.name, sc.amount, sc.text));
                        self.system_modifiers.discard.push(id.clone());
                        system_modifier = Some(id);
                    }
                }
                let mut msg = format!("d20: {roll}");
                if bonus != 0 {
                    msg += &format!(" {bonus:+} modifiers");
                }
                if counter {
                    msg += &format!(" {:+} counter", cfg.counter_bonus);
                }
                if let Some(id) = &system_modifier {
                    msg += &format!(" {:+} System", data.system_cards[id].amount);
                }
                msg += &format!(" = {total} vs {} → {}", card.difficulty, if success { "SUCCESS" } else { "FAIL" });
                if roll == 20 {
                    msg += " (natural 20!)";
                } else if roll == 1 {
                    msg += " (natural 1)";
                }
                self.say(msg);
                enc.last_roll = Some(RollInfo {
                    card: card.id.clone(),
                    roll,
                    modifiers: bonus,
                    counter,
                    system_modifier,
                    total,
                    difficulty: card.difficulty,
                    success,
                });
                success
            }
        };

        let outcome = if success { card.good.as_ref() } else { card.bad.as_ref() }.expect("validated");
        self.say(outcome.text.clone());
        self.apply_effects(&outcome.effects, Some(&mut enc));
        if success {
            self.say(format!("You block “{}”.", data.enemy_cards[&enc.intent].name));
        } else {
            self.intent_hits(&mut enc);
        }
        self.after_exchange(enc);
        self.settle();
        Ok(())
    }

    /// Encounter: take the hit without playing anything.
    pub fn encounter_pass(&mut self) -> ActionResult {
        let Phase::Encounter(_) = &self.phase else { return Err("You are not in an encounter.".into()) };
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else { unreachable!() };
        self.say("You say nothing.".to_string());
        enc.last_roll = None;
        self.intent_hits(&mut enc);
        self.after_exchange(enc);
        self.settle();
        Ok(())
    }

    /// Encounter: take the hit and run back to the previous node.
    pub fn encounter_flee(&mut self) -> ActionResult {
        let Phase::Encounter(_) = &self.phase else { return Err("You are not in an encounter.".into()) };
        let Phase::Encounter(mut enc) = std::mem::replace(&mut self.phase, Phase::Node) else { unreachable!() };
        self.intent_hits(&mut enc);
        self.end_encounter(enc, EncounterResult::Fled);
        self.settle();
        Ok(())
    }

    pub fn choose_draft(&mut self, index: usize) -> ActionResult {
        let Phase::Draft { choices } = &self.phase else { return Err("Nothing to choose.".into()) };
        let id = choices.get(index).ok_or("No such card.")?.clone();
        self.add_card(&id);
        self.map_index += 1;
        if self.map_index >= self.data.maps.len() {
            self.start_exam();
        } else {
            self.load_map(self.map_index);
            let map = self.map();
            let msg = format!("══ {} ══\n{}\nGoal: {}", map.name, map.intro, self.objective_text());
            self.say(msg);
            self.system_turn();
        }
        self.settle();
        Ok(())
    }

    pub fn exam_answer(&mut self, index: usize) -> ActionResult {
        let Phase::FinalExam(exam) = &self.phase else { return Err("There is no exam right now.".into()) };
        if index >= exam.options.len() {
            return Err("No such answer.".into());
        }
        let Phase::FinalExam(mut exam) = std::mem::replace(&mut self.phase, Phase::Node) else { unreachable!() };
        let cfg = &self.data.config.final_exam;
        if index == exam.correct {
            let roll = self.rng.die(20) as i32;
            let bonus = self.student.grades - 10;
            let total = roll + bonus;
            let ok = roll == 20 || (roll != 1 && total >= cfg.target);
            self.say(format!(
                "Correct. Now say it convincingly — d20: {roll} {bonus:+} grades = {total} vs {} → {}",
                cfg.target,
                if ok { "the Jury nods" } else { "the Jury frowns" }
            ));
            if ok {
                exam.resolve -= 1;
            }
        } else {
            self.say(format!(
                "That never happened. The Jury looks at each other. (It was: “{}”)",
                exam.options[exam.correct]
            ));
        }
        exam.patience -= 1;
        if exam.resolve <= 0 {
            self.set_end(EndingCause::Graduated);
        } else if exam.patience <= 0 {
            self.set_end(EndingCause::FailedExam);
        } else {
            self.next_question(&mut exam);
            self.phase = Phase::FinalExam(exam);
        }
        self.settle();
        Ok(())
    }

    // ---------------------------------------------------------- internals --

    fn say(&mut self, s: String) {
        self.log.push(s);
    }

    fn set_end(&mut self, cause: EndingCause) {
        if self.pending_end.is_none() {
            self.pending_end = Some(cause);
        }
    }

    /// Turns a pending game-over into the `GameOver` phase. Every public
    /// action ends with this, so effects can end the game from anywhere.
    fn settle(&mut self) {
        let Some(cause) = self.pending_end else { return };
        if self.is_over() {
            return;
        }
        let pool: Vec<&Ending> = self.data.endings.iter().filter(|e| e.cause == cause).collect();
        let text = self.rng.pick(&pool).map(|e| e.text.clone()).unwrap_or_default();
        self.phase = Phase::GameOver { cause, text };
    }

    fn remember(&mut self, m: Memory) {
        if !self.memories.iter().any(|x| x.question == m.question) {
            self.memories.push(m);
        }
    }

    fn draw_card(&mut self) -> bool {
        if self.hand.len() >= self.data.config.hand_max {
            return false;
        }
        match self.deck.draw(&mut self.rng) {
            Some(c) => {
                self.hand.push(c);
                true
            }
            None => false,
        }
    }

    fn add_card(&mut self, id: &str) {
        let name = self.data.cards[id].name.clone();
        if self.hand.len() < self.data.config.hand_max {
            self.hand.push(id.to_string());
            self.say(format!("New card: “{name}” (in your hand)."));
        } else {
            self.deck.discard.push(id.to_string());
            self.say(format!("New card: “{name}” (hand full, shuffled into your deck)."));
        }
    }

    fn discard_from_hand(&mut self, indices: &[usize]) {
        let mut idx = indices.to_vec();
        idx.sort_unstable_by(|a, b| b.cmp(a));
        for i in idx {
            let c = self.hand.remove(i);
            self.deck.discard.push(c);
        }
    }

    fn find_home(&self, tier: usize, from: &str) -> Option<String> {
        let kind = self.data.config.housing[tier].home_node_type.as_ref()?;
        let map = self.map();
        let dist = map.distances(from);
        map.nodes
            .iter()
            .filter(|n| &n.kind == kind)
            .filter_map(|n| dist.get(&n.id).map(|d| (*d, n.id.clone())))
            .min()
            .map(|(_, id)| id)
    }

    fn load_map(&mut self, index: usize) {
        self.map_index = index;
        let map = &self.data.maps[index];
        self.position = map.start.clone();
        self.previous = map.start.clone();
        self.police = map.police_start.clone();
        self.politician = map.politician_start.clone();
        self.node_enemies = map
            .nodes
            .iter()
            .filter_map(|n| n.enemy.clone().map(|e| (n.id.clone(), e)))
            .collect();
        self.laws.clear();
        let home_ok = self.student.home.as_ref().is_some_and(|h| map.node(h).is_some());
        if !home_ok {
            let start = map.start.clone();
            self.student.home = self.find_home(self.student.housing, &start);
        }
    }

    fn evict(&mut self) {
        if self.student.housing == 0 {
            self.say("You have nothing left to lose. Literally.".to_string());
            self.set_end(EndingCause::Broke);
            return;
        }
        let old = self.housing().name.clone();
        self.student.housing -= 1;
        self.student.rent = self.housing().rent;
        let pos = self.position.clone();
        self.student.home = self.find_home(self.student.housing, &pos);
        let new = self.housing().name.clone();
        self.say(format!("EVICTED. You lose your {old}. New home: {new}."));
        let m = self.data.config.final_exam.eviction.clone();
        self.remember(m);
    }

    fn apply_effects(&mut self, effects: &[Effect], mut enc: Option<&mut Encounter>) {
        for e in effects {
            self.apply_effect(e, enc.as_deref_mut());
        }
    }

    fn apply_effect(&mut self, effect: &Effect, enc: Option<&mut Encounter>) {
        let cfg = &self.data.config;
        let s = &mut self.student;
        match effect {
            Effect::Money { amount } => {
                s.money += amount;
                let m = s.money;
                if *amount != 0 {
                    self.say(format!("  Money {amount:+} → €{}", m.max(0)));
                }
                if *amount < 0 && m <= 0 {
                    self.student.money = 0;
                    self.evict();
                }
            }
            Effect::Grades { amount } => {
                s.grades = (s.grades + amount).clamp(0, 20);
                let g = s.grades;
                let expel = cfg.expel_grades;
                self.say(format!("  Grades {amount:+} → {g}/20"));
                if g <= expel {
                    self.set_end(EndingCause::Expelled);
                }
            }
            Effect::Social { amount } => {
                s.social = (s.social + amount).clamp(0, 10);
                let v = s.social;
                let newly = v == 0 && !s.depressed;
                if newly {
                    s.depressed = true;
                }
                self.say(format!("  Social {amount:+} → {v}/10"));
                if newly {
                    self.say("  You are DEPRESSED. Everything takes longer.".to_string());
                }
            }
            Effect::Ects { amount } => {
                s.ects = (s.ects + amount).max(0);
                let v = s.ects;
                self.say(format!("  ECTS {amount:+} → {v}"));
            }
            Effect::Resolve { amount } => {
                if let Some(enc) = enc {
                    enc.resolve += amount;
                    let name = self.data.enemies[&enc.enemy].name.clone();
                    let r = enc.resolve.max(0);
                    self.say(format!("  {name}'s resolve {amount:+} → {r}"));
                }
            }
            Effect::Draw { amount } => {
                let mut n = 0;
                for _ in 0..*amount {
                    if self.draw_card() {
                        n += 1;
                    }
                }
                if n > 0 {
                    self.say(format!("  Drew {n} card(s)."));
                }
            }
            Effect::Bus { amount } => {
                s.bus_bonus += amount;
                self.say(format!("  Next bus roll {amount:+}"));
            }
            Effect::Rent { amount } => {
                if s.rent > 0 {
                    s.rent = (s.rent + amount).max(0);
                    let r = s.rent;
                    self.say(format!("  Rent {amount:+} → €{r}"));
                }
            }
            Effect::SetHousing { tier, rent } => {
                let idx = self.data.housing_index(tier).expect("validated");
                if idx <= s.housing {
                    self.say("  You already have something at least as good.".to_string());
                } else {
                    s.housing = idx;
                    s.rent = rent.unwrap_or(cfg.housing[idx].rent);
                    s.home = Some(self.position.clone());
                    let msg = format!(
                        "  New home: {} at {} (rent €{}).",
                        cfg.housing[idx].name,
                        self.node_name(&self.position),
                        self.student.rent
                    );
                    self.say(msg);
                }
            }
            Effect::SpawnEnemy { enemy, node } => {
                let target = match node {
                    Some(n) if self.map().node(n).is_some() => Some(n.clone()),
                    Some(_) => None,
                    None => {
                        let free: Vec<String> = self
                            .map()
                            .nodes
                            .iter()
                            .map(|n| n.id.clone())
                            .filter(|id| *id != self.position && !self.node_enemies.contains_key(id))
                            .collect();
                        self.rng.pick(&free).cloned()
                    }
                };
                if let Some(n) = target {
                    let msg = format!("  {} appears at {}.", self.data.enemies[enemy].name, self.node_name(&n));
                    self.node_enemies.insert(n, enemy.clone());
                    self.say(msg);
                }
            }
            Effect::MoveTo { node } => {
                if self.map().node(node).is_some() {
                    self.previous = std::mem::replace(&mut self.position, node.clone());
                    let msg = format!("  You end up at {}.", self.node_name(node));
                    self.say(msg);
                }
            }
            Effect::Raid => {
                if self.housing().raidable {
                    self.say("  Police raid on your squat!".to_string());
                    self.evict();
                }
            }
        }
    }

    fn start_round(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        self.round += 1;
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        if self.round > cfg.deadline_rounds {
            self.say("You ran out of time.".to_string());
            self.set_end(EndingCause::GaveUp);
            return;
        }
        let season = self.season().clone();
        if self.round == 1 || (self.round - 1).is_multiple_of(cfg.season_length) {
            self.say(format!("════ {} ════\n{}", season.name, season.text));
            if self.round == 1 {
                let map = self.map();
                let msg = format!("══ {} ══\n{}\nGoal: {}", map.name, map.intro, self.objective_text());
                self.say(msg);
            }
        }
        self.say(format!("── Round {} ──", self.round));

        let tier = self.housing().clone();
        if self.round > 1 && !tier.no_draw {
            self.draw_card();
        }
        if self.round.is_multiple_of(cfg.rent_interval) && self.student.rent > 0 {
            let amount = (self.student.rent as f32 * season.rent_multiplier).round() as i32;
            self.say(format!("Rent is due: €{amount}."));
            self.apply_effects(&[Effect::Money { amount: -amount }], None);
        }
        if !tier.per_round.is_empty() {
            self.say(format!("Living on the {}:", tier.name.to_lowercase()));
            self.apply_effects(&tier.per_round, None);
        }
        if let Some(p) = &season.periodic
            && self.round.is_multiple_of(p.every) {
                self.say(p.text.clone());
                self.apply_effects(&p.effects, None);
            }
        let round = self.round;
        self.laws.retain(|_, l| l.expires > round);

        let s = &mut self.student;
        if s.social == 0 {
            s.depressed = true;
        }
        if s.depressed && s.social >= cfg.depression_recover {
            s.depressed = false;
            s.depressed_rounds = 0;
            self.say("You feel a bit better. Not depressed anymore.".to_string());
        } else if s.depressed {
            s.depressed_rounds += 1;
            if s.depressed_rounds >= cfg.burnout_rounds {
                self.set_end(EndingCause::Burnout);
            }
        }
        if self.pending_end.is_none() {
            self.phase = Phase::Bus;
        }
    }

    fn arrive(&mut self) {
        let data = Arc::clone(&self.data);
        self.say(format!("You arrive at {}.", self.node_name(&self.position)));
        if let Some(active) = self.laws.get(&self.position) {
            let law = &data.laws[&active.law];
            self.say(format!("New law here: “{}”. {}", law.name, law.text));
            self.apply_effects(&law.on_enter, None);
            if self.pending_end.is_some() {
                return;
            }
        }
        if self.police == self.position {
            self.start_encounter(&data.config.police_enemy, Context::Arrival, Source::Police);
        } else if let Some(e) = self.node_enemies.get(&self.position).cloned() {
            let src = Source::NodeEnemy(self.position.clone());
            self.start_encounter(&e, Context::Arrival, src);
        } else {
            self.phase = Phase::Node;
        }
    }

    fn system_turn(&mut self) {
        if self.pending_end.is_some() {
            return;
        }
        let data = Arc::clone(&self.data);
        let cfg = &data.config;
        self.say("── The System's turn ──".to_string());

        if self.system_hand.len() < cfg.system_hand_max
            && let Some(c) = self.system_modifiers.draw(&mut self.rng) {
                self.system_hand.push(c);
            }

        if let Some(id) = self.system_events.draw(&mut self.rng) {
            let card = &data.system_cards[&id];
            self.say(format!("The System plays “{}”: {}", card.name, card.text));
            self.apply_effects(&card.effects, None);
            self.system_events.discard.push(id);
            if self.pending_end.is_some() {
                return;
            }
        }

        // The Politician wanders and passes a law wherever they stop.
        for _ in 0..self.rng.die(6) {
            let next = self.rng.pick(data.maps[self.map_index].neighbours(&self.politician)).cloned();
            if let Some(n) = next {
                self.politician = n;
            }
        }
        let laws: Vec<&String> = data.laws.keys().collect();
        if let Some(law) = self.rng.pick(&laws) {
            let l = &data.laws[*law];
            let msg = format!("The Politician passes a law at {}: “{}”. {}", self.node_name(&self.politician), l.name, l.text);
            self.say(msg);
            self.laws.insert(
                self.politician.clone(),
                ActiveLaw { law: (*law).clone(), expires: self.round + cfg.law_duration },
            );
        }

        // The Police follow the shortest path toward the student.
        let steps = if self.police_cooldown > 0 {
            self.police_cooldown -= 1;
            0
        } else {
            self.rng.die(cfg.police_die)
        };
        let dist = self.map().distances(&self.position);
        for _ in 0..steps {
            if self.police == self.position {
                break;
            }
            let here = dist.get(&self.police).copied().unwrap_or(u32::MAX);
            let next = self
                .map()
                .neighbours(&self.police)
                .iter()
                .filter(|n| dist.get(*n).is_some_and(|d| *d < here))
                .min()
                .cloned();
            match next {
                Some(n) => self.police = n,
                None => break,
            }
        }
        if self.police == self.position {
            self.say("The Police found you.".to_string());
            self.start_encounter(&cfg.police_enemy, Context::SystemTurn, Source::Police);
            return;
        }
        let msg = format!("The Police are at {}.", self.node_name(&self.police));
        self.say(msg);
        self.start_round();
    }

    fn start_encounter(&mut self, enemy_id: &str, context: Context, source: Source) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[enemy_id];
        let mut deck = enemy.deck.clone();
        self.rng.shuffle(&mut deck);
        let intent = deck[0].clone();
        self.say(format!("⚔ {} — {}", enemy.name, enemy.text));
        let mut drawn = 0;
        while self.hand.len() < data.config.encounter_refill && self.draw_card() {
            drawn += 1;
        }
        if drawn > 0 {
            self.say(format!("You gather your thoughts (+{drawn} card{}).", if drawn == 1 { "" } else { "s" }));
        }
        let enc = Encounter {
            enemy: enemy_id.to_string(),
            resolve: enemy.resolve,
            patience: enemy.patience,
            intent,
            deck,
            next: 1,
            context,
            source,
            last_roll: None,
        };
        self.announce_intent(&enc);
        self.phase = Phase::Encounter(enc);
    }

    fn announce_intent(&mut self, enc: &Encounter) {
        let e = &self.data.enemies[&enc.enemy];
        let i = &self.data.enemy_cards[&enc.intent];
        let msg = format!("{} prepares “{}”: {}", e.name, i.name, i.text);
        self.say(msg);
    }

    fn intent_hits(&mut self, enc: &mut Encounter) {
        let data = Arc::clone(&self.data);
        let intent = &data.enemy_cards[&enc.intent];
        self.say(format!("“{}” hits you.", intent.name));
        self.apply_effects(&intent.effects, Some(enc));
    }

    fn after_exchange(&mut self, mut enc: Encounter) {
        enc.patience -= 1;
        if enc.resolve <= 0 {
            self.end_encounter(enc, EncounterResult::Won);
        } else if enc.patience <= 0 {
            self.end_encounter(enc, EncounterResult::Lost);
        } else {
            enc.intent = enc.deck[enc.next % enc.deck.len()].clone();
            enc.next += 1;
            if self.pending_end.is_none() {
                self.announce_intent(&enc);
            }
            self.phase = Phase::Encounter(enc);
        }
    }

    fn end_encounter(&mut self, enc: Encounter, result: EncounterResult) {
        let data = Arc::clone(&self.data);
        let enemy = &data.enemies[&enc.enemy];
        match result {
            EncounterResult::Won => {
                self.say(format!("You beat {}!", enemy.name));
                self.apply_effects(&enemy.win, None);
                if let Source::Action(on_win) = &enc.source {
                    self.apply_effects(on_win, None);
                }
                if let Some(r) = self.rng.pick(&enemy.rewards).cloned() {
                    self.add_card(&r);
                }
            }
            EncounterResult::Lost => {
                self.say(format!("{} wins. They always do.", enemy.name));
                self.apply_effects(&enemy.lose, None);
            }
            EncounterResult::Fled => {
                self.say("You run.".to_string());
                self.position = self.previous.clone();
                let msg = format!("You are back at {}.", self.node_name(&self.position));
                self.say(msg);
            }
        }
        if result != EncounterResult::Fled
            && let Some(m) = &enemy.memory {
                self.remember(m.clone());
            }
        match &enc.source {
            Source::NodeEnemy(n) if result == EncounterResult::Won => {
                self.node_enemies.remove(n);
            }
            Source::Police if result != EncounterResult::Fled => {
                self.police = self.map().police_start.clone();
                self.police_cooldown = self.data.config.police_cooldown;
            }
            _ => {}
        }
        if self.pending_end.is_some() {
            return;
        }
        match enc.context {
            Context::Arrival if result == EncounterResult::Won => self.phase = Phase::Node,
            Context::Arrival | Context::NodeAction => self.system_turn(),
            Context::SystemTurn => self.start_round(),
        }
    }

    fn start_exam(&mut self) {
        let data = Arc::clone(&self.data);
        let cfg = &data.config.final_exam;
        self.say(format!("════ {} ════\n{}", cfg.name, cfg.text));
        let mut exam = Exam {
            resolve: cfg.resolve,
            patience: cfg.patience,
            question: String::new(),
            options: Vec::new(),
            correct: 0,
            asked: Vec::new(),
        };
        self.next_question(&mut exam);
        self.phase = Phase::FinalExam(exam);
    }

    fn next_question(&mut self, exam: &mut Exam) {
        if exam.asked.len() >= self.memories.len() {
            exam.asked.clear();
        }
        let fresh: Vec<usize> = (0..self.memories.len()).filter(|i| !exam.asked.contains(i)).collect();
        let i = *self.rng.pick(&fresh).expect("the arrival memory is always there");
        exam.asked.push(i);
        let m = self.memories[i].clone();

        let cfg = &self.data.config.final_exam;
        let mut pool: Vec<String> = cfg.decoys.clone();
        pool.push(cfg.arrival.answer.clone());
        pool.push(cfg.eviction.answer.clone());
        pool.extend(self.data.enemies.values().filter_map(|e| e.memory.as_ref().map(|m| m.answer.clone())));
        pool.sort();
        pool.dedup();
        pool.retain(|a| *a != m.answer);
        self.rng.shuffle(&mut pool);
        pool.truncate(2);
        pool.push(m.answer.clone());
        self.rng.shuffle(&mut pool);

        exam.correct = pool.iter().position(|a| *a == m.answer).expect("just added");
        exam.question = m.question;
        exam.options = pool;
    }
}
