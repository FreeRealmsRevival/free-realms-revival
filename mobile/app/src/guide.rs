//! When the round stick shows. It works wherever the left thumb comes down in the lower left; what is drawn only
//! follows the thumb, unless the player wants to see it always.
use crate::{input::{Disc, STICK_RADIUS}, worlds};
use glam::Vec2;
use std::path::PathBuf;

/// Beside the save: the player wants the stick always, and the player has walked with it.
const ALWAYS: &str = "stick.always";
const KNOWN: &str = "stick.known";
/// (R) How long it takes to fade once it is let go, and how long a new player sees where it is.
const FADE_S: f32 = 0.35;
const HINT_S: f32 = 60.0;

#[derive(Default)]
pub struct Guide {
    /// `None` before anybody looked.
    always: Option<bool>,
    known: Option<bool>,
    hinted: f32,
    last: (Vec2, Vec2),
    left: f32,
}

fn file(name: &str) -> Option<PathBuf> {
    worlds::folder().map(|folder| folder.join(name))
}

fn there(name: &str) -> bool {
    file(name).is_some_and(|file| file.exists())
}

fn mark(name: &str, on: bool) {
    let Some(file) = file(name) else { return };
    let done = if on { std::fs::write(file, "") } else { std::fs::remove_file(file) };
    if let Err(error) = done {
        log::warn!("{name} is not kept: {error}");
    }
}

impl Guide {
    pub fn always(&mut self) -> bool {
        *self.always.get_or_insert_with(|| there(ALWAYS))
    }

    pub fn set_always(&mut self, on: bool) {
        self.always = Some(on);
        mark(ALWAYS, on);
    }

    /// Once a frame, with where the stick is held.
    pub fn update(&mut self, held: Option<(Vec2, Vec2)>, walks: bool, testing: bool, dt: f32) {
        // A test's pictures are not about it.
        let known = *self.known.get_or_insert_with(|| testing || there(KNOWN));
        self.always();
        match held {
            Some(held) => (self.last, self.left) = (held, 1.0),
            None => self.left = (self.left - dt / FADE_S).max(0.0),
        }
        if !known && walks {
            self.hinted += dt;
            if held.is_some_and(|(_, offset)| offset.length() > STICK_RADIUS * 0.5) || self.hinted > HINT_S {
                self.known = Some(true);
                mark(KNOWN, true);
            }
        }
    }

    /// Where the stick is drawn, the way of the thumb on it, and how clearly.
    pub fn shown(&self, rest: Disc, steers: bool) -> Option<(Vec2, Vec2, f32)> {
        let quiet = if steers || self.always == Some(true) { 0.55 } else if self.known == Some(false) { 0.4 } else { 0.0 };
        if self.left > quiet {
            return Some((self.last.0, self.last.1, self.left));
        }
        (quiet > 0.0).then_some((rest.center, Vec2::ZERO, quiet))
    }
}
