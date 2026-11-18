//! Full frame rate only while something moves.
//!
//! Bevy redraws continuously by default: an idle map kept a laptop GPU at
//! 99% and the CPU at ~1.5 cores. Instead the app runs reactively: input
//! wakes it, [`keep_awake`] holds full speed while an animation plays or
//! shortly after the player acts, and otherwise it ticks at [`IDLE_FPS`]
//! (water, the player's pulse and snow keep moving, just slower).
use crate::battle_feedback::BattlePlayback;
use crate::dice_presentation::Presentation;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy::winit::{UpdateMode, WinitSettings};
use ht_cards_view::animation::CardExit;
use ht_dice_view::DiceRoller;
use ht_map_view::{CameraControl, TravelMotion};
use std::time::Duration;

/// Frames per second while nothing animates.
pub(crate) const IDLE_FPS: f32 = 20.;
/// Frames per second while another window has focus.
const UNFOCUSED_FPS: f32 = 4.;
/// Hover effects and card tweens finish within this after the last input.
const AWAKE_AFTER_INPUT: f32 = 1.5;

/// Worker threads for Bevy's task pools. A frame here is light; with one
/// thread per core (16 on a typical laptop) waking and parking the workers
/// cost more CPU than the systems themselves.
pub(crate) const WORKER_THREADS: usize = 4;

pub(crate) fn task_pools() -> bevy::app::TaskPoolOptions {
    bevy::app::TaskPoolOptions::with_num_threads(WORKER_THREADS)
}

pub(crate) fn settings() -> WinitSettings {
    WinitSettings {
        focused_mode: UpdateMode::reactive(Duration::from_secs_f32(1. / IDLE_FPS)),
        unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs_f32(1. / UNFOCUSED_FPS)),
    }
}

/// Everything that animates on its own, after the input that started it.
#[derive(SystemParam)]
pub(crate) struct Animations<'w, 's> {
    camera: Res<'w, CameraControl>,
    travel: Res<'w, TravelMotion>,
    dice: Option<Res<'w, DiceRoller>>,
    presentation: Option<Res<'w, Presentation>>,
    battle: Option<Res<'w, BattlePlayback>>,
    departing_cards: Query<'w, 's, (), With<CardExit>>,
}

impl Animations<'_, '_> {
    fn busy(&self) -> bool {
        self.camera.target.is_some()
            || self.camera.zoom_target.is_some()
            || self.travel.busy()
            || self.dice.as_ref().is_some_and(|d| d.busy())
            || self.presentation.as_ref().is_some_and(|p| p.busy())
            || self.battle.as_ref().is_some_and(|b| b.busy())
            || !self.departing_cards.is_empty()
    }
}

/// Keys, buttons, wheel and pointer movement this frame.
#[derive(SystemParam)]
pub(crate) struct PlayerInput<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    wheel: MessageReader<'w, 's, MouseWheel>,
    cursor: MessageReader<'w, 's, CursorMoved>,
}

impl PlayerInput<'_, '_> {
    fn any(&mut self) -> bool {
        // Drain both readers every frame, so old messages never count later.
        let moved = self.wheel.read().count() + self.cursor.read().count() > 0;
        moved
            || self.keys.get_pressed().len() > 0
            || self.keys.get_just_released().len() > 0
            || self.buttons.get_pressed().len() > 0
            || self.buttons.get_just_released().len() > 0
    }
}

/// Asks for the next frame right away while busy.
pub(crate) fn keep_awake(
    time: Res<Time<Real>>,
    mut input: PlayerInput,
    animations: Animations,
    mut last_input: Local<f32>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let now = time.elapsed_secs();
    if input.any() {
        *last_input = now;
    }
    if now - *last_input < AWAKE_AFTER_INPUT || animations.busy() {
        redraw.write(RequestRedraw);
    }
}
