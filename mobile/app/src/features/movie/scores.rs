//! The High Scores of a game on somebody's server, in place of the start window's story and goals.
use crate::{
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    ui::{FAINT, TEXT, Ui},
    worlds,
};
use freerealms_net::{
    Score, high_scores,
    wire::{minigame::kind, server::name_filter::star},
};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const ROW: f32 = 28.0;
const CUP: Icon = Icon::Image(505);

/// The board, once it is there.
pub struct Scores {
    timed: bool,
    answer: Receiver<Result<Vec<Score>, String>>,
    page: Option<Result<Vec<Score>, String>>,
}

impl Scores {
    /// Ask the server the player visits. `None` in the own world, where nobody else plays.
    pub fn ask(game: i32, kind: i32) -> Option<Self> {
        let server = worlds::visiting()?.ip();
        // (R) A race is about the time; the server keeps points for the others.
        let timed = kind == kind::RACING;
        let (send, answer) = channel();
        let ask = move || drop(send.send(high_scores(server, game, timed)));
        std::thread::Builder::new().name("high-scores".into()).spawn(ask).ok()?;
        Some(Self { timed, answer, page: None })
    }

    pub fn draw(&mut self, ui: &mut Ui, body: Rect) {
        if self.page.is_none() {
            self.page = match self.answer.try_recv() {
                Ok(page) => Some(page),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("no answer".into())),
            };
            if let Some(Err(error)) = &self.page {
                log::info!("{error}");
            }
        }
        let rows = match &self.page {
            None => return ui.empty(body, &CUP, "Getting the high scores..."),
            Some(Err(_)) => return ui.empty(body, &CUP, "This server isn't showing high scores right now."),
            Some(Ok(rows)) if rows.is_empty() => return ui.empty(body, &CUP, "Nobody has a high score yet. Be the first!"),
            Some(Ok(rows)) => rows,
        };
        ui.list("movie.scores", body, rows.len(), ROW, |ui, i, mut row| {
            let score = &rows[i];
            let color = if score.mine { GOLD } else { WHITE };
            ui.line(row.left(44.0), Face::Bold, TEXT, FAINT, &score.rank.to_string(), 0.5);
            let value = if self.timed { super::lifecycle::time(score.value.min(i32::MAX as u32) as i32) } else { points(score.value) };
            ui.line(row.right(120.0), Face::Bold, TEXT, color, &value, 1.0);
            ui.text(row, color, &star(&score.name));
        });
    }
}

/// With a comma at every thousand, as in the original.
fn points(value: u32) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[test]
fn points_have_a_comma_at_every_thousand() {
    assert_eq!([0, 999, 1000, 1_234_567].map(points), ["0", "999", "1,000", "1,234,567"]);
}
