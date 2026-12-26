//! Clothes: what they do at the start of a fight, and buying others.

use super::*;
use crate::data::{Garment, Impression};

impl Game {
    /// What the student wears, if the rules know it.
    pub fn garment(&self) -> Option<&Garment> {
        self.data.garments.as_ref()?.get(&self.look.garment)
    }

    pub fn impression(&self, enemy: &str) -> Impression {
        self.garment().map_or(Impression::None, |g| g.impression(enemy))
    }

    /// Who is impressed by a garment and who is not, for shops and menus.
    pub fn garment_effect(&self, garment: &Garment) -> Message {
        let names = |ids: &[String]| {
            crate::message::text_list(
                ids.iter().map(|id| content("enemy", id, "name", &self.data.enemies[id].name)),
            )
        };
        if garment.helps.is_empty() && garment.hurts.is_empty() {
            return message("garment-plain");
        }
        message("garment-effect")
            .arg("helps", names(&garment.helps))
            .arg("hurts", names(&garment.hurts))
    }

    /// Clothes on sale at `node`: indices into the garments and today's price.
    /// One set at a time, so what is worn now is not on offer.
    pub fn garments_at(&self, node: &str) -> Vec<(usize, i32)> {
        let Some(rules) = &self.data.garments else {
            return Vec::new();
        };
        if !rules.shops.iter().any(|id| id == node) {
            return Vec::new();
        }
        rules
            .garments
            .iter()
            .enumerate()
            .filter(|(_, g)| g.id != self.look.garment)
            .map(|(i, g)| (i, self.scaled_cost(g.price)))
            .collect()
    }

    pub(super) fn change_clothes(&mut self, index: usize) {
        let data = Arc::clone(&self.data);
        let Some(garment) = data.garments.as_ref().and_then(|g| g.garments.get(index)) else {
            return;
        };
        let price = self.scaled_cost(garment.price);
        self.say(
            message("core-garment-bought")
                .arg("name", content("garment", &garment.id, "name", &garment.name)),
        );
        self.apply_effects(&[Effect::Money { amount: -price }], None);
        self.look.garment = garment.id.clone();
    }

    /// First impressions, before anybody has said a word.
    pub(super) fn first_impression(&mut self, fight: &mut ht_battle::Fight) {
        let data = Arc::clone(&self.data);
        let (Some(rules), Some(garment)) = (&data.garments, self.garment()) else {
            return;
        };
        let garment = garment.clone();
        let Some(shields) = rules.difficulties.get(&data.difficulty) else {
            return;
        };
        let mut good = false;
        // The one in front, then the one behind.
        for _ in 0..1 + usize::from(fight.partner.is_some()) {
            let (key, shield) = match garment.impression(&fight.enemy) {
                Impression::Good => {
                    good = true;
                    ("core-impression-good", shields.good)
                }
                Impression::Bad => {
                    fight.enemy_state.shield += shields.bad;
                    ("core-impression-bad", shields.bad)
                }
                Impression::None => ("", 0),
            };
            if !key.is_empty() {
                let enemy = &data.enemies[&fight.enemy];
                self.say(
                    message(key)
                        .arg("enemy", content("enemy", &enemy.id, "name", &enemy.name))
                        .arg("name", content("garment", &garment.id, "name", &garment.name))
                        .arg("shield", shield),
                );
            }
            fight.aim();
        }
        if good {
            fight.player_state.shield += shields.good;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(garment: &str) -> Game {
        let data = GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let mut game = Game::new(Arc::new(data.unwrap()), 1867);
        game.look.garment = garment.into();
        game
    }

    fn shields(garment: &str, enemy: &str) -> (i32, i32) {
        let mut game = game(garment);
        game.start_encounter(enemy, Context::Arrival, Source::Street);
        let Phase::Encounter(enc) = &game.phase else { panic!() };
        (enc.player_state.shield, enc.enemy_state.shield)
    }

    #[test]
    fn clothes_help_with_some_people_and_hurt_with_others() {
        assert_eq!(shields("suit", "landlord"), (5, 0));
        assert_eq!(shields("suit", "aggressive_drunk"), (0, 5));
        assert_eq!(shields("suit", "police"), (0, 0));
        assert_eq!(shields("hoodie", "landlord"), (0, 0));
        // Pictures without a rule are only for show.
        assert_eq!(shields("cape", "landlord"), (0, 0));
    }

    #[test]
    fn a_pair_judges_one_by_one_and_shields_the_student_once() {
        let mut game = game("suit");
        let pair = |g: &Game, id: &str| g.data.pair_of(id).unwrap().clone();
        let both = pair(&game, "landlord");
        game.start_pair(&both, Context::Arrival, Source::Street);
        let Phase::Encounter(enc) = &game.phase else { panic!() };
        assert_eq!(enc.player_state.shield, 5);
        assert_eq!(enc.enemy, "landlord");
        let mixed = pair(&game, "police");
        game.start_pair(&mixed, Context::Arrival, Source::Street);
        let Phase::Encounter(enc) = &game.phase else { panic!() };
        assert_eq!((enc.player_state.shield, enc.enemy_state.shield), (0, 0));
        assert_eq!(enc.partner.as_ref().map(|_| enc.fight.partner.as_ref().unwrap().state.shield), Some(5));
    }

    #[test]
    fn a_shop_changes_the_clothes_for_money_and_leaves_the_turn() {
        let mut game = game("hoodie");
        game.position = game.data.garments.as_ref().unwrap().shops[0].clone();
        game.phase = Phase::Node;
        game.student.money = 500;
        let offers = game.garments_at(&game.position);
        assert_eq!(offers.len(), 3);
        let (index, price) = offers[0];
        let round = game.round;
        let buy = |g: &mut Game| {
            let at = g.node_options().iter().position(|o| o.kind == NodeOptionKind::Garment(index));
            at.map(|at| g.choose_option(at))
        };
        buy(&mut game).unwrap().unwrap();
        assert_eq!((game.look.garment.as_str(), game.student.money), ("suit", 500 - price));
        assert!(matches!(game.phase, Phase::Node) && game.round == round);
        assert!(buy(&mut game).is_none(), "already wearing it");
        // Spending the last euro means losing the flat.
        game.look.garment = "hoodie".into();
        game.student.money = price;
        assert!(buy(&mut game).unwrap().is_err());
    }
}
