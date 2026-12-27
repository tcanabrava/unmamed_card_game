//! The game's frame pacing on top of `ht_map_view::pacing`.
//!
//! The map crate wakes the app on input and while the map moves; this adds
//! the game's own animations (dice, battle feedback, departing cards).
//! Otherwise the app ticks at [`IDLE_FPS`]: water, the player's pulse and
//! snow keep moving, just slower.
use crate::battle_feedback::BattlePlayback;
use crate::dice_presentation::Presentation;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy::winit::WinitSettings;
use ht_cards_view::animation::CardExit;
use ht_dice_view::DiceRoller;

/// Frames per second while nothing animates.
pub(crate) const IDLE_FPS: f32 = 20.;
/// Frames per second while another window has focus.
const UNFOCUSED_FPS: f32 = 4.;

/// Worker threads for Bevy's task pools. A frame here is light; with one
/// thread per core (16 on a typical laptop) waking and parking the workers
/// cost more CPU than the systems themselves.
pub(crate) const WORKER_THREADS: usize = 4;

pub(crate) fn task_pools() -> bevy::app::TaskPoolOptions {
    bevy::app::TaskPoolOptions::with_num_threads(WORKER_THREADS)
}

pub(crate) fn settings() -> WinitSettings {
    ht_map_view::pacing::reactive(IDLE_FPS, UNFOCUSED_FPS)
}

/// The game's animations that run on after the input that started them.
#[derive(SystemParam)]
pub(crate) struct Animations<'w, 's> {
    dice: Option<Res<'w, DiceRoller>>,
    presentation: Option<Res<'w, Presentation>>,
    battle: Option<Res<'w, BattlePlayback>>,
    opening: Option<Res<'w, crate::opening::OpeningCamera>>,
    departing_cards: Query<'w, 's, (), Or<(With<CardExit>, With<crate::map_card_fx::Flight>)>>,
}

impl Animations<'_, '_> {
    fn busy(&self) -> bool {
        self.dice.as_ref().is_some_and(|d| d.busy())
            || self.presentation.as_ref().is_some_and(|p| p.busy())
            || self.battle.as_ref().is_some_and(|b| b.busy())
            || self.opening.as_ref().is_some_and(|o| o.flying())
            || !self.departing_cards.is_empty()
    }
}

/// Asks for the next frame right away while a game animation plays.
pub(crate) fn keep_awake(animations: Animations, mut redraw: MessageWriter<RequestRedraw>) {
    if animations.busy() {
        redraw.write(RequestRedraw);
    }
}
