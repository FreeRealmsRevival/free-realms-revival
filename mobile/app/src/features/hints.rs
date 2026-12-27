//! How to walk, look around and zoom, shown once at the very first start.
use crate::{
    feature::{Feature, Game},
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    input::{Disc, Mode},
    ui::{GAP, ROW, TEXT, Ui},
    worlds,
};
use glam::Vec2;
use std::path::PathBuf;

/// Beside the save while the hints have been read.
const FILE: &str = "hints.seen";
const HINTS: [(&str, &str); 3] = [
    ("Walk", "left thumb on the round stick"),
    ("Look around", "drag anywhere else"),
    ("Zoom", "two fingers apart or together"),
];
const PADS: [(&str, &str); 3] = [
    ("Walk", "left stick"),
    ("Look around", "right stick"),
    ("Everything else", "the menu button"),
];
const LINE: f32 = 22.0;

#[derive(Default)]
pub struct Hints {
    /// Whether they are still to be read; `None` before anybody looked.
    due: Option<bool>,
}

fn file() -> Option<PathBuf> {
    worlds::folder().map(|folder| folder.join(FILE))
}

impl Feature for Hints {
    fn name(&self) -> &'static str {
        "hints"
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        let fingers = game.input.touched || cfg!(any(target_os = "ios", target_os = "android"));
        // A test's pictures are not about them.
        if !fingers || game.desk.testing || game.desk.mode() != Mode::Walk || game.desk.goals || game.desk.screens.beside() {
            return;
        }
        if !*self.due.get_or_insert_with(|| file().is_some_and(|file| !file.exists())) {
            return;
        }
        // Closer together where a small phone has no other room, and to the controls.
        let place = |line: f32, pad: f32, reach: f32| {
            let around = |disc: Disc| Rect::around(disc.center, Vec2::splat(reach * disc.radius));
            let [stick, jump, act] = [ui.screen.stick_rest(), ui.screen.jump(), ui.screen.act()].map(around);
            // With the name of who stands near, over the action.
            let controls = [stick, jump, Rect { min: act.min - Vec2::new(60.0, 44.0), ..act }];
            let size = Vec2::new(330.0f32.min(ui.safe().size().x), HINTS.len() as f32 * line + GAP + ROW + 2.0 * pad);
            let room = ui.free_room(&controls, size)?;
            Some((Rect::around(room.center(), size), line, pad))
        };
        let Some((frame, line, pad)) = place(LINE, 12.0, 2.4).or_else(|| place(19.0, 9.0, 2.0)) else { return };
        ui.panel(frame);
        let mut body = frame.shrink(pad);
        for (what, how) in if ui.pad().is_some() { PADS } else { HINTS } {
            let mut row = body.top(line);
            ui.line(row.left(116.0), Face::Bold, TEXT, GOLD, what, 0.0);
            ui.line(row, Face::Body, TEXT, WHITE, how, 0.0);
        }
        body.top(GAP);
        // The button says what a tap does; anywhere on the panel does it.
        let pressed = ui.main(body, "Got it");
        if ui.tapped(frame) || pressed {
            self.due = Some(false);
            if let Some(Err(error)) = file().map(|file| std::fs::write(file, "")) {
                log::warn!("the hints will show again: {error}");
            }
        }
    }
}
