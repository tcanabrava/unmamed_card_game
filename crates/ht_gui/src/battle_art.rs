//! Artwork keys belong to the presentation, independent of deck order and translation.
use bevy::prelude::*;
use ht_battle::CardKind;
use ht_battle_view::ReducedMotion;
use ht_core::data::Rarity;

const SHEETS: [&str; 5] = ["starter", "campus", "housing", "office", "survival"];

fn location(id: &str) -> Option<(usize, usize)> {
    Some(match id {
        // starter
        "polite_excuse" => (0, 0),
        "pretend_no_french" => (0, 1),
        "show_student_card" => (0, 2),
        "ask_nicely" => (0, 3),
        "bureaucratic_form" => (0, 4),
        "cry_a_little" => (0, 5),
        "bus_cancelled" => (0, 6),
        "third_coffee" => (0, 7),
        "deep_breath" => (0, 8),
        "mothers_sacrifice" => (0, 9),
        "mom_sent_money" => (0, 10),
        "portuguese_cafe" => (0, 11),
        "been_there_before" => (0, 12),
        // campus
        "luxembourgish_phrase" => (1, 0),
        "office_hours" => (1, 1),
        "cite_the_law" => (1, 2),
        "pretend_tourist" => (1, 3),
        "quote_the_syllabus" => (1, 4),
        "cheap_compliment" => (1, 5),
        "group_chat_support" => (1, 6),
        "found_money" => (1, 7),
        "free_transport" => (1, 8),
        "velo_h" => (1, 9),
        "energy_drink" => (1, 10),
        "study_group" => (1, 11),
        "gluhwein_courage" => (1, 12),
        "erasmus_friend" => (1, 13),
        "highlighted_notes" => (1, 14),
        // housing
        "doctors_note" => (2, 0),
        "pretend_you_read_it" => (2, 1),
        "ask_a_chatbot" => (2, 2),
        "thermal_underwear" => (2, 3),
        "silent_library" => (2, 4),
        "paper_trail" => (2, 5),
        "ask_in_writing" => (2, 6),
        "renters_meeting" => (2, 7),
        "dated_photos" => (2, 8),
        "shared_flat_viewing" => (2, 9),
        "compare_receipts" => (2, 10),
        "ask_for_tap_water" => (2, 11),
        "separate_the_bill" => (2, 12),
        "bring_a_witness" => (2, 13),
        "appointment_receipt" => (2, 14),
        // office
        "version_history" => (3, 0),
        "meeting_minutes" => (3, 1),
        "test_run" => (3, 2),
        "worked_example" => (3, 3),
        "print_it_twice" => (3, 4),
        "revision_plan" => (3, 5),
        "scope_agreement" => (3, 6),
        "ask_for_feedback" => (3, 7),
        "change_the_subject" => (3, 8),
        "return_the_glass" => (3, 9),
        "queue_together" => (3, 10),
        "ask_for_a_translation" => (3, 11),
        "show_the_budget" => (3, 12),
        "offer_a_swap" => (3, 13),
        "hold_the_boundary" => (3, 14),
        // survival
        "check_the_office_door" => (4, 0),
        "shared_soup" => (4, 1),
        "emergency_microgrant" => (4, 2),
        "book_exchange" => (4, 3),
        "peer_mentor" => (4, 4),
        "student_union_appointment" => (4, 5),
        "quiet_corner" => (4, 6),
        "spare_charger" => (4, 7),
        "couch_and_breakfast" => (4, 8),
        "secondhand_bike" => (4, 9),
        "open_study_room" => (4, 10),
        "walked_route" => (4, 11),
        "rehearsed_commute" => (4, 12),
        "annotated_folder" => (4, 13),
        _ => return None,
    })
}

#[derive(Component)]
pub(crate) struct Illustration(usize, usize);
impl Illustration {
    pub fn new(id: &str, kind: CardKind) -> Self {
        let (sheet, cell) = location(id).unwrap_or_else(|| {
            (
                0,
                match kind {
                    CardKind::Attack => 6,
                    CardKind::DoubleStrike => 3,
                    CardKind::Expose => 13,
                    CardKind::Defense => 4,
                    CardKind::CashIn => 14,
                    CardKind::PowerTrip => 12,
                    CardKind::WebSearch => 7,
                },
            )
        });
        Self(sheet, cell)
    }
}
#[derive(Component)]
pub(crate) struct Primed;

/// The fiscal stamp or notary's seal on a card (see `tools/make_rarity.py`).
#[derive(Component)]
pub(crate) struct Official(&'static str);
impl Official {
    /// Its picture and that picture's height for a width of 1.
    pub fn new(rarity: Rarity) -> Option<(Self, f32)> {
        match rarity {
            Rarity::Common => None,
            Rarity::Uncommon => Some((Self("uncommon"), 25. / 21.)),
            Rarity::Rare => Some((Self("rare"), 31. / 21.)),
        }
    }
}

pub(crate) fn certify(
    server: Res<AssetServer>,
    mut marks: Query<(&Official, &mut ImageNode), Added<Official>>,
) {
    for (mark, mut image) in &mut marks {
        image.image = server.load(format!("ui/rarity/{}.png", mark.0));
    }
}

/// The atlas is shared across the hand, outgoing cards and Routes.
pub(crate) fn illustrate(
    server: Res<AssetServer>,
    mut handles: Local<[Option<Handle<Image>>; 5]>,
    mut cards: Query<(&Illustration, &mut ImageNode), Added<Illustration>>,
    mut badges: Query<&mut BackgroundColor, With<Primed>>,
    reduced: Res<ReducedMotion>,
    time: Res<Time>,
) {
    for (art, mut image) in &mut cards {
        let sheet = SHEETS[art.0];
        let handle =
            handles[art.0].get_or_insert_with(|| server.load(format!("battle/cards/{sheet}.png")));
        image.image = handle.clone();
        let col = art.1 % 3;
        let row = art.1 / 3;
        let x = col as f32 * 512.;
        let y = row as f32 * 204.8;
        image.rect = Some(Rect::new(x + 6., y + 6., x + 506., y + 198.));
    }
    let light = if reduced.0 {
        0.
    } else {
        (time.elapsed_secs() * 5.).sin()
    };
    for mut color in &mut badges {
        color.0 = Color::srgb(1., 0.80 + 0.12 * light, 0.34 + 0.14 * light);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_shipped_cards_have_different_illustrations() {
        let data =
            ht_core::GameData::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"))
                .unwrap();
        let mut taken = std::collections::BTreeSet::new();
        for id in data.cards.keys() {
            let slot = location(id).unwrap_or_else(|| panic!("missing illustration for {id}"));
            assert!(
                slot.0 < SHEETS.len() && slot.1 < 15 && taken.insert(slot),
                "{id}"
            );
        }
        for sheet in SHEETS {
            let path = format!(
                "{}/../../assets/battle/cards/{sheet}.png",
                env!("CARGO_MANIFEST_DIR")
            );
            let bytes = std::fs::read(path).unwrap();
            assert_eq!(&bytes[16..24], &[0, 0, 6, 0, 0, 0, 4, 0]);
        }
    }
}
