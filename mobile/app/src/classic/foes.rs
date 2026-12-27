//! The health of those the player fights: the red bar of a boss at the top (`target.gfx`), and the floating one
//! over everybody else, green for what is left and red for what is lost.
use super::{cut, piece};
use crate::{
    fonts::Face,
    hud::{Color, Hud, Rect, WHITE},
    ui::Ui,
};
use glam::{Vec2, vec2};

/// The name of somebody the player fights.
pub const NAME: Color = [0.93, 0.08, 0.05, 1.0];

/// How large the bar of a boss is, on a screen so wide.
pub fn boss_size(wide: f32) -> Vec2 {
    /// (R) The original's bar has a third of the screen; here the name on it has to be read as well.
    const SHARE: f32 = 0.38;
    let wide = (wide * SHARE).clamp(240.0, 400.0);
    vec2(wide, 34.0)
}

/// The health of a boss (`target.gfx`): the dark frame, the red of what is left, and the name on it.
pub fn boss(ui: &mut Ui, rect: Rect, share: f32, name: &str) {
    let scale = rect.size().y / 32.0;
    let frame = cut([512.0, 32.0], [0.0; 2], [512.0, 32.0], [20.0, 0.0, 20.0, 0.0]);
    piece(ui, rect, "img2934379542335546416.dds", frame, scale, [0.04, 0.10, 0.25, 1.0]);
    let mut left = Rect { min: rect.min + vec2(6.5, 9.0) * scale, max: rect.max - vec2(6.5, 5.0) * scale };
    left.max.x = left.min.x + left.size().x * share.clamp(0.0, 1.0);
    if left.size().x > 1.0 {
        let bar = cut([512.0, 32.0], [0.0; 2], [512.0, 32.0], [8.0, 0.0, 8.0, 0.0]);
        piece(ui, left, "img11039472576079905136.dds", bar, scale, [0.75, 0.03, 0.03, 1.0]);
    }
    ui.line(rect.shrink(4.0 * scale), Face::Title, rect.size().y * 0.60, WHITE, name, 0.5);
}

/// The bar over somebody `far` metres away whose name begins at `at`, and the height of the letters of the name.
pub fn floating(at: Vec2, far: f32) -> (Rect, f32) {
    /// (R) At this distance it is as large as drawn; nearer it grows, and far away it can still be read.
    const NEAR: f32 = 9.0;
    let scale = (NEAR / far.max(1.0)).clamp(0.62, 1.25);
    let (size, em) = (vec2(128.0, 13.0) * scale, (20.0 * scale).max(13.0));
    let low = at.y - em * 0.62;
    (Rect::new(vec2(at.x - size.x * 0.5, low - size.y), size), em)
}

pub fn foe(hud: &mut Hud, rect: Rect, share: f32) {
    let r = |rect: &Rect| rect.size().y * 0.45;
    hud.rounded(rect, r(&rect), [0.05, 0.10, 0.03, 0.75]);
    let body = rect.shrink(1.0);
    let mut side = |rect: Rect, dark, light| {
        hud.rounded(rect, r(&rect), dark);
        // The light falls on it from above.
        let inner = rect.shrink(rect.size().y * 0.16);
        if inner.size().x > 1.0 {
            hud.rounded(Rect { max: vec2(inner.max.x, inner.min.y + inner.size().y * 0.62), ..inner }, r(&inner), light);
        }
    };
    let share = share.clamp(0.0, 1.0);
    if share < 1.0 {
        side(body, [0.55, 0.06, 0.03, 1.0], [0.86, 0.24, 0.15, 1.0]);
    }
    if share > 0.0 {
        let wide = (body.size().x * share).max(body.size().y * 0.6);
        side(Rect { max: vec2(body.min.x + wide, body.max.y), ..body }, [0.30, 0.52, 0.06, 1.0], [0.56, 0.80, 0.20, 1.0]);
    }
}
