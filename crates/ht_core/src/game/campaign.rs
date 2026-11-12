//! Fictional nationalities describe unequal institutional support, never aptitude.
#[cfg(test)]
use super::*;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const NATIONALITIES_JSON: &str = include_str!("../../../../assets/data/nationalities.json");
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nationality {
    Avelune,
    Brumere,
    Cindrel,
    Dovaryn,
}
impl Nationality {
    pub const ALL: [Self; 4] = [Self::Avelune, Self::Brumere, Self::Cindrel, Self::Dovaryn];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&n| n == self).unwrap()
    }
    pub fn profile(self) -> &'static NationalityProfile {
        static PROFILES: OnceLock<Vec<NationalityProfile>> = OnceLock::new();
        &PROFILES.get_or_init(|| {
            serde_json::from_str(NATIONALITIES_JSON).expect("validated bundled nationalities")
        })[self.index()]
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationalityProfile {
    pub country: String,
    pub nationality: String,
    pub funding_percent: i32,
    pub recognised_support: bool,
    pub description: String,
    pub starting_deck: Vec<String>,
}
impl NationalityProfile {
    pub fn starting_money(&self, base: i32) -> i32 {
        ((base as i64 * self.funding_percent as i64) / 100) as i32
    }
    pub fn summary(&self, base: i32) -> String {
        format!(
            "{} · €{} · {}",
            self.nationality,
            self.starting_money(base),
            if self.recognised_support {
                "more support cards"
            } else {
                "fewer support cards"
            }
        )
    }
}

#[cfg(test)]
mod tests {
    #[cfg(test)]
    use super::*;
    fn data() -> Arc<GameData> {
        Arc::new(
            GameData::load(std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data"
            )))
            .unwrap(),
        )
    }
    #[test]
    fn four_origins_change_only_funding_and_support_not_ability_or_world() {
        let data = data();
        let games: Vec<_> = Nationality::ALL
            .into_iter()
            .map(|n| Game::new_campaign(data.clone(), 1867, n).unwrap())
            .collect();
        for (i, g) in games.iter().enumerate() {
            assert_eq!(g.nationality, Some(Nationality::ALL[i]));
            assert_eq!(g.story_page, 0);
            assert_eq!(g.student.grades, games[0].student.grades);
            assert_eq!(g.student.social, games[0].student.social);
            assert_eq!(g.position, games[0].position);
            assert_eq!(g.student.ects, 0);
            let mut deck = g.hand.clone();
            deck.extend(g.deck.draw.clone());
            deck.extend(g.deck.discard.clone());
            let help = deck
                .iter()
                .filter(|id| data.cards[*id].kind == CardKind::Help)
                .count();
            assert_eq!(help, if i < 2 { 4 } else { 0 });
            assert_eq!(deck.len(), 12);
            assert!(
                g.memories[0]
                    .answer
                    .contains(&format!("€{}", g.student.money))
            );
            let restored = g.snapshot().unwrap().restore(data.clone()).unwrap();
            assert_eq!(restored.nationality, g.nationality);
            assert_eq!(restored.story_page, 0);
        }
        assert_eq!(games[0].student.money, games[2].student.money);
        assert_eq!(games[1].student.money, games[3].student.money);
        assert!(games[1].student.money < games[0].student.money);
    }
    #[test]
    fn unsupported_custom_deck_fails_without_replacing_the_game() {
        let mut data = (*data()).clone();
        data.cards.remove("mom_sent_money");
        assert!(Game::new_campaign(Arc::new(data), 7, Nationality::Avelune).is_err());
    }
}
