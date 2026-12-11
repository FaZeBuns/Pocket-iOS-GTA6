// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! Vice Play — GTA VI In-Game Phone Arcade OS Shell & Smartphone Frame Renderer.
//!
//! Renders either:
//! - Full-bleed screen content (for direct injection into GTA VI's 3D phone screen RT)
//! - Crisp GTA VI smartphone hardware bezel + screen (for HD In-Hand & Big Focus modes)
//! - Subtle on-phone launcher notification pill when GTA VI's native phone is raised.

use std::path::PathBuf;

use crate::audio::{AudioEngine, MusicTrack, Sfx};
use crate::canvas::{Canvas, Color, Rect};
use crate::game::{GameCommand, GameInput, PhoneGame};
use crate::games::flappy_bird::FlappyBirdGame;
use crate::games::geometry_dash::GeometryDashGame;
use crate::games::subway_surf::SubwaySurfGame;
use crate::games::vphone_ios::VphoneIosGame;
use crate::storage::{DisplayMode, SaveData};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OsTab {
    Library,
    Controls,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ActiveView {
    Home,
    Playing(usize),
}

pub struct PhoneOs {
    games: Vec<Box<dyn PhoneGame>>,
    selected: usize,
    tab: OsTab,
    view: ActiveView,
    open: bool,
    save: SaveData,
    save_path: PathBuf,
    save_dirty: bool,
    audio: AudioEngine,
    time: f32,
    clock_hm: (u8, u8),
    gta_phone_up: bool,
    rt_3d_available: bool,
    toast_text: String,
    toast_timer: f32,
    screen_canvas: Canvas,
    bezel_canvas: Canvas,
    banner_canvas: Canvas,
}

impl PhoneOs {
    pub fn new(enable_audio: bool) -> Self {
        let save_path = SaveData::default_path();
        let save = SaveData::load(&save_path);
        let audio = AudioEngine::new(enable_audio);
        audio.set_muted(save.muted);
        audio.set_volume_pct(save.volume_pct);

        let games: Vec<Box<dyn PhoneGame>> = vec![Box::new(VphoneIosGame::new())];

        Self {
            games,
            selected: 0,
            tab: OsTab::Library,
            view: ActiveView::Home,
            open: false,
            save,
            save_path,
            save_dirty: false,
            audio,
            time: 0.0,
            clock_hm: (11, 42),
            gta_phone_up: false,
            rt_3d_available: false,
            toast_text: String::new(),
            toast_timer: 0.0,
            screen_canvas: Canvas::new(400, 700),
            bezel_canvas: Canvas::new(440, 820),
            banner_canvas: Canvas::new(360, 62),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        if self.open == open {
            return;
        }
        self.open = open;
        if open {
            self.audio.play(Sfx::UiOpen);
            if !self.games.is_empty() {
                self.selected = 0;
                self.view = ActiveView::Playing(0);
                self.games[0].on_enter(&self.audio, &self.save);
            }
        } else {
            if let ActiveView::Playing(idx) = self.view {
                self.games[idx].on_exit(&self.audio);
                self.view = ActiveView::Home;
            }
            self.audio.set_music(MusicTrack::None, false);
            self.audio.play(Sfx::UiBack);
            self.flush_save();
        }
    }

    pub fn toggle_open(&mut self) {
        self.set_open(!self.open);
    }

    pub fn open_game_by_index(&mut self, idx: usize) {
        if idx >= self.games.len() {
            return;
        }
        self.open = true;
        self.selected = idx;
        self.view = ActiveView::Playing(idx);
        self.games[idx].on_enter(&self.audio, &self.save);
    }

    pub fn display_mode(&self) -> DisplayMode {
        self.save.display_mode
    }

    pub fn cycle_display_mode(&mut self) {
        self.save.display_mode = self.save.display_mode.next();
        self.save_dirty = true;
        self.audio.play(Sfx::UiTap);
        let label = self.save.display_mode.label();
        self.show_toast(&format!("DISPLAY: {label}"));
        self.flush_save();
    }

    pub fn toggle_mute(&mut self) {
        let muted = self.audio.toggle_mute();
        self.save.muted = muted;
        self.save_dirty = true;
        self.show_toast(if muted { "AUDIO MUTED" } else { "AUDIO ON" });
        self.flush_save();
    }

    pub fn set_gta_state(&mut self, clock_hm: (u8, u8), phone_up: bool, rt_3d_available: bool) {
        self.clock_hm = clock_hm;
        self.gta_phone_up = phone_up;
        self.rt_3d_available = rt_3d_available;
        for g in &mut self.games {
            g.set_clock(clock_hm);
        }
    }

    pub fn wants_landscape(&self) -> bool {
        if self.save.display_mode != DisplayMode::BigFocus {
            return false;
        }
        match self.view {
            ActiveView::Playing(idx) => self.games[idx].is_landscape(),
            ActiveView::Home => false,
        }
    }

    /// True ONLY when Vice Play is open and actively inside a game that runs in
    /// 3D landscape smartphone mode (Geometry Dash, or a landscape iOS 27 app).
    pub fn is_landscape_active(&self) -> bool {
        if !self.open {
            return false;
        }
        match self.view {
            ActiveView::Playing(idx) => self.games[idx].is_landscape(),
            ActiveView::Home => false,
        }
    }

    /// True when Vice Play is open and actively inside the live headless iOS 27 VM
    /// (so full keyboard typing goes straight to iOS instead of WASD/Backspace shortcuts).
    pub fn is_vphone_active(&self) -> bool {
        if !self.open {
            return false;
        }
        match self.view {
            ActiveView::Playing(idx) => self.games[idx].meta().id == "vphone_ios27",
            ActiveView::Home => false,
        }
    }

    pub fn save_data(&self) -> &SaveData {
        &self.save
    }

    pub fn show_toast(&mut self, msg: &str) {
        self.toast_text = msg.to_owned();
        self.toast_timer = 2.2;
    }

    pub fn play_ui_tap(&self) {
        self.audio.play(Sfx::UiTap);
    }

    /// Shared vertical metrics for the Vice Play library shelf so rendering and
    /// pointer hit-testing always agree, for any number of installed games.
    fn library_metrics(&self, ch: f32, s: f32) -> (f32, f32, f32, f32) {
        let n = self.games.len().max(1) as f32;
        let top = ch * 0.225;
        let bottom = ch * 0.865;
        let slot_h = ch * 0.10;
        let gap = 10.0 * s;
        let card_h = ((bottom - top - slot_h - gap * (n + 1.0)) / n).max(92.0);
        (top, card_h, gap, slot_h)
    }

    fn library_card(&self, i: usize, cw: f32, ch: f32, s: f32) -> Rect {
        let (top, card_h, gap, _) = self.library_metrics(ch, s);
        Rect::new(
            16.0 * s,
            top + i as f32 * (card_h + gap),
            cw - 32.0 * s,
            card_h,
        )
    }

    fn flush_save(&mut self) {
        if self.save_dirty {
            self.save.save(&self.save_path);
            self.save_dirty = false;
        }
    }

    pub fn update(&mut self, dt: f32, input: &GameInput) {
        let dt = dt.clamp(0.0, 0.12);
        self.time += dt;
        self.toast_timer = (self.toast_timer - dt).max(0.0);

        if !self.open {
            return;
        }

        match self.view {
            ActiveView::Playing(idx) => {
                let prev_best_flappy = self.save.flappy_best;
                let prev_flappy_games = self.save.flappy_games;
                let prev_flappy_settings = (
                    self.save.flappy_sound,
                    self.save.flappy_new_birds,
                    self.save.flappy_haptics,
                    self.save.flappy_adaptive_bg,
                );
                let prev_gd = (
                    self.save.gd_best_normal,
                    self.save.gd_best_normal_all.clone(),
                    self.save.gd_best_practice_all.clone(),
                    self.save.gd_coins.clone(),
                    self.save.gd_skin,
                    self.save.gd_color,
                    self.save.gd_buns_godmode,
                    self.save.gd_buns_speed.to_bits(),
                    self.save.gd_buns_size_idx,
                    self.save.gd_max_save,
                );
                let prev_ss = (
                    self.save.ss_best,
                    self.save.ss_best_distance,
                    self.save.ss_coins,
                    self.save.ss_runs,
                    self.save.ss_character,
                    self.save.ss_board,
                    self.save.ss_buns_godmode,
                    self.save.ss_buns_infinite_boards,
                    self.save.ss_buns_jetpack_forever,
                    self.save.ss_buns_speed.to_bits(),
                    self.save.muted,
                );
                let cmd = self.games[idx].update(dt, input, &self.audio, &mut self.save);
                if self.save.flappy_best != prev_best_flappy
                    || self.save.flappy_games != prev_flappy_games
                    || (
                        self.save.flappy_sound,
                        self.save.flappy_new_birds,
                        self.save.flappy_haptics,
                        self.save.flappy_adaptive_bg,
                    ) != prev_flappy_settings
                    || (
                        self.save.gd_best_normal,
                        self.save.gd_best_normal_all.clone(),
                        self.save.gd_best_practice_all.clone(),
                        self.save.gd_coins.clone(),
                        self.save.gd_skin,
                        self.save.gd_color,
                        self.save.gd_buns_godmode,
                        self.save.gd_buns_speed.to_bits(),
                        self.save.gd_buns_size_idx,
                        self.save.gd_max_save,
                    ) != prev_gd
                    || (
                        self.save.ss_best,
                        self.save.ss_best_distance,
                        self.save.ss_coins,
                        self.save.ss_runs,
                        self.save.ss_character,
                        self.save.ss_board,
                        self.save.ss_buns_godmode,
                        self.save.ss_buns_infinite_boards,
                        self.save.ss_buns_jetpack_forever,
                        self.save.ss_buns_speed.to_bits(),
                        self.save.muted,
                    ) != prev_ss
                {
                    self.save_dirty = true;
                    self.flush_save();
                }
                if cmd == GameCommand::ExitToLibrary {
                    self.set_open(false);
                }
            }
            ActiveView::Home => {
                if input.back_pressed {
                    if self.tab != OsTab::Library {
                        self.tab = OsTab::Library;
                        self.audio.play(Sfx::UiBack);
                    } else {
                        self.set_open(false);
                    }
                    return;
                }

                // Bottom dock clicks
                if input.pointer_clicked
                    && let Some((px, py)) = input.pointer
                {
                    if py > 0.88 {
                        if px < 0.25 {
                            self.tab = OsTab::Library;
                            self.audio.play(Sfx::UiTap);
                        } else if px < 0.50 {
                            self.tab = OsTab::Controls;
                            self.audio.play(Sfx::UiTap);
                        } else if px < 0.75 {
                            self.tab = OsTab::Settings;
                            self.audio.play(Sfx::UiTap);
                        } else {
                            self.toggle_mute();
                        }
                        return;
                    }
                    // Close button top-right
                    if py < 0.11 && px > 0.80 {
                        self.set_open(false);
                        return;
                    }
                }

                match self.tab {
                    OsTab::Library => {
                        if input.up_pressed || input.left_pressed {
                            self.selected =
                                (self.selected + self.games.len() - 1) % self.games.len();
                            self.audio.play(Sfx::UiTap);
                        }
                        if input.down_pressed || input.right_pressed {
                            self.selected = (self.selected + 1) % self.games.len();
                            self.audio.play(Sfx::UiTap);
                        }
                        if input.alt_pressed {
                            self.cycle_display_mode();
                        }
                        let mut launch_idx = if input.action_pressed {
                            Some(self.selected)
                        } else {
                            None
                        };
                        if input.pointer_clicked
                            && let Some((_, py)) = input.pointer
                        {
                            let cw = self.screen_canvas.width as f32;
                            let ch = self.screen_canvas.height as f32;
                            let s = (cw / 400.0).clamp(0.75, 1.8);
                            for i in 0..self.games.len() {
                                let card = self.library_card(i, cw, ch, s);
                                if py * ch >= card.y && py * ch <= card.y + card.h {
                                    launch_idx = Some(i);
                                    break;
                                }
                            }
                        }
                        if let Some(idx) = launch_idx
                            && idx < self.games.len()
                        {
                            self.selected = idx;
                            self.audio.play(Sfx::UiOpen);
                            self.view = ActiveView::Playing(idx);
                            self.games[idx].on_enter(&self.audio, &self.save);
                        }
                    }
                    OsTab::Controls => {
                        if input.action_pressed || input.left_pressed || input.right_pressed {
                            self.tab = OsTab::Library;
                            self.audio.play(Sfx::UiTap);
                        }
                    }
                    OsTab::Settings => {
                        if input.action_pressed || input.left_pressed || input.right_pressed {
                            self.cycle_display_mode();
                        }
                        if input.alt_pressed {
                            self.toggle_mute();
                        }
                        if input.pointer_clicked
                            && let Some((_, py)) = input.pointer
                        {
                            if (0.24..0.38).contains(&py) {
                                self.cycle_display_mode();
                            } else if (0.40..0.54).contains(&py) {
                                self.toggle_mute();
                            } else if (0.56..0.70).contains(&py) {
                                let next_vol = match self.save.volume_pct {
                                    0..=30 => 65,
                                    31..=75 => 100,
                                    _ => 25,
                                };
                                self.save.volume_pct = next_vol;
                                self.audio.set_volume_pct(next_vol);
                                self.save_dirty = true;
                                self.audio.play(Sfx::UiTap);
                                self.flush_save();
                            }
                        }
                    }
                }
            }
        }
    }

    /// Renders just the active screen content (for direct 3D phone screen RT injection
    /// or inside the HD smartphone bezel).
    pub fn render_screen(&mut self, width: u32, height: u32) -> &Canvas {
        self.screen_canvas.resize(width, height);
        match self.view {
            ActiveView::Playing(idx) => {
                self.games[idx].render(&mut self.screen_canvas, &self.save);
            }
            ActiveView::Home => {
                self.render_home_screen();
            }
        }

        // Never paint the fake iPhone Duo matte bezel over active games or the
        // native 3D GTA VI smartphone glass (it cropped the edges & zoomed UI).
        if false && self.save.display_mode == DisplayMode::IphoneDuo {
            // The host suppresses GTA VI's own 3D phone body mesh (silver
            // bezel / speaker / home button) while this mode is active, so
            // this thick Night Sky frame painted into the glass IS the
            // Duo's front: bezel-less black frame, Dynamic Island on top.
            let cw = self.screen_canvas.width as f32;
            let ch = self.screen_canvas.height as f32;
            let s = (cw / 400.0).clamp(0.75, 1.8);
            let side = cw * 0.035;
            let end = ch * 0.037;
            // Night Sky matte frame: vertical gradient bands over the
            // already-rendered screen content (content stays in the window).
            let top_c = crate::duo_assets::NIGHT_SKY_TOP;
            let bot_c = crate::duo_assets::NIGHT_SKY_BOTTOM;
            self.screen_canvas.fill_gradient_v(Rect::new(0.0, 0.0, side, ch), top_c, bot_c);
            self.screen_canvas.fill_gradient_v(Rect::new(cw - side, 0.0, side, ch), top_c, bot_c);
            self.screen_canvas.fill_gradient_v(Rect::new(0.0, 0.0, cw, end), top_c, bot_c);
            self.screen_canvas.fill_gradient_v(Rect::new(0.0, ch - end, cw, end), top_c, bot_c);
            // Glass rim highlight around the screen window.
            self.screen_canvas.stroke_rounded_rect(
                Rect::new(side, end, cw - side * 2.0, ch - end * 2.0),
                12.0 * s,
                1.4,
                Color::rgba(255,255,255,52),
            );
            self.screen_canvas.stroke_rounded_rect(
                Rect::new(side + 1.5, end + 1.5, cw - side * 2.0 - 3.0, ch - end * 2.0 - 3.0),
                11.0 * s,
                1.0,
                Color::rgba(0,0,0,190),
            );
            // Dynamic Island pill (top centre of the frame, like the real Duo).
            let pill_w = cw * 0.24;
            let pill_h = end * 0.42;
            let pill = Rect::new(cw * 0.5 - pill_w * 0.5, end * 0.29, pill_w, pill_h);
            self.screen_canvas.fill_rounded_rect(pill, pill_h * 0.5, Color::rgb(3, 4, 7));
            self.screen_canvas.fill_circle(pill.x + pill.w - pill_h * 0.45, pill.y + pill.h * 0.5, pill_h * 0.16, Color::rgb(30, 44, 70));
            self.screen_canvas.draw_text_centered("IPHONE DUO - NIGHT SKY", cw * 0.5, ch - end * 0.62, 1.05 * s, Color::rgba(200,208,224,150));
        }

        // Toast pill at top if active
        if self.toast_timer > 0.01 && !self.toast_text.is_empty() {
            let cw = self.screen_canvas.width as f32;
            let s = (cw / 400.0).clamp(0.75, 1.8);
            let a = (self.toast_timer.min(0.4) / 0.4 * 235.0) as u8;
            let toast_y = if self.save.display_mode == DisplayMode::IphoneDuo { 84.0 } else { 46.0 };
            let pill = Rect::new(cw * 0.16, toast_y * s, cw * 0.68, 28.0 * s);
            self.screen_canvas
                .fill_rounded_rect(pill, 14.0 * s, Color::rgba(14, 18, 32, a));
            self.screen_canvas.stroke_rounded_rect(
                pill,
                14.0 * s,
                1.5,
                Color::rgba(255, 110, 198, a),
            );
            self.screen_canvas.draw_text_centered(
                &self.toast_text,
                cw * 0.5,
                pill.y + 8.0 * s,
                1.6 * s,
                Color::rgba(255, 255, 255, a),
            );
        }

        &self.screen_canvas
    }

    /// Renders the complete GTA VI smartphone (sleek titanium/white bezel, speaker,
    /// camera, rounded screen glass, home pill) with the active screen inside.
    /// Returns `(&Canvas, screen_rect_in_bezel_pixels)`.
    pub fn render_phone_bezel(&mut self, screen_w: u32, screen_h: u32) -> (&Canvas, Rect) {
        let landscape = screen_w > screen_h;
        let duo = self.save.display_mode == DisplayMode::IphoneDuo && !landscape;
        let pad_side = 16u32;
        let pad_end = 42u32;
        let (total_w, total_h, sx, sy) = if duo {
            // Unfolded iPhone Duo: back panel (left) + screen panel (right),
            // hinge in the middle — like the photo in the user's screenshot.
            (screen_w * 2 + 64, screen_h + 84, screen_w + 32, 42)
        } else if landscape {
            (
                screen_w + pad_end * 2,
                screen_h + pad_side * 2,
                pad_end,
                pad_side,
            )
        } else {
            (
                screen_w + pad_side * 2,
                screen_h + pad_end * 2,
                pad_side,
                pad_end,
            )
        };

        self.render_screen(screen_w, screen_h);
        self.bezel_canvas.resize(total_w, total_h);
        self.bezel_canvas.clear(Color::TRANSPARENT);

        if duo {
            let fw = total_w as f32;
            let fh = total_h as f32;
            // Night Sky black unfolded body.
            let body = Rect::new(2.0, 2.0, fw - 4.0, fh - 4.0);
            self.bezel_canvas.fill_rounded_gradient_v(body, 28.0, crate::duo_assets::NIGHT_SKY_TOP, crate::duo_assets::NIGHT_SKY_BOTTOM);
            self.bezel_canvas.stroke_rounded_rect(body, 28.0, 2.5, Color::rgba(255,255,255,90));
            self.bezel_canvas.stroke_rounded_rect(body.inset(2.5), 26.0, 1.5, Color::rgba(0,0,0,180));
            // Left panel: real Night Sky back texture from the product photo,
            // with a crisp camera plateau drawn on top (dual lenses + flash).
            let back_r = Rect::new(14.0, 14.0, screen_w as f32 + 4.0, screen_h as f32 + 56.0);
            let sp = crate::duo_assets::duo_sprites();
            self.bezel_canvas.blit_sprite_in_rounded_rect(&sp.back, back_r, 18.0);
            self.bezel_canvas.fill_rounded_rect(back_r, 18.0, Color::rgba(10,11,15,40));
            // Camera plateau (top-left, like the photo).
            let plat = Rect::new(back_r.x + 16.0, back_r.y + 16.0, 92.0, 44.0);
            self.bezel_canvas.fill_rounded_rect(plat, 22.0, Color::rgb(16,18,24));
            self.bezel_canvas.stroke_rounded_rect(plat, 22.0, 1.5, Color::rgba(255,255,255,60));
            for (lx, ly) in [(28.0, 22.0), (64.0, 22.0)] {
                let cx = plat.x + lx; let cy = plat.y + ly;
                self.bezel_canvas.fill_circle(cx, cy, 12.0, Color::rgb(6,8,12));
                self.bezel_canvas.stroke_circle(cx, cy, 12.0, 2.0, Color::rgba(255,255,255,70));
                self.bezel_canvas.fill_circle(cx, cy, 5.0, Color::rgb(20,30,52));
                self.bezel_canvas.fill_circle(cx - 2.0, cy - 2.0, 1.8, Color::rgb(90,140,220));
            }
            self.bezel_canvas.fill_circle(plat.x + plat.w - 14.0, plat.y + plat.h * 0.5, 4.0, Color::rgb(210,205,180));
            // Hinge crease between the two panels (back right edge -> screen left edge).
            let hinge_x = back_r.x + back_r.w + 6.0;
            self.bezel_canvas.fill_rect(Rect::new(hinge_x, 10.0, 4.0, fh - 20.0), Color::rgba(0,0,0,170));
            self.bezel_canvas.fill_rect(Rect::new(hinge_x + 4.0, 10.0, 1.5, fh - 20.0), Color::rgba(255,255,255,28));
            self.bezel_canvas.draw_text_centered("IPHONE DUO - NIGHT SKY", fw * 0.25, fh - 28.0, 1.5, Color::rgba(200,208,224,170));
            // Glass recess behind the right (screen) panel.
            let glass = Rect::new(sx as f32 - 3.0, sy as f32 - 3.0, screen_w as f32 + 6.0, screen_h as f32 + 6.0);
            self.bezel_canvas.fill_rounded_rect(glass, 14.0, Color::rgb(10, 12, 18));
        }

        let fw = total_w as f32;
        let fh = total_h as f32;
        let outer = Rect::new(2.0, 2.0, fw - 4.0, fh - 4.0);

        if !duo {
        // Realistic GTA VI pearl-white / brushed titanium smartphone body (matches fpg1.png!)
        self.bezel_canvas.fill_rounded_gradient_v(
            outer,
            34.0,
            Color::rgb(236, 232, 228),
            Color::rgb(198, 194, 192),
        );
        self.bezel_canvas.stroke_rounded_rect(
            outer,
            34.0,
            2.5,
            Color::rgba(255, 255, 255, 210),
        );
        self.bezel_canvas.stroke_rounded_rect(
            outer.inset(2.5),
            32.0,
            1.5,
            Color::rgba(40, 42, 54, 160),
        );

        // Dark inner glass recess
        let glass = Rect::new(
            sx as f32 - 3.0,
            sy as f32 - 3.0,
            screen_w as f32 + 6.0,
            screen_h as f32 + 6.0,
        );
        self.bezel_canvas
            .fill_rounded_rect(glass, 14.0, Color::rgb(10, 12, 18));

        // Earpiece speaker + front selfie camera + bottom home bar
        if !landscape {
            self.bezel_canvas.fill_rounded_rect(
                Rect::new(fw * 0.5 - 32.0, 18.0, 64.0, 6.0),
                3.0,
                Color::rgb(42, 44, 52),
            );
            self.bezel_canvas
                .fill_circle(fw * 0.5 + 48.0, 21.0, 5.0, Color::rgb(26, 30, 44));
            self.bezel_canvas
                .fill_circle(fw * 0.5 + 47.0, 20.0, 2.0, Color::rgb(78, 130, 220));
            // Bottom home pill on chin
            self.bezel_canvas.fill_rounded_rect(
                Rect::new(fw * 0.5 - 26.0, fh - 24.0, 52.0, 7.0),
                3.5,
                Color::rgb(64, 66, 74),
            );
        } else {
            // Left earpiece + right home bar in landscape!
            self.bezel_canvas.fill_rounded_rect(
                Rect::new(18.0, fh * 0.5 - 32.0, 6.0, 64.0),
                3.0,
                Color::rgb(42, 44, 52),
            );
            self.bezel_canvas
                .fill_circle(21.0, fh * 0.5 - 48.0, 5.0, Color::rgb(26, 30, 44));
            self.bezel_canvas.fill_rounded_rect(
                Rect::new(fw - 24.0, fh * 0.5 - 26.0, 7.0, 52.0),
                3.5,
                Color::rgb(64, 66, 74),
            );
        }
        }

        // Blit screen pixels into the bezel cutout
        let dst_w = total_w as usize;
        let src_w = screen_w as usize;
        for y in 0..screen_h as usize {
            let src_row = y * src_w * 4;
            let dst_row = ((sy as usize + y) * dst_w + sx as usize) * 4;
            self.bezel_canvas.pixels[dst_row..dst_row + src_w * 4]
                .copy_from_slice(&self.screen_canvas.pixels[src_row..src_row + src_w * 4]);
        }

        // Subtle glass rim reflection around screen
        self.bezel_canvas.stroke_rounded_rect(
            Rect::new(sx as f32, sy as f32, screen_w as f32, screen_h as f32),
            6.0,
            1.5,
            Color::rgba(255, 255, 255, 45),
        );

        let screen_rect = Rect::new(sx as f32, sy as f32, screen_w as f32, screen_h as f32);
        (&self.bezel_canvas, screen_rect)
    }

    /// Renders the transparent `512x1024` native GTA VI 4x4 home-screen overlay
    /// containing ONLY our custom "Vice Play" circular app icon in open slot
    /// Row 3 Col 2 (`cx=307.9, cy=725.5`, `rx=37.5, ry=42.0` -> 1:1 circle on
    /// the 3D smartphone glass!), plus GTA VI's native white selection ring and
    /// bottom `"Vice Play"` pill when highlighted.
    pub fn render_home_icon_overlay(&mut self, focused: bool) -> &Canvas {
        self.banner_canvas.resize(512, 1024);
        self.banner_canvas.clear(Color::TRANSPARENT);

        let cx = 307.9f32;
        let cy = 725.5f32;
        let rx = 37.5f32;
        let ry = 42.0f32;

        // Subtle icon drop shadow matching GTA VI's 14 native icons
        self.banner_canvas.fill_ellipse(
            cx,
            cy + 4.0,
            rx + 1.2,
            ry + 1.5,
            Color::rgba(0, 0, 0, 88),
        );

        // Sleek Pocket-iOS sky-blue -> deep-indigo gradient app icon disc
        self.banner_canvas.fill_ellipse_gradient_v(
            cx,
            cy,
            rx,
            ry,
            Color::rgb(52, 168, 255),
            Color::rgb(68, 56, 224),
        );
        // Subtle inner glossy highlight ring
        self.banner_canvas.stroke_ellipse(
            cx,
            cy,
            rx - 1.2,
            ry - 1.4,
            1.6,
            Color::rgba(255, 255, 255, 110),
        );

        // Clean white iPhone silhouette + Dynamic Island notch (aspect-compensated 1.12x vertically!)
        let ay = 1.12f32;
        let pw = 28.0f32;
        let ph = 46.0 * ay;
        let phone_r = Rect::new(cx - pw * 0.5, cy - ph * 0.5, pw, ph);
        self.banner_canvas
            .fill_rounded_rect(phone_r, 6.5, Color::WHITE);
        let screen_r = Rect::new(
            phone_r.x + 2.6,
            phone_r.y + 3.0 * ay,
            phone_r.w - 5.2,
            phone_r.h - 6.0 * ay,
        );
        self.banner_canvas.fill_rounded_gradient_v(
            screen_r,
            4.5,
            Color::rgb(26, 36, 82),
            Color::rgb(12, 16, 40),
        );
        // Dynamic Island pill at top of mini iPhone
        self.banner_canvas.fill_rounded_rect(
            Rect::new(cx - 5.0, screen_r.y + 2.4 * ay, 10.0, 2.8 * ay),
            1.4,
            Color::rgb(4, 6, 12),
        );
        // "iOS" badge centered inside the mini iPhone screen
        self.banner_canvas.draw_text_centered(
            "iOS",
            cx,
            cy - 4.0 * ay,
            1.55,
            Color::rgb(190, 232, 255),
        );
        // Home indicator bar at bottom of mini iPhone
        self.banner_canvas.fill_rounded_rect(
            Rect::new(cx - 5.5, screen_r.y + screen_r.h - 3.6 * ay, 11.0, 1.8 * ay),
            0.9,
            Color::rgba(255, 255, 255, 185),
        );

        if focused {
            // Native GTA VI crisp white selection ring (`rx=43.5, ry=48.8`)
            self.banner_canvas.stroke_ellipse(
                cx,
                cy,
                43.5,
                48.8,
                5.4,
                Color::rgba(0, 0, 0, 90),
            );
            self.banner_canvas.stroke_ellipse(
                cx,
                cy,
                43.5,
                48.8,
                3.2,
                Color::WHITE,
            );

            // Native GTA VI bottom app name pill (`cx=256, y=853..917, h=64`)
            let pill = Rect::new(108.0, 853.0, 296.0, 64.0);
            self.banner_canvas
                .fill_rounded_rect(pill, 32.0, Color::rgba(46, 50, 58, 248));
            self.banner_canvas.stroke_rounded_rect(
                pill,
                32.0,
                1.8,
                Color::rgba(198, 208, 224, 155),
            );
            self.banner_canvas.draw_text_centered(
                "POCKET-iOS",
                256.0,
                873.0,
                3.0,
                Color::WHITE,
            );
        }

        &self.banner_canvas
    }

    /// Renders a sleek compact launcher banner (kept for compatibility/tests).
    pub fn render_launcher_banner(&mut self) -> &Canvas {
        self.banner_canvas.resize(360, 64);
        self.banner_canvas.clear(Color::TRANSPARENT);
        let r = Rect::new(2.0, 2.0, 356.0, 60.0);
        self.banner_canvas.fill_rounded_gradient_v(
            r,
            16.0,
            Color::rgba(22, 16, 46, 236),
            Color::rgba(14, 18, 36, 240),
        );
        self.banner_canvas
            .stroke_rounded_rect(r, 16.0, 2.0, Color::rgb(255, 92, 188));

        // Mini neon gamepad app icon
        let icon = Rect::new(12.0, 12.0, 40.0, 40.0);
        self.banner_canvas.fill_rounded_gradient_v(
            icon,
            10.0,
            Color::rgb(255, 76, 178),
            Color::rgb(78, 120, 255),
        );
        self.banner_canvas
            .draw_text_centered("VP", icon.x + 20.0, icon.y + 13.0, 2.1, Color::WHITE);

        self.banner_canvas.draw_text_shadow(
            "VICE PLAY ARCADE",
            64.0,
            14.0,
            2.1,
            Color::WHITE,
            Color::BLACK,
        );
        self.banner_canvas.draw_text(
            "F6 / Y  •  GD  •  FLAPPY  •  SUBWAY SURF",
            64.0,
            37.0,
            1.06,
            Color::rgb(138, 238, 255),
        );
        &self.banner_canvas
    }

    fn render_home_screen(&mut self) {
        let cw = self.screen_canvas.width as f32;
        let ch = self.screen_canvas.height as f32;
        let s = (cw / 400.0).clamp(0.75, 1.8);

        if self.save.display_mode == DisplayMode::IphoneDuo {
            // Real unfolded-Duo dunes wallpaper cropped from the product photo.
            let sp = crate::duo_assets::duo_sprites();
            self.screen_canvas.blit_sprite_centered(&sp.wallpaper, cw * 0.5, ch * 0.5, cw / sp.wallpaper.width as f32, ch / sp.wallpaper.height as f32, 1.0);
            // Darken so the library cards stay readable over the photo.
            self.screen_canvas.fill_rect(Rect::new(0.0, 0.0, cw, ch), Color::rgba(8, 10, 18, 72));
        } else {
        // Vice City glassmorphic dark wallpaper gradient
        self.screen_canvas.fill_gradient_v(
            Rect::new(0.0, 0.0, cw, ch),
            Color::rgb(26, 16, 56),
            Color::rgb(10, 14, 30),
        );
        }
        // Ambient Miami neon glow orbs
        let pulse = (self.time * 1.4).sin() * 0.5 + 0.5;
        self.screen_canvas.fill_circle(
            cw * 0.85,
            ch * 0.14,
            cw * 0.36,
            Color::rgba(255, 72, 178, (28.0 + pulse * 14.0) as u8),
        );
        self.screen_canvas.fill_circle(
            cw * 0.14,
            ch * 0.78,
            cw * 0.34,
            Color::rgba(56, 210, 255, (24.0 + (1.0 - pulse) * 14.0) as u8),
        );

        // ---- STATUS BAR (GTA VI live clock + 5G + Wi-Fi + Battery) ----
        let (h24, min) = self.clock_hm;
        let ampm = if h24 >= 12 { "PM" } else { "AM" };
        let h12 = match h24 % 12 {
            0 => 12,
            v => v,
        };
        let clock_str = format!("{h12}:{min:02} {ampm}");
        self.screen_canvas
            .draw_text(&clock_str, 16.0 * s, 12.0 * s, 1.7 * s, Color::WHITE);

        // 5G + Signal Bars + Battery
        let rx = cw - 16.0 * s;
        // Battery icon
        self.screen_canvas.stroke_rounded_rect(
            Rect::new(rx - 26.0 * s, 12.0 * s, 22.0 * s, 12.0 * s),
            3.0 * s,
            1.5,
            Color::WHITE,
        );
        self.screen_canvas.fill_rect(
            Rect::new(rx - 23.5 * s, 14.5 * s, 16.0 * s, 7.0 * s),
            Color::rgb(96, 245, 134),
        );
        self.screen_canvas.fill_rect(
            Rect::new(rx - 3.0 * s, 15.0 * s, 2.5 * s, 6.0 * s),
            Color::WHITE,
        );
        // Signal bars
        for i in 0..4 {
            let bh = (4.0 + i as f32 * 2.5) * s;
            self.screen_canvas.fill_rect(
                Rect::new(
                    rx - 52.0 * s + i as f32 * 5.0 * s,
                    24.0 * s - bh,
                    3.2 * s,
                    bh,
                ),
                Color::WHITE,
            );
        }
        self.screen_canvas
            .draw_text_right("5G", rx - 58.0 * s, 13.0 * s, 1.5 * s, Color::rgb(138, 238, 255));

        // ---- HEADER ----
        self.screen_canvas.draw_text_shadow(
            "VICE PLAY",
            18.0 * s,
            42.0 * s,
            3.1 * s,
            Color::WHITE,
            Color::rgba(255, 72, 178, 160),
        );
        self.screen_canvas.draw_text(
            "LEONIDA PHONE ARCADE",
            18.0 * s,
            70.0 * s,
            1.45 * s,
            Color::rgb(255, 148, 214),
        );

        // Close pill top-right
        let close_r = Rect::new(cw - 64.0 * s, 44.0 * s, 48.0 * s, 24.0 * s);
        self.screen_canvas
            .fill_rounded_rect(close_r, 12.0 * s, Color::rgba(255, 255, 255, 30));
        self.screen_canvas.draw_text_centered(
            "X",
            close_r.x + close_r.w * 0.5,
            close_r.y + 6.0 * s,
            1.7 * s,
            Color::WHITE,
        );

        // ---- ACTIVE TAB CONTENT ----
        match self.tab {
            OsTab::Library => {
                self.screen_canvas.draw_text(
                    &format!("INSTALLED GAMES ({})", self.games.len()),
                    18.0 * s,
                    ch * 0.19,
                    1.55 * s,
                    Color::rgb(176, 188, 218),
                );

                // Game Cards (layout shared with the pointer hit-test above)
                let card_x = 16.0 * s;
                let card_w = cw - 32.0 * s;
                let (list_top, card_h, card_gap, slot_h) = self.library_metrics(ch, s);
                let cards: Vec<Rect> = (0..self.games.len())
                    .map(|i| {
                        Rect::new(
                            card_x,
                            list_top + i as f32 * (card_h + card_gap),
                            card_w,
                            card_h,
                        )
                    })
                    .collect();
                for (i, game) in self.games.iter().enumerate() {
                    let meta = game.meta();
                    let card = cards[i];
                    let sel = i == self.selected;

                    self.screen_canvas.fill_rounded_gradient_v(
                        card,
                        18.0 * s,
                        if sel {
                            Color::rgba(46, 36, 94, 242)
                        } else {
                            Color::rgba(24, 24, 52, 220)
                        },
                        Color::rgba(16, 20, 42, 238),
                    );
                    self.screen_canvas.stroke_rounded_rect(
                        card,
                        18.0 * s,
                        if sel { 2.8 * s } else { 1.4 * s },
                        if sel {
                            Color::rgb(255, 108, 202)
                        } else {
                            Color::rgba(255, 255, 255, 45)
                        },
                    );

                    // App Icon
                    let icon_sz = (card_h * 0.66).min(86.0 * s);
                    let icon_r = Rect::new(
                        card.x + 14.0 * s,
                        card.y + (card.h - icon_sz) * 0.5,
                        icon_sz,
                        icon_sz,
                    );
                    game.draw_icon(&mut self.screen_canvas, icon_r);

                    // Title + Genre + Stats
                    let tx = icon_r.x + icon_r.w + 14.0 * s;
                    self.screen_canvas.draw_text_shadow(
                        meta.title,
                        tx,
                        card.y + 16.0 * s,
                        (2.1 * s).min((card.w - icon_sz - 40.0 * s) / 82.0),
                        Color::WHITE,
                        Color::BLACK,
                    );
                    self.screen_canvas.draw_text(
                        meta.genre,
                        tx,
                        card.y + 38.0 * s,
                        1.35 * s,
                        meta.accent_top,
                    );
                    let summary = game.summary_line(&self.save);
                    self.screen_canvas.draw_text(
                        &summary,
                        tx,
                        card.y + 56.0 * s,
                        1.30 * s,
                        Color::rgb(186, 198, 224),
                    );

                    // Glowing PLAY button pill
                    let play_r = Rect::new(
                        tx,
                        card.y + card.h - 34.0 * s,
                        84.0 * s,
                        24.0 * s,
                    );
                    self.screen_canvas.fill_rounded_gradient_v(
                        play_r,
                        12.0 * s,
                        meta.accent_top,
                        meta.accent_bottom,
                    );
                    self.screen_canvas.draw_text_centered(
                        "PLAY >",
                        play_r.x + play_r.w * 0.5,
                        play_r.y + 6.0 * s,
                        1.55 * s,
                        Color::WHITE,
                    );

                    // Top-right score badge
                    let badge = game.badge_text(&self.save);
                    let bw = self.screen_canvas.text_width(&badge, 1.35 * s) + 14.0 * s;
                    let br = Rect::new(card.x + card.w - bw - 12.0 * s, card.y + 12.0 * s, bw, 20.0 * s);
                    self.screen_canvas.fill_rounded_rect(
                        br,
                        10.0 * s,
                        Color::rgba(255, 255, 255, 26),
                    );
                    self.screen_canvas.draw_text_centered(
                        &badge,
                        br.x + br.w * 0.5,
                        br.y + 5.0 * s,
                        1.35 * s,
                        Color::rgb(255, 232, 128),
                    );
                }

                // Extensible Library Slot Card
                let slot_y = list_top + self.games.len() as f32 * (card_h + card_gap);
                let slot_r = Rect::new(card_x, slot_y, card_w, slot_h);
                self.screen_canvas.fill_rounded_rect(
                    slot_r,
                    16.0 * s,
                    Color::rgba(20, 24, 46, 155),
                );
                self.screen_canvas.stroke_rounded_rect(
                    slot_r,
                    16.0 * s,
                    1.5,
                    Color::rgba(130, 150, 210, 80),
                );
                self.screen_canvas.draw_text_centered(
                    "+ CUSTOM GAME LIBRARY READY",
                    cw * 0.5,
                    slot_r.y + slot_r.h * 0.25,
                    1.55 * s,
                    Color::rgb(138, 224, 255),
                );
                self.screen_canvas.draw_text_centered(
                    "ENTER / SPACE / A : PLAY   •   B / ESC : HOME",
                    cw * 0.5,
                    slot_r.y + slot_r.h * 0.58,
                    1.28 * s,
                    Color::rgb(185, 195, 220),
                );
            }
            OsTab::Controls => {
                let panel = Rect::new(16.0 * s, ch * 0.20, cw - 32.0 * s, ch * 0.63);
                self.screen_canvas
                    .fill_rounded_rect(panel, 18.0 * s, Color::rgba(18, 22, 46, 220));
                self.screen_canvas.stroke_rounded_rect(
                    panel,
                    18.0 * s,
                    1.8,
                    Color::rgb(78, 218, 255),
                );
                self.screen_canvas.draw_text_centered(
                    "CONTROLS GUIDE",
                    cw * 0.5,
                    panel.y + 18.0 * s,
                    2.1 * s,
                    Color::rgb(138, 238, 255),
                );
                let rows = [
                    ("UP / B / DPAD UP", "PULL OUT 3D PHONE"),
                    ("F6 / PAD Y", "QUICK OPEN VICE PLAY"),
                    ("ARROWS / DPAD", "NAVIGATE GRID & GAMES"),
                    ("SPACE / ENTER / A", "SELECT / JUMP / FLAP"),
                    ("LEFT / RIGHT", "SWITCH LANES (SUBWAY SURF)"),
                    ("DOWN / S / DPAD DN", "ROLL UNDER (SUBWAY SURF)"),
                    ("Z / X (PAD X)", "CHECKPOINT / THEME / HOVERBOARD"),
                    ("Z / X", "BUNS MOD MENU"),
                    ("P / START", "PAUSE GAME"),
                    ("M", "MUTE / UNMUTE SFX"),
                    ("ESC / BACK / B", "BACK / EXIT APP"),
                ];
                for (idx, (k, desc)) in rows.iter().enumerate() {
                    let y = panel.y + 54.0 * s + idx as f32 * 36.0 * s;
                    self.screen_canvas
                        .draw_text(k, panel.x + 14.0 * s, y, 1.45 * s, Color::rgb(255, 220, 108));
                    self.screen_canvas.draw_text_right(
                        desc,
                        panel.x + panel.w - 14.0 * s,
                        y,
                        1.35 * s,
                        Color::WHITE,
                    );
                }
            }
            OsTab::Settings => {
                let rows = [
                    (
                        "3D PHONE DISPLAY",
                        self.save.display_mode.label().to_owned(),
                        "512X1024 LIVE RT",
                    ),
                    (
                        "SOUND AUDIO",
                        if self.save.muted { "MUTED".to_owned() } else { "ENABLED".to_owned() },
                        "PRESS M OR ENTER",
                    ),
                    (
                        "MUSIC & SFX VOL",
                        format!("{}%", self.save.volume_pct),
                        "PRESS LEFT/RIGHT",
                    ),
                ];
                for (i, (title, val, hint)) in rows.iter().enumerate() {
                    let r = Rect::new(
                        16.0 * s,
                        ch * 0.24 + i as f32 * (ch * 0.16),
                        cw - 32.0 * s,
                        ch * 0.13,
                    );
                    self.screen_canvas
                        .fill_rounded_rect(r, 16.0 * s, Color::rgba(22, 26, 54, 225));
                    self.screen_canvas.stroke_rounded_rect(
                        r,
                        16.0 * s,
                        1.6,
                        Color::rgba(255, 112, 198, 130),
                    );
                    self.screen_canvas
                        .draw_text(title, r.x + 16.0 * s, r.y + 16.0 * s, 1.75 * s, Color::WHITE);
                    self.screen_canvas.draw_text(
                        hint,
                        r.x + 16.0 * s,
                        r.y + 42.0 * s,
                        1.30 * s,
                        Color::rgb(164, 178, 210),
                    );
                    self.screen_canvas.draw_text_right(
                        val,
                        r.x + r.w - 16.0 * s,
                        r.y + 24.0 * s,
                        1.95 * s,
                        Color::rgb(112, 244, 255),
                    );
                }
            }
        }

        // ---- BOTTOM DOCK ----
        let dock_h = ch * 0.105;
        let dock_y = ch - dock_h;
        self.screen_canvas
            .fill_rect(Rect::new(0.0, dock_y, cw, dock_h), Color::rgba(10, 12, 26, 235));
        self.screen_canvas
            .fill_rect(Rect::new(0.0, dock_y, cw, 1.5), Color::rgba(255, 255, 255, 40));

        let tabs = [
            ("GAMES", self.tab == OsTab::Library),
            ("KEYS", self.tab == OsTab::Controls),
            ("OPTS", self.tab == OsTab::Settings),
            (if self.save.muted { "MUTE" } else { "SFX" }, !self.save.muted),
        ];
        let seg_w = cw / 4.0;
        for (i, (label, active)) in tabs.iter().enumerate() {
            let cx = seg_w * (i as f32 + 0.5);
            if *active && i < 3 {
                self.screen_canvas.fill_rounded_rect(
                    Rect::new(i as f32 * seg_w + 8.0 * s, dock_y + 8.0 * s, seg_w - 16.0 * s, dock_h - 16.0 * s),
                    12.0 * s,
                    Color::rgba(255, 86, 188, 65),
                );
            }
            self.screen_canvas.draw_text_centered(
                label,
                cx,
                dock_y + dock_h * 0.36,
                1.65 * s,
                if *active {
                    Color::WHITE
                } else {
                    Color::rgb(142, 154, 184)
                },
            );
        }
    }
}
