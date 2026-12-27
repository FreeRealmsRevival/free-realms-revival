//! The original's big window (`inventory.gfx`): an orange rim with vines, sunken panels in it, a strip over the
//! list, the slot of an item. Where a picture is missing, a plain box in its colour stands there.
use super::{cut, piece, stretched};
use crate::{
    fonts::Face,
    hud::{Color, GOLD, Rect, WHITE},
    icons::Icon,
    look,
    ui::{GAP, ROW, TEXT, Ui},
};
use glam::{Vec2, vec2};

const NIGHT: Color = [0.13, 0.21, 0.37, 1.0];
const SUNKEN: Color = [0.18, 0.32, 0.52, 1.0];
const LINE: Color = [0.35, 0.50, 0.74, 0.55];

/// A picture as high as the box, whose curved rims keep their shape; `side` texels at the left and right are not
/// stretched across, or, if they are all of it, squeezed together.
fn whole(ui: &mut Ui, rect: Rect, file: &str, size: [f32; 2], side: [f32; 2], plain: Color) {
    let half = size[1] * 0.5;
    piece(ui, rect, file, cut(size, [0.0; 2], size, [side[0], half, side[1], half]), rect.size().y / size[1], plain);
}

/// Over the whole screen or a part of it: the money at the left, the title in the middle, the wooden X at the
/// right. The room inside, and whether the X was pressed.
pub fn window(ui: &mut Ui, rect: Rect, title: &str, coins: &str) -> (Rect, bool) {
    ui.block(rect);
    whole(ui, rect, "img10914970474104458708.dds", [1024.0; 2], [205.0, 195.0], NIGHT);
    let texel = rect.size().y / 1024.0;
    let corner = vec2(rect.max.x - 57.0 * texel, rect.min.y + 56.0 * texel);
    let closed = ui.touch(Rect::around(corner - vec2(2.0, -2.0), Vec2::splat(ROW)), "Close", |ui, down| {
        let place = Rect::around(corner, Vec2::splat(30.0));
        let wood = if down { "img11950071648848095649.dds" } else { "img8674242904727870235.dds" };
        piece(ui, place, wood, cut([32.0; 2], [1.0; 2], [31.0; 2], [6.0; 4]), 1.0, [0.80, 0.68, 0.52, 1.0]);
        let shadow = std::mem::replace(&mut ui.hud.shadow, false);
        ui.line(place, Face::Title, 21.0, look::DARK, "X", 0.5);
        ui.hud.shadow = shadow;
    });
    let mut body = Rect { min: rect.min + vec2(40.0, 20.0) * texel, max: rect.max - vec2(40.0, 62.0) * texel };
    let mut head = body.top(34.0);
    ui.line(Rect { min: vec2(rect.min.x, head.min.y), max: vec2(rect.max.x, head.max.y) }, Face::Title, 20.0, GOLD, title, 0.5);
    head.left(10.0);
    let coin = head.left(17.0);
    ui.icon(Rect::around(coin.center(), Vec2::splat(17.0)), &Icon::file("img12473035450386780269.dds"));
    head.left(5.0);
    ui.line(head, Face::Bold, TEXT, WHITE, coins, 0.0);
    (body, closed)
}

/// The column of the kinds; the room for them.
pub fn kinds(ui: &mut Ui, rect: Rect) -> Rect {
    whole(ui, rect, "img17449491484666008176.dds", [256.0, 512.0], [128.0; 2], SUNKEN);
    Rect { min: rect.min + vec2(4.0, 12.0), max: rect.max - vec2(4.0, 5.0) }
}

/// A row of that column. Where it is as narrow as high, only the picture shows.
pub fn kind(ui: &mut Ui, rect: Rect, icon: &Icon, label: &str, chosen: bool) -> bool {
    ui.touch(rect, label, |ui, down| {
        if chosen {
            piece(ui, rect.shrink(1.0), "img8567112406523235702.dds", cut([256.0, 32.0], [2.0, 2.0], [254.0, 28.0], [6.0; 4]), 1.0, [0.38, 0.71, 0.96, 1.0]);
        } else if down {
            ui.hud.rounded(rect.shrink(1.0), 4.0, [0.0, 0.0, 0.0, 0.25]);
        }
        ui.hud.rounded(Rect { min: vec2(rect.min.x + 2.0, rect.max.y - 1.0), ..rect }, 0.0, LINE);
        let mut rest = rect;
        let named = rect.size().x > rect.size().y * 1.6;
        let place = if named { rest.left(ROW - 6.0) } else { rest };
        ui.icon(Rect::around(place.center(), Vec2::splat(30.0)), icon);
        if named {
            rest.left(3.0);
            ui.line(rest, Face::Title, 15.0, WHITE, label, 0.0);
        }
    })
}

/// What the list fades into, see [`Ui::soft`].
pub const DEEP: Color = [0.075, 0.18, 0.36, 1.0];

/// The panel of the list, with the strip that names its columns; the room under that.
pub fn sheet(ui: &mut Ui, rect: Rect, name: &str, end: &str) -> Rect {
    whole(ui, rect, "img1067232233962086589.dds", [1024.0, 512.0], [512.0; 2], SUNKEN);
    let mut body = Rect { min: rect.min + vec2(7.0, 14.0), max: rect.max - 7.0 };
    let strip = body.top(24.0);
    body.top(4.0);
    piece(ui, strip, "img16147193291891365999.dds", cut([512.0, 32.0], [0.0; 2], [512.0, 32.0], [18.0, 0.0, 18.0, 0.0]), 24.0 / 32.0, NIGHT);
    let mut words = strip.shrink(2.0);
    words.left(ROW + GAP);
    ui.line(words.right(48.0), Face::Title, 14.0, GOLD, end, 0.5);
    ui.line(words, Face::Title, 14.0, GOLD, name, 0.0);
    body
}

/// The ground of a row in that list: every other one is lit from the left.
pub fn shade(ui: &mut Ui, rect: Rect, odd: bool, chosen: bool, down: bool) {
    if chosen || down {
        ui.hud.rounded(rect.shrink(1.0), 5.0, [0.07, 0.15, 0.32, 0.95]);
    } else if odd {
        stretched(ui, rect.shrink(1.0), "img11909323723439719877.dds", false);
    }
}

/// The panel at the right that tells of one item.
pub fn card(ui: &mut Ui, rect: Rect) -> Rect {
    ui.hud.rounded(rect, rect.size().y * 0.04, [0.42, 0.58, 0.82, 0.9]);
    whole(ui, rect.shrink(1.5), "img4950390258280685282.dds", [256.0, 512.0], [28.0, 28.0], SUNKEN);
    rect.shrink(8.0)
}

/// The dark frame of an item's picture.
pub fn slot(ui: &mut Ui, rect: Rect, icon: &Icon) {
    ui.hud.rounded(rect.shrink(rect.size().x * 0.06), 4.0, [0.10, 0.16, 0.26, 0.85]);
    ui.icon(rect.shrink(rect.size().x * 0.12), icon);
    stretched(ui, rect, "img11169300529469039376.dds", false);
}

/// The green button of the card.
pub fn green(ui: &mut Ui, rect: Rect, label: &str, on: bool) -> bool {
    let draw = |ui: &mut Ui, down: bool| {
        let file = match (on, down) {
            (false, _) => "img1072426237781027723.dds",
            (_, true) => "img3823693707280150728.dds",
            _ => "img13290329020667210060.dds",
        };
        piece(ui, rect, file, cut([64.0; 2], [1.0; 2], [62.0; 2], [14.0; 4]), 0.6, [0.25, 0.50, 0.18, 1.0]);
        let color = if on { WHITE } else { [1.0, 1.0, 1.0, 0.6] };
        ui.line(rect.shrink(4.0), Face::Title, 17.0, color, label, 0.5);
    };
    if on {
        return ui.touch(rect, label, draw);
    }
    draw(ui, false);
    ui.cover(rect);
    false
}
