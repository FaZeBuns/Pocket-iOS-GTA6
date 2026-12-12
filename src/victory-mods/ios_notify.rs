// SPDX-License-Identifier: GPL-3.0-or-later
//! Show notifications from Pocket-iOS as in-game popups.
//!
//! The Pocket-iOS launcher runs `scripts\ios_notifications.py --watch`, which
//! appends one line per iOS notification to a small text file:
//!
//! ```text
//! Discord|Ada: are you on
//! ```
//!
//! This module reads the new lines and shows each one with
//! [`crate::pedpool::notify`], so a message still reaches the player while the
//! in-game phone is in his pocket. The popup is skipped while the phone is up:
//! the player can read the real banner on the phone then.
//!
//! The file is `%LOCALAPPDATA%\VIctory\ios_notifications.txt`, or the path in
//! `POCKET_IOS_NOTIFY` when the launcher sets it.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Mutex, Once};
use std::time::Duration;

/// True when the file is a raw picture with the shape of a banner: much wider
/// than tall. A full phone screen is taller than wide, so it is refused here and
/// the popup shows its words instead of a huge picture.
fn banner_shaped(path: &str) -> bool {
    let mut head = [0u8; 8];
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    if file.read_exact(&mut head).is_err() {
        return false;
    }
    let w = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let h = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    h > 20 && w >= 2 * h
}

/// Split one line into app, text and picture path: `app|text` or
/// `app|text|path`. The watcher keeps `|` out of the two first fields.
fn split_line(line: &str) -> (String, String, String) {
    let mut fields = line.splitn(3, '|');
    let app = fields.next().unwrap_or("").trim().to_owned();
    let body = fields.next().unwrap_or("").trim().to_owned();
    let shot = fields.next().unwrap_or("").trim().to_owned();
    (app, body, shot)
}

static START: Once = Once::new();

/// The last notification: its popup text, and the banner picture for it.
static LAST: Mutex<Option<(String, String)>> = Mutex::new(None);

/// The banner picture for this popup, when the launcher grabbed one.
pub fn shot_for(text: &str) -> Option<String> {
    let slot = LAST.lock().ok()?;
    match slot.as_ref() {
        Some((stored, path)) if stored == text && !path.is_empty() => Some(path.clone()),
        _ => None,
    }
}

/// Start the watcher thread once. Safe to call from a draw path.
pub fn start() {
    START.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("pocket-ios-notify".to_owned())
            .spawn(watch);
    });
}

fn notify_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("POCKET_IOS_NOTIFY") {
        if !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    }
    let local = std::env::var("LOCALAPPDATA").ok()?;
    Some(PathBuf::from(local).join("VIctory").join("ios_notifications.txt"))
}

fn watch() {
    let Some(path) = notify_path() else {
        return;
    };
    let mut offset = 0u64;
    let mut primed = false;
    let mut last_text = String::new();
    let mut last_at = std::time::Instant::now() - Duration::from_secs(60);
    loop {
        std::thread::sleep(Duration::from_millis(600));
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        // A new or shorter file means the launcher started a fresh session.
        if meta.len() < offset {
            offset = 0;
            primed = true;
        }
        if !primed {
            // Everything already in the file is old.
            offset = meta.len();
            primed = true;
            continue;
        }
        if meta.len() == offset {
            continue;
        }
        let Ok(mut file) = std::fs::File::open(&path) else {
            continue;
        };
        if file.seek(SeekFrom::Start(offset)).is_err() {
            continue;
        }
        let mut fresh = Vec::new();
        for line in BufReader::new(&mut file).lines().map_while(Result::ok) {
            let line = line.trim().to_owned();
            if !line.is_empty() {
                fresh.push(line);
            }
        }
        offset = meta.len();
        for line in fresh {
            if crate::phone_bridge::phone_is_up() {
                // The player is looking at the phone: no popup needed.
                continue;
            }
            let (app, body, shot) = split_line(&line);
            let text = if !app.is_empty() && !body.is_empty() {
                format!("{app}: {body}")
            } else {
                line.clone()
            };
            // The same words again in 20 s are the same popup. iOS rewrites a
            // record as it is read, and an old watcher could write it twice.
            let now = std::time::Instant::now();
            if text == last_text && now.duration_since(last_at) < Duration::from_secs(20) {
                continue;
            }
            last_text = text.clone();
            last_at = now;
            let shot = if banner_shaped(&shot) { shot } else { String::new() };
            if let Ok(mut slot) = LAST.lock() {
                *slot = Some((text.clone(), shot));
            }
            crate::pedpool::notify(text);
            // Let one popup finish before the next one replaces it.
            std::thread::sleep(Duration::from_millis(1300));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{banner_shaped, shot_for, split_line, LAST};

    #[test]
    fn only_a_wide_picture_is_a_banner() {
        let dir = std::env::temp_dir();
        let wide = dir.join("pio_wide_test.rgba");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&836u32.to_le_bytes());
        bytes.extend_from_slice(&194u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        std::fs::write(&wide, &bytes).unwrap();
        assert!(banner_shaped(wide.to_str().unwrap()));

        let tall = dir.join("pio_tall_test.rgba");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&860u32.to_le_bytes());
        bytes.extend_from_slice(&1864u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        std::fs::write(&tall, &bytes).unwrap();
        assert!(!banner_shaped(tall.to_str().unwrap()));
        assert!(!banner_shaped("C:\\no\\such\\file.rgba"));
        let _ = std::fs::remove_file(&wide);
        let _ = std::fs::remove_file(&tall);
    }

    #[test]
    fn line_with_a_picture() {
        let (app, body, shot) = split_line("Notify Test|Ada: are you on|C:\\x\\1.rgba");
        assert_eq!(app, "Notify Test");
        assert_eq!(body, "Ada: are you on");
        assert_eq!(shot, "C:\\x\\1.rgba");
    }

    #[test]
    fn line_without_a_picture() {
        let (app, body, shot) = split_line("Clock|Timer");
        assert_eq!(app, "Clock");
        assert_eq!(body, "Timer");
        assert_eq!(shot, "");
    }

    #[test]
    fn a_picture_belongs_to_its_own_text() {
        *LAST.lock().unwrap() = Some(("Notify Test: Ada: are you on".to_owned(), "C:\\x\\1.rgba".to_owned()));
        assert_eq!(
            shot_for("Notify Test: Ada: are you on").as_deref(),
            Some("C:\\x\\1.rgba")
        );
        assert!(shot_for("Clock: Timer").is_none());
    }
}
