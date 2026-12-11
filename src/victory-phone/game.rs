// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! Extensible Phone Game Cartridge API for Vice Play Library.
//!
//! Every custom game in the GTA VI Phone Arcade implements `PhoneGame` so new
//! titles can be plugged straight into the library shelf without changing the OS.

use crate::audio::AudioEngine;
use crate::canvas::{Canvas, Color, Rect};
use crate::storage::SaveData;

/// Unified frame input from keyboard, mouse, and Xbox/PlayStation controller.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameInput {
    pub up_pressed: bool,
    pub down_pressed: bool,
    pub left_pressed: bool,
    pub right_pressed: bool,
    /// Primary gameplay button (Space / Up / W / Enter / LMB / Gamepad A / RT).
    pub action_pressed: bool,
    pub action_down: bool,
    /// Secondary action (Z / X / Gamepad X — Practice checkpoint / Theme switch).
    pub alt_pressed: bool,
    /// Back / Esc / Backspace / RMB / Gamepad B.
    pub back_pressed: bool,
    /// Pause (P / Start).
    pub pause_pressed: bool,
    /// Pointer in normalized screen space `0.0..=1.0`, when hovering inside the phone screen.
    pub pointer: Option<(f32, f32)>,
    pub pointer_down: bool,
    pub pointer_clicked: bool,
    /// Mouse scroll wheel delta (positive = scroll up / zoom in, negative = scroll down / zoom out).
    pub wheel_delta: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameCommand {
    Continue,
    ExitToLibrary,
}

#[derive(Clone, Copy, Debug)]
pub struct GameMeta {
    pub id: &'static str,
    pub title: &'static str,
    pub genre: &'static str,
    pub accent_top: Color,
    pub accent_bottom: Color,
    pub prefers_landscape_in_focus: bool,
}

pub trait PhoneGame: Send {
    fn meta(&self) -> GameMeta;
    fn is_landscape(&self) -> bool {
        self.meta().prefers_landscape_in_focus
    }
    fn summary_line(&self, save: &SaveData) -> String;
    fn badge_text(&self, save: &SaveData) -> String;
    fn on_enter(&mut self, audio: &AudioEngine, save: &SaveData);
    fn on_exit(&mut self, audio: &AudioEngine);
    fn set_clock(&mut self, _clock_hm: (u8, u8)) {}
    fn update(
        &mut self,
        dt: f32,
        input: &GameInput,
        audio: &AudioEngine,
        save: &mut SaveData,
    ) -> GameCommand;
    fn render(&self, canvas: &mut Canvas, save: &SaveData);
    fn draw_icon(&self, canvas: &mut Canvas, rect: Rect);
}
