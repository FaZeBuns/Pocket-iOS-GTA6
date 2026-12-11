// SPDX-License-Identifier: GPL-3.0-or-later
// Pocket-iOS change for LarpCity (larpcity/larp, GPL-3.0-or-later). See LICENSING.md.
//! Persistent save data for Vice Play Phone Arcade (high scores, levels, settings).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    /// Injects directly into GTA VI's 3D in-hand smartphone screen (with automatic HD fallback).
    InHand3D,
    /// Crisp high-contrast smartphone overlay aligned to the in-game phone position.
    InHandHd,
    /// Enlarged focused display (rotates to landscape for Geometry Dash!).
    BigFocus,
    /// iPhone Duo — foldable phone in Night Sky black. Folded portrait on the
    /// GTA VI 3D phone glass (Dynamic Island, dunes wallpaper); unfolded
    /// two-panel Duo with the real Night Sky back texture in the HD bezel.
    IphoneDuo,
}

impl DisplayMode {
    pub fn next(self) -> Self {
        match self {
            DisplayMode::InHand3D => DisplayMode::InHandHd,
            DisplayMode::InHandHd => DisplayMode::BigFocus,
            DisplayMode::BigFocus => DisplayMode::IphoneDuo,
            DisplayMode::IphoneDuo => DisplayMode::InHand3D,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::InHand3D => "3D PHONE",
            DisplayMode::InHandHd => "HD HAND",
            DisplayMode::BigFocus => "BIG VIEW",
            DisplayMode::IphoneDuo => "IPHONE DUO",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    #[serde(default = "default_display_mode")]
    pub display_mode: DisplayMode,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_volume")]
    pub volume_pct: u32,
    #[serde(default)]
    pub gd_best_normal: [u32; 3],
    #[serde(default)]
    pub gd_best_practice: [u32; 3],
    #[serde(default)]
    pub gd_best_normal_all: Vec<u32>,
    #[serde(default)]
    pub gd_best_practice_all: Vec<u32>,
    #[serde(default)]
    pub gd_coins: Vec<u8>,
    #[serde(default)]
    pub gd_total_attempts: u32,
    #[serde(default)]
    pub gd_skin: usize,
    #[serde(default)]
    pub gd_color: usize,
    #[serde(default)]
    pub gd_buns_godmode: bool,
    #[serde(default = "default_one_f32")]
    pub gd_buns_speed: f32,
    #[serde(default = "default_one_usize")]
    pub gd_buns_size_idx: usize,
    #[serde(default)]
    pub gd_stars: u32,
    #[serde(default)]
    pub gd_diamonds: u32,
    #[serde(default)]
    pub gd_orbs: u32,
    #[serde(default)]
    pub gd_max_save: bool,
    #[serde(default)]
    pub flappy_best: u32,
    #[serde(default)]
    pub flappy_games: u32,
    #[serde(default)]
    pub flappy_theme: usize,
    #[serde(default)]
    pub flappy_bird_skin: usize,
    #[serde(default = "default_true")]
    pub flappy_sound: bool,
    #[serde(default = "default_true")]
    pub flappy_new_birds: bool,
    #[serde(default = "default_true")]
    pub flappy_haptics: bool,
    #[serde(default)]
    pub flappy_adaptive_bg: bool,
    #[serde(default)]
    pub ss_best: u32,
    #[serde(default)]
    pub ss_best_distance: u32,
    #[serde(default)]
    pub ss_coins: u64,
    #[serde(default)]
    pub ss_runs: u32,
    #[serde(default = "default_ss_character")]
    pub ss_character: usize,
    #[serde(default = "default_ss_board")]
    pub ss_board: usize,
    #[serde(default)]
    pub ss_buns_godmode: bool,
    #[serde(default)]
    pub ss_buns_infinite_boards: bool,
    #[serde(default)]
    pub ss_buns_jetpack_forever: bool,
    #[serde(default = "default_one_f32")]
    pub ss_buns_speed: f32,
}

fn default_ss_character() -> usize {
    7
}

fn default_ss_board() -> usize {
    6
}

fn default_true() -> bool {
    true
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_one_usize() -> usize {
    1
}

fn default_display_mode() -> DisplayMode {
    DisplayMode::InHand3D
}

fn default_volume() -> u32 {
    65
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            display_mode: DisplayMode::InHandHd,
            muted: false,
            volume_pct: 65,
            gd_best_normal: [0; 3],
            gd_best_practice: [0; 3],
            gd_best_normal_all: vec![0; 7],
            gd_best_practice_all: vec![0; 7],
            gd_coins: vec![0; 7],
            gd_total_attempts: 0,
            gd_skin: 0,
            gd_color: 0,
            gd_buns_godmode: false,
            gd_buns_speed: 1.0,
            gd_buns_size_idx: 1,
            gd_stars: 0,
            gd_diamonds: 0,
            gd_orbs: 0,
            gd_max_save: false,
            flappy_best: 0,
            flappy_games: 0,
            flappy_theme: 1, // Vice Sunset default for GTA VI vibes!
            flappy_bird_skin: 0,
            flappy_sound: true,
            flappy_new_birds: true,
            flappy_haptics: true,
            flappy_adaptive_bg: false,
            ss_best: 0,
            ss_best_distance: 0,
            ss_coins: 0,
            ss_runs: 0,
            ss_character: 7, // the mod's seeded `rabbit`
            ss_board: 6,     // the mod's seeded `thunderbolt`
            ss_buns_godmode: false,
            ss_buns_infinite_boards: false,
            ss_buns_jetpack_forever: false,
            ss_buns_speed: 1.0,
        }
    }
}

impl SaveData {
    pub fn default_path() -> PathBuf {
        if let Ok(p) = std::env::var("VICTORY_PHONE_SAVE")
            && !p.is_empty()
        {
            return PathBuf::from(p);
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            return dir.join("phone_arcade_save.toml");
        }
        PathBuf::from("phone_arcade_save.toml")
    }

    pub fn load(path: &PathBuf) -> Self {
        let mut s: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        s.ensure_gd_arrays();
        s
    }

    pub fn ensure_gd_arrays(&mut self) {
        if self.gd_best_normal_all.len() < 7 {
            self.gd_best_normal_all.resize(7, 0);
            for i in 0..3 {
                self.gd_best_normal_all[i] = self.gd_best_normal_all[i].max(self.gd_best_normal[i]);
            }
        }
        if self.gd_best_practice_all.len() < 7 {
            self.gd_best_practice_all.resize(7, 0);
            for i in 0..3 {
                self.gd_best_practice_all[i] = self.gd_best_practice_all[i].max(self.gd_best_practice[i]);
            }
        }
        if self.gd_coins.len() < 7 {
            self.gd_coins.resize(7, 0);
        }
    }

    pub fn gd_normal(&self, idx: usize) -> u32 {
        self.gd_best_normal_all.get(idx).copied().unwrap_or_else(|| {
            if idx < 3 { self.gd_best_normal[idx] } else { 0 }
        })
    }

    pub fn gd_practice(&self, idx: usize) -> u32 {
        self.gd_best_practice_all.get(idx).copied().unwrap_or_else(|| {
            if idx < 3 { self.gd_best_practice[idx] } else { 0 }
        })
    }

    pub fn set_gd_normal(&mut self, idx: usize, pct: u32) {
        self.ensure_gd_arrays();
        if idx < self.gd_best_normal_all.len() && pct > self.gd_best_normal_all[idx] {
            self.gd_best_normal_all[idx] = pct;
        }
        if idx < 3 && pct > self.gd_best_normal[idx] {
            self.gd_best_normal[idx] = pct;
        }
    }

    pub fn set_gd_practice(&mut self, idx: usize, pct: u32) {
        self.ensure_gd_arrays();
        if idx < self.gd_best_practice_all.len() && pct > self.gd_best_practice_all[idx] {
            self.gd_best_practice_all[idx] = pct;
        }
        if idx < 3 && pct > self.gd_best_practice[idx] {
            self.gd_best_practice[idx] = pct;
        }
    }

    pub fn save(&self, path: &PathBuf) {
        if let Ok(text) = toml::to_string_pretty(self) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, text);
        }
    }
}
