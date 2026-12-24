use crate::battle::Battle;
use crate::mouse::{self, TravelAction};
use crate::places::{Encounter, Kind, ROUTES};
use crate::run::{Phase, Run};
use ht_battle::{Card, CardKind};
use ht_core::GameData;
use ht_core::game::Nationality;
use std::io::{self, BufRead, IsTerminal, Write};
use std::sync::Arc;

/// Plays one route in the terminal. EOF or Q exits from any prompt.
pub fn play(data: Arc<GameData>, seed: u64, style: ht_core::game::DeckStyle) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mouse = input.is_terminal()
        && output.is_terminal()
        && std::env::var("TERM").as_deref() != Ok("dumb");
    let mut terminal = Terminal {
        input: &mut input,
        output: &mut output,
        mouse,
    };
    writeln!(terminal.output, "HOSTILE TAKEOVER / ROUTES    Seed {seed}")?;
    writeln!(
        terminal.output,
        "Choose your country. Enter Q at any prompt to quit.\n"
    )?;
    for (index, country) in Nationality::ALL.into_iter().enumerate() {
        let profile = country.profile();
        writeln!(
            terminal.output,
            "{}. {} · {}",
            index + 1,
            profile.country,
            profile.summary(data.config.start_money)
        )?;
        writeln!(terminal.output, "   {}", profile.description)?;
    }
    let Some(country) = terminal.select("Country", &Nationality::ALL)? else {
        return Ok(());
    };
    writeln!(
        terminal.output,
        "\nYou arrive at Gare Centrale. Choose one of four routes."
    )?;
    show_routes(terminal.output)?;
    let Some(route) = terminal.select("Route", &ROUTES)? else {
        return Ok(());
    };
    let mut run = Run::with_deck(data, route, *country, seed, style).map_err(io::Error::other)?;
    writeln!(
        terminal.output,
        "{} · {}",
        style.name().english(),
        style.hint().english()
    )?;
    writeln!(
        terminal.output,
        "\n{} · {}\nEach advance or rest spends one turn. Battle rounds happen within that turn.",
        country.profile().country,
        route.name
    )?;
    if mouse {
        writeln!(terminal.output, "Click the next stop to advance.")?;
    }
    terminal.drive(&mut run)
}

fn show_routes(output: &mut impl Write) -> io::Result<()> {
    for (pair, [left, right]) in ROUTES.as_chunks::<2>().0.iter().enumerate() {
        let left_number = 2 * pair + 1;
        let right_number = left_number + 1;
        writeln!(
            output,
            "\n{left_number}. {:<32} {right_number}. {}",
            left.name, right.name
        )?;
        for (index, (left_stop, right_stop)) in left.stops.iter().zip(&right.stops).enumerate() {
            let number = index + 1;
            writeln!(
                output,
                "  {number:>2}. {:<31} {number:>2}. {}",
                left_stop.name, right_stop.name
            )?;
        }
    }
    Ok(())
}

struct Terminal<'a, I, O> {
    input: &'a mut I,
    output: &'a mut O,
    mouse: bool,
}

impl<I: BufRead, O: Write> Terminal<'_, I, O> {
    fn prompt(&mut self, label: &str) -> io::Result<Option<String>> {
        write!(self.output, "{label}> ")?;
        self.output.flush()?;
        self.read_line()
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        let mut line = String::new();
        if self.input.read_line(&mut line)? == 0 || line.trim().eq_ignore_ascii_case("q") {
            return Ok(None);
        }
        Ok(Some(line.trim().to_ascii_lowercase()))
    }

    fn select<'a, T>(&mut self, label: &str, options: &'a [T]) -> io::Result<Option<&'a T>> {
        while let Some(answer) = self.prompt(label)? {
            if let Some(option) = number(&answer).and_then(|index| options.get(index)) {
                return Ok(Some(option));
            }
            writeln!(self.output, "Choose a number from 1 to {}.", options.len())?;
        }
        Ok(None)
    }

    fn drive(&mut self, run: &mut Run) -> io::Result<()> {
        loop {
            for entry in run.log.drain(..) {
                writeln!(self.output, "{entry}")?;
            }
            let keep_playing = match &run.phase {
                Phase::Travel => self.travel(run)?,
                Phase::Housing(shelter) => {
                    let shelter = *shelter;
                    let opponent = shelter.opponent().expect("contested lodging");
                    writeln!(
                        self.output,
                        "\nWin a battle with {} to secure {} for €{}. A loss forces your next rest onto the street.",
                        opponent.name,
                        shelter.name(),
                        shelter.price()
                    )?;
                    match self
                        .prompt("[F] Fight / [Enter] Pass the offer")?
                        .as_deref()
                    {
                        Some("f") => run.try_housing(shelter),
                        Some("") => run.skip_housing(),
                        Some(_) => {
                            writeln!(self.output, "Enter F to fight or press Enter to pass.")?
                        }
                        None => return Ok(()),
                    }
                    true
                }
                Phase::Study => self.study(run)?,
                Phase::Battle(battle) => {
                    self.show_battle(run, battle)?;
                    self.battle_action(run)?
                }
                Phase::Finished(won) => {
                    let ending = if *won {
                        "You defended your thesis and graduated."
                    } else {
                        "You lost the thesis defence. Your run ends here."
                    };
                    writeln!(
                        self.output,
                        "\n{ending}\n{} stops in {} turns.",
                        run.visited, run.turns
                    )?;
                    return Ok(());
                }
            };
            if !keep_playing {
                return Ok(());
            }
        }
    }

    fn travel(&mut self, run: &mut Run) -> io::Result<bool> {
        let next = run.next_stop().expect("travel has a stop ahead");
        let (upcoming, remaining) = run.next_season();
        writeln!(
            self.output,
            "\nDay {} · {} · {} · {} ({}/{})",
            run.day(),
            run.time(),
            run.season().name(),
            run.current_stop(),
            run.visited,
            run.route.stops.len()
        )?;
        writeln!(
            self.output,
            "Composure {}/{} · €{} · Rest at {} (+{})",
            run.composure,
            run.data.config.battle_composure,
            run.money,
            run.rest_place().name,
            run.rest_recovery()
        )?;
        writeln!(
            self.output,
            "{} in {remaining} {} · {}",
            upcoming.name(),
            if remaining == 1 { "turn" } else { "turns" },
            upcoming.difficulty()
        )?;
        let details = match next.kind {
            Kind::Housing(_) => "resting place",
            Kind::Study => "study",
            Kind::Fight(Encounter::Boss) => "final battle",
            Kind::Fight(_) => "battle",
        };
        let next = format!("Next · {} ({details})", next.name);
        match self.travel_prompt(&next)? {
            TravelAction::Advance => run.advance(),
            TravelAction::Rest => {
                if !run.rest() {
                    writeln!(self.output, "You are already fully rested.")?;
                }
            }
            TravelAction::Route => {
                for (index, stop) in run.route.stops.iter().enumerate() {
                    let marker = if index < run.visited { "✓" } else { " " };
                    writeln!(self.output, "{marker} {:>2}. {}", index + 1, stop.name)?;
                }
            }
            TravelAction::Quit => return Ok(false),
            TravelAction::Redraw => {}
        }
        Ok(true)
    }

    fn travel_prompt(&mut self, next: &str) -> io::Result<TravelAction> {
        let controls = mouse::controls();
        writeln!(self.output, "{next}")?;
        write!(self.output, "{controls}> ")?;
        self.output.flush()?;
        if self.mouse && mouse::fits(next, &controls) {
            if let Some(action) = mouse::read(next)? {
                writeln!(self.output)?;
                return Ok(action);
            }
            self.mouse = false;
        }
        let action = match self.read_line()?.as_deref() {
            Some("") => TravelAction::Advance,
            Some("r") => TravelAction::Rest,
            Some("m") => TravelAction::Route,
            None => TravelAction::Quit,
            Some(_) => {
                writeln!(
                    self.output,
                    "Press Enter to advance, R to rest, or M to show the route."
                )?;
                TravelAction::Redraw
            }
        };
        Ok(action)
    }

    fn study(&mut self, run: &mut Run) -> io::Result<bool> {
        let options: Vec<_> = std::iter::once(None)
            .chain(run.study_options().into_iter().map(Some))
            .collect();
        writeln!(
            self.output,
            "\n1. Prepare for the thesis defence (+3 opening shield at the boss)"
        )?;
        for (index, id) in options.iter().skip(1).flatten().enumerate() {
            writeln!(
                self.output,
                "{}. Upgrade {} ({} → {})",
                index + 2,
                run.data.cards[id].name,
                run.card(id).power,
                run.card(id).power + 1
            )?;
        }
        let Some(choice) = self.select("Study", &options)? else {
            return Ok(false);
        };
        run.study(choice.clone());
        Ok(true)
    }

    fn show_battle(&mut self, run: &Run, battle: &Battle) -> io::Result<()> {
        let fight = &battle.fight;
        writeln!(
            self.output,
            "\nRound {} · Composure {} (shield {}, attack +{}) · {} resolve {} (shield {}, attack +{})",
            fight.round,
            fight.patience,
            fight.player_state.shield,
            fight.player_state.power + fight.player_state.temporary,
            fight.enemy,
            fight.resolve,
            fight.enemy_state.shield,
            fight.enemy_state.power,
        )?;
        writeln!(
            self.output,
            "Enemy reply · {} damage after shield",
            battle.incoming_damage(&run.data)
        )?;
        writeln!(
            self.output,
            "Next strike bonus +{} · weakened by {}",
            fight.player_state.combo, fight.player_state.weak
        )?;
        let m = &fight.player_state;
        writeln!(
            self.output,
            "Files {} · Allies {} · Weak next round {} · Held cards {}",
            m.files,
            m.allies,
            m.debt,
            fight.locked_slots()
        )?;
        if let Some(perk) = ht_core::message::battle_tactic(
            fight,
            battle
                .intents
                .iter()
                .any(|id| run.data.enemy_cards[id].battle.kind.is_attack()),
        ) {
            writeln!(self.output, "{}", perk.english())?;
        }
        {
            writeln!(self.output, "Incoming moves")?;
            let plan = battle
                .intents
                .iter()
                .map(|id| run.data.enemy_cards[id].battle);
            for (id, result) in battle.intents.iter().zip(fight.forecast(plan)) {
                let intent = &run.data.enemy_cards[id];
                writeln!(
                    self.output,
                    "  {} ({})",
                    intent.name,
                    ht_core::message::battle_effect(intent.battle.kind, &result).english()
                )?;
            }
        }
        writeln!(self.output, "{} card plays left", fight.cards_left)?;
        for (index, id) in battle.hand.iter().enumerate() {
            writeln!(
                self.output,
                "{}. {} ({})",
                index + 1,
                run.data.cards[id].name,
                card_text(run.card(id))
            )?;
        }
        Ok(())
    }

    fn battle_action(&mut self, run: &mut Run) -> io::Result<bool> {
        let Phase::Battle(battle) = &run.phase else {
            unreachable!()
        };
        let prompt = if battle.fight.opening_locked {
            "Card number / [Enter] End turn"
        } else {
            writeln!(self.output, "{}", ht_core::message::msg("battle-d4-odds").english())?;
            "Card number / [r] Risk D4 (1–4) / [Enter] End turn"
        };
        let Some(choice) = self.prompt(prompt)? else {
            return Ok(false);
        };
        if choice == "r" {
            if let Err(error) = run.roll() {
                writeln!(self.output, "{error}")?;
            }
        } else if choice.is_empty() {
            run.pass();
        } else if let Some(index) = number(&choice) {
            match run.play_card(index) {
                Ok(()) if matches!(&run.phase, Phase::Battle(battle) if battle.fight.cards_left == 0) =>
                {
                    run.pass();
                }
                Ok(()) => {}
                Err(error) => writeln!(self.output, "{error}")?,
            }
        } else {
            writeln!(
                self.output,
                "Enter a card number or press Enter to end your turn."
            )?;
        }
        Ok(true)
    }
}

fn number(answer: &str) -> Option<usize> {
    answer.parse::<usize>().ok()?.checked_sub(1)
}

fn card_text(card: Card) -> String {
    let kind = match card.kind {
        CardKind::CashIn => "damage plus all spent shield",
        CardKind::DoubleStrike => "damage twice",
        CardKind::Attack => "damage",
        CardKind::Defense => "shield, next strike +1 this turn",
        CardKind::Expose => "weakness on next enemy attack, next strike +2 this turn",
        CardKind::PowerTrip => "attack per future round",
        CardKind::WebSearch => "attack this turn",
    };
    let label = format!("{} {kind}", card.power);
    match ht_core::message::battle_twist(card.twist) {
        Some((_, rule)) => format!("{label} · {}", rule.english()),
        None => label,
    }
}
