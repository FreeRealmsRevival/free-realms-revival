//! The original's big window (`inventory.gfx`): an orange rim with vines, sunken panels in it, a strip over the
//! list, the slot of an item. Where a picture is missing, a plain box in its colour stands there.
use super::{cut, piece, stretched};
use crate::{
    classic,
    fonts::Face,
    hud::{Color, GOLD, Rect, WHITE},
    icons::Icon,
    look,
    ui::{GAP, ROW, TEXT, Ui},
};
use glam::{Vec2, vec2};

const NIGHT: Color = [0.13, 0.21, 0.37, 1.0];
const SUNKEN: Color = [0.18, 0.32, 0.52, 1.0];
pub const COIN: &str = "img12473035450386780269.dds";
const LINE: Color = [0.35, 0.50, 0.74, 0.55];

/// A picture as high as the box, whose curved rims keep their shape; `side` texels at the left and right are not
/// stretched across, or, if they are all of it, squeezed together.
fn whole(ui: &mut Ui, rect: Rect, file: &str, size: [f32; 2], side: [f32; 2], plain: Color) {
    let half = size[1] * 0.5;
    piece(ui, rect, file, cut(size, [0.0; 2], size, [side[0], half, side[1], half]), rect.size().y / size[1], plain);
}

/// The wooden X around this place, with room for a finger.
pub fn cross(ui: &mut Ui, corner: Vec2) -> bool {
    ui.touch(Rect::around(corner - vec2(2.0, -2.0), Vec2::splat(ROW)), "Close", |ui, down| {
        let place = Rect::around(corner, Vec2::splat(30.0));
        let wood = if down { "img11950071648848095649.dds" } else { "img8674242904727870235.dds" };
        piece(ui, place, wood, cut([32.0; 2], [1.0; 2], [31.0; 2], [6.0; 4]), 1.0, [0.80, 0.68, 0.52, 1.0]);
        plainly(ui, |ui| ui.line(place, Face::Title, 21.0, look::DARK, "X", 0.5));
    })
}

/// Dark words on a light ground have no shadow.
pub fn plainly(ui: &mut Ui, write: impl FnOnce(&mut Ui)) {
    let shadow = std::mem::replace(&mut ui.hud.shadow, false);
    write(ui);
    ui.hud.shadow = shadow;
}

/// The big windows of the original, each for its own kind of thing.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// Dark, with an orange rim and vines: the bag, jobs, quests, games.
    Vine,
    /// Blue, with a silver crest at the top around this picture: the options, the houses.
    Crest(Icon),
    /// Blue, with a high round top for this picture: trading.
    Dome(Icon),
    /// Blue, with a golden ribbon and stars: what one has won.
    Stars,
    /// Purple, with an orange title and this picture in its corner: friends and chat.
    Social(Icon),
}

/// A money: its picture and how much of it.
pub type Purse<'a> = Option<(Icon, &'a str)>;

/// Coins.
pub fn coins(amount: &str) -> Purse<'_> {
    Some((Icon::file(COIN), amount))
}

/// The window in its frame, with the wooden X at the right; the room inside, and whether the X was pressed.
pub fn framed(ui: &mut Ui, frame: &Frame, rect: Rect, title: &str) -> (Rect, bool) {
    ui.block(rect);
    let high = rect.size().y;
    match frame {
        Frame::Vine => window(ui, rect, title, None),
        Frame::Social(icon) => {
            let (words, mut body) = classic::side_panel(ui, Rect { min: rect.min + vec2(0.0, 6.0), max: rect.max - vec2(6.0, 0.0) }, icon);
            ui.line(Rect { min: vec2(words.min.x + 60.0, words.min.y), max: words.max - vec2(ROW, 0.0) }, Face::Title, 17.0, WHITE, title, 0.0);
            body.top(6.0);
            (body, cross(ui, vec2(rect.max.x - 20.0, rect.min.y + 24.0)))
        }
        Frame::Crest(icon) | Frame::Dome(icon) => {
            let crest = matches!(frame, Frame::Crest(_));
            // The crest keeps its shape in the middle: only what lies beside it is stretched.
            let (file, size, side) = if crest { ("img10332024976223254540.dds", 1024.0, [70.0, 190.0]) } else { ("img7032295591758454858.dds", 512.0, [50.0, 135.0]) };
            let half = size * 0.5;
            let (mut far, near) = (rect, rect.size().x * 0.5);
            let left = far.left(near);
            let part = |from: f32, to: f32, edges| cut([size; 2], [from, 0.0], [to, size], edges);
            piece(ui, left, file, part(0.0, half, [side[0], half, side[1], half]), high / size, SUNKEN);
            piece(ui, far, file, part(half, size, [side[1], half, side[0], half]), high / size, SUNKEN);
            let (at, wide) = if crest { (0.052, 0.075) } else { (0.075, 0.12) };
            ui.icon(Rect::around(vec2(rect.center().x, rect.min.y + at * high), Vec2::splat(wide * high)), icon);
            let mut body = Rect { min: rect.min + vec2(0.035 * high, 0.125 * high), max: rect.max - vec2(0.035 * high, 0.06 * high) };
            let closed = cross(ui, vec2(rect.max.x - 24.0, rect.min.y + 0.125 * high + 6.0));
            let head = body.top(26.0);
            heading(ui, rect, head, rect.max.x - 50.0, title, None);
            (body, closed)
        }
        Frame::Stars => {
            whole(ui, rect, "img14664375351154498140.dds", [512.0; 2], [150.0, 150.0], SUNKEN);
            let ribbon = Rect { min: rect.min + vec2(0.2 * high, 0.012 * high), max: vec2(rect.max.x - 0.2 * high, rect.min.y + 0.14 * high) };
            plainly(ui, |ui| ui.line(ribbon, Face::Title, 22.0, look::DARK, title, 0.5));
            let body = Rect { min: rect.min + vec2(0.05 * high, 0.19 * high), max: rect.max - vec2(0.05 * high, 0.06 * high) };
            (body, cross(ui, vec2(rect.max.x - 22.0, rect.min.y + 0.19 * high)))
        }
    }
}

/// Over the whole screen or a part of it: the money at the left, the title in the middle, the wooden X at the
/// right. The room inside, and whether the X was pressed.
pub fn window(ui: &mut Ui, rect: Rect, title: &str, purse: Purse) -> (Rect, bool) {
    ui.block(rect);
    whole(ui, rect, "img10914970474104458708.dds", [1024.0; 2], [205.0, 195.0], NIGHT);
    let texel = rect.size().y / 1024.0;
    let corner = vec2(rect.max.x - 57.0 * texel, rect.min.y + 56.0 * texel);
    let closed = cross(ui, corner);
    let mut body = Rect { min: rect.min + vec2(40.0, 20.0) * texel, max: rect.max - vec2(40.0, 62.0) * texel };
    let head = body.top(34.0);
    heading(ui, rect, head, corner.x - 24.0, title, purse);
    (body, closed)
}

/// The title in the middle of the window, and the money before it. A long title takes the room that is left.
fn heading(ui: &mut Ui, frame: Rect, mut head: Rect, end: f32, title: &str, purse: Purse) {
    // Clear of the round corner, which grows with the window.
    head.left(8.0 + 0.03 * frame.size().y);
    if let Some((picture, coins)) = purse {
        let coin = head.left(17.0);
        ui.icon(Rect::around(coin.center(), Vec2::splat(17.0)), &picture);
        head.left(5.0);
        let wide = ui.hud.width(Face::Bold, TEXT, coins) + GAP;
        ui.line(head.left(wide), Face::Bold, TEXT, WHITE, coins, 0.0);
    }
    head.max.x = end;
    let half = ui.hud.width(Face::Title, 20.0, title) * 0.5 + 1.0;
    let middle = frame.center().x;
    let side = if middle - half > head.min.x && middle + half < head.max.x {
        head = Rect { min: vec2(middle - half, head.min.y), max: vec2(middle + half, head.max.y) };
        0.5
    } else {
        0.0
    };
    ui.line(head, Face::Title, 20.0, GOLD, title, side);
}

/// The place of a window that fills the screen, whose picture has no more height than this for its width.
/// `figure` leaves the left to the player's figure; the second place is that part of the screen.
pub fn place(ui: &Ui, figure: bool) -> (Rect, Rect) {
    let (mut free, mut frame) = (Rect { min: Vec2::ZERO, max: ui.screen.size }, ui.safe());
    if figure {
        /// (R) So much of the screen the figure needs.
        const FIGURE: f32 = 0.25;
        frame.left(frame.size().x * FIGURE);
    }
    free.max.x = frame.min.x;
    let spare = (frame.size().y - frame.size().x * 0.85).max(0.0) * 0.5;
    frame.top(spare);
    frame.bottom(spare);
    (frame, free)
}

/// The left column of a window with the kinds of its things, one of them chosen; with their pictures only where it
/// is `narrow`. The rest of the room stays in `body`.
pub fn choose(ui: &mut Ui, body: &mut Rect, key: &str, kinds_of: &[(Icon, &str)], narrow: bool, chosen: &mut usize) -> bool {
    // A name may take two lines, but no word of it is cut.
    let words = kinds_of.iter().flat_map(|(_, label)| label.split(' '));
    let word = words.map(|word| ui.hud.width(Face::Title, KIND, word)).fold(0.0, f32::max);
    let named = (body.size().x * 0.2).clamp(118.0, 190.0).max(word + ROW + 14.0);
    let wide = if narrow { ROW + 8.0 } else { named };
    let room = kinds(ui, body.left(wide));
    body.left(5.0);
    let high = (room.size().y / kinds_of.len().max(1) as f32).clamp(ROW, 52.0);
    let before = std::mem::replace(&mut ui.soft, DEEP);
    let mut changed = false;
    ui.list(key, room, kinds_of.len(), high, |ui, i, row| {
        let (icon, label) = &kinds_of[i];
        if kind(ui, row, icon, label, *chosen == i) {
            changed |= *chosen != i;
            *chosen = i;
        }
    });
    ui.soft = before;
    changed
}

/// The card at the right of a window's list, taken from its room.
pub fn beside(ui: &mut Ui, body: &mut Rect) -> Rect {
    // Four places of the item bar stand side by side in it.
    let mut rest = body.right((body.size().x * 0.37).clamp(204.0, 300.0));
    body.right(5.0);
    rest.top(6.0);
    ui.soft = look::FADE;
    card(ui, rest)
}

/// The window of a shopkeeper (`npc_merchant.gfx`): a light panel, the money on a plate with a golden rim, and at
/// the right the oval card. The room for the list, the card, and whether the X was pressed.
pub fn stall(ui: &mut Ui, rect: Rect, title: &str, coins: &str) -> (Rect, Stall, bool) {
    ui.block(rect);
    let texel = rect.size().y / 512.0;
    let high = rect.size().y;
    let mut rest = rect;
    let side = rest.right((rect.size().x * 0.34).clamp(200.0_f32.min(high * 0.62), high * 0.62));
    let frame = Rect { max: vec2(side.center().x, rect.max.y), ..rect };
    whole(ui, frame, "img5319108908374027760.dds", [512.0; 2], [60.0, 60.0], [0.38, 0.52, 0.72, 1.0]);
    // The card's lower half is clear: the panel ends under it, and its colour goes on.
    let low = side.size().y / 512.0;
    let under = Rect { min: vec2(frame.max.x - 12.0, side.min.y + 330.0 * low), max: side.max - vec2(34.0, 30.0) * low };
    ui.hud.rounded(under, 10.0, [0.38, 0.50, 0.72, 1.0]);
    // The slot and the ball of the picture keep their shape: only what lies beside them is stretched.
    let (mut far, near) = (side, side.size().x * 0.5);
    let left = far.left(near);
    let scale = side.size().y / 512.0;
    let half = |from: f32, to: f32, edges| cut([256.0, 512.0], [from, 0.0], [to, 512.0], edges);
    let file = "img17444849814280818510.dds";
    piece(ui, left, file, half(0.0, 128.0, [60.0, 256.0, 47.0, 256.0]), scale, SUNKEN);
    piece(ui, far, file, half(128.0, 256.0, [47.0, 256.0, 79.0, 256.0]), scale, SUNKEN);
    let ball = Rect::around(vec2(side.max.x - 41.0 * scale, side.min.y + 46.0 * scale), Vec2::splat(72.0 * scale));
    let mut coin_at = ball;
    let coin_at = coin_at.top(ball.size().y * 0.62);
    ui.icon(Rect::around(coin_at.center(), Vec2::splat(ball.size().y * 0.46)), &Icon::file(COIN));
    // In the corner of the light panel, above the card.
    let closed = cross(ui, vec2(frame.max.x - 21.0, rect.min.y + 20.0));
    let slot = Rect::around(vec2(side.center().x, side.min.y + 116.0 * scale), Vec2::splat(92.0 * scale));
    let upper = Rect { min: vec2(side.min.x + 24.0 * scale, side.min.y + 172.0 * scale), max: vec2(side.max.x - 24.0 * scale, side.min.y + 336.0 * scale) };
    let lower = Rect { min: vec2(side.min.x + 27.0 * scale, upper.max.y + 5.0), max: vec2(side.max.x - 30.0 * scale, side.max.y - 24.0 * scale) };
    let mut body = Rect { min: rect.min + vec2(12.0, 8.0) * texel, max: vec2(side.min.x - 3.0, rect.max.y - 14.0 * texel) };
    let head = body.top(36.0);
    let mut words = head;
    words.left(4.0);
    let wide = ui.hud.width(Face::Bold, TEXT, coins) + 44.0;
    let mut plate = words.left(wide.max(84.0)).shrink(3.0);
    piece(ui, plate, "img10550362171943370800.dds", cut([256.0, 64.0], [2.0, 0.0], [252.0, 62.0], [30.0, 0.0, 30.0, 0.0]), plate.size().y / 62.0, NIGHT);
    plate.left(7.0);
    let coin = plate.left(17.0);
    ui.icon(Rect::around(coin.center(), Vec2::splat(17.0)), &Icon::file(COIN));
    plate.left(5.0);
    ui.line(plate, Face::Bold, TEXT, WHITE, coins, 0.0);
    words.left(GAP);
    ui.line(words, Face::Title, 20.0, GOLD, title, 0.5);
    (body, Stall { slot, ball, upper, lower }, closed)
}

/// The card of a knockout (`revive_window.gfx`): the star at the left, and at the right how many seconds are left
/// in the red figures. Gives the room for a line under those.
pub fn knocked(ui: &mut Ui, rect: Rect, seconds: u32) -> Rect {
    const FIGURES: [&str; 10] = [
        "img15856839133268379974.dds", "img10402162798671336188.dds", "img5336805997058227517.dds",
        "img7229728279042565404.dds", "img14379508164484403121.dds", "img6247700370988294255.dds",
        "img1489290626754153257.dds", "img2662856352306425304.dds", "img14818416694187810609.dds",
        "img2430712793664973843.dds",
    ];
    ui.block(rect);
    let high = rect.size().y;
    stretched(ui, rect, "img9369384745950317715.dds", false);
    let mut dark = Rect { min: rect.min + vec2(rect.size().x * 0.53, 0.09 * high), max: rect.max - vec2(rect.size().x * 0.08, 0.13 * high) };
    let star = Rect { min: rect.min + vec2(rect.size().x * 0.02, 0.05 * high), max: vec2(dark.min.x + 4.0, rect.max.y - 0.07 * high) };
    stretched(ui, star, "img10927258211047145647.dds", false);
    let em = high * 0.155;
    for (line, i) in ["You Got", "Knocked", "Out!"].into_iter().zip([-1.0, 0.0, 1.0]) {
        let at = Rect::around(star.center() + vec2(0.0, i * em * 1.05), vec2(star.size().x, em * 1.1));
        ui.line(at, Face::Title, em, WHITE, line, 0.5);
    }
    dark.top(4.0);
    ui.line(dark.top(high * 0.15), Face::Title, high * 0.12, WHITE, "Recover in", 0.5);
    let line = dark.bottom(20.0);
    let side = dark.size().y.min(high * 0.42);
    let ball = Rect::around(dark.center(), Vec2::splat(side));
    stretched(ui, ball, "img6779498344459903214.dds", false);
    let figures = seconds.min(99).to_string();
    let wide = side * 0.40;
    let first = ball.center().x - wide * (figures.len() as f32 - 1.0) * 0.5;
    for (digit, i) in figures.bytes().zip(0u8..) {
        let at = vec2(first + wide * f32::from(i), ball.center().y);
        stretched(ui, Rect::around(at, Vec2::splat(side * 0.62)), FIGURES[usize::from(digit - b'0')], false);
    }
    ui.word(&figures);
    line
}

/// The places of the oval card: its slot, the ball at its corner, the dark panel under the slot, and what is below.
pub struct Stall {
    pub slot: Rect,
    pub ball: Rect,
    pub upper: Rect,
    pub lower: Rect,
}

/// What somebody says, in the white bubble whose tip points to the right (`dialog.gfx`); the room for the words.
pub fn bubble(ui: &mut Ui, rect: Rect) -> Rect {
    ui.block(rect);
    let scale = 0.62;
    // The tip is in the middle of the height, so each half is stretched on its own.
    let (mut lower, half) = (rect, rect.size().y * 0.5);
    let upper = lower.top(half);
    let part = |from: f32, to: f32, edges| cut([512.0, 128.0], [1.0, from], [511.0, to], edges);
    let file = "img2745516048396003634.dds";
    let paper = [0.91, 0.93, 0.92, 1.0];
    piece(ui, upper, file, part(4.0, 59.0, [24.0, 20.0, 60.0, 31.0]), scale, paper);
    piece(ui, lower, file, part(59.0, 126.0, [24.0, 31.0, 60.0, 20.0]), scale, paper);
    Rect { min: rect.min + vec2(14.0, 9.0), max: rect.max - vec2(39.0 * scale + 12.0, 9.0) }
}

/// The ink on that paper.
pub const INK: Color = [0.03, 0.17, 0.36, 1.0];

/// The blue bubble of the answers, whose tip points down to the player; the room for them.
pub fn answers(ui: &mut Ui, rect: Rect) -> Rect {
    ui.block(rect);
    let (mut rest, scale) = (rect, 0.75);
    let top = rest.top(32.0 * scale);
    let low = rest.bottom(62.0 * scale);
    let pale = [0.74, 0.82, 0.90, 1.0];
    let blue = [0.21, 0.40, 0.57, 1.0];
    ui.hud.rect(Rect { min: vec2(rect.min.x + 1.0, top.max.y - 1.0), max: vec2(rect.max.x - 1.0, low.min.y + 1.0) }, pale);
    let ends = [22.0, 0.0, 22.0, 0.0];
    piece(ui, top, "img2426116007496615343.dds", cut([256.0, 32.0], [1.0, 1.0], [255.0, 32.0], ends), scale, pale);
    // The tip keeps its shape in the middle.
    let (mut far, near) = (low, low.size().x * 0.5);
    let left = far.left(near);
    let half = |from: f32, to: f32, edges| cut([256.0, 64.0], [from, 0.0], [to, 63.0], edges);
    piece(ui, left, "img6687986542690954033.dds", half(1.0, 128.0, [22.0, 0.0, 24.0, 0.0]), scale, pale);
    piece(ui, far, "img6687986542690954033.dds", half(128.0, 255.0, [24.0, 0.0, 22.0, 0.0]), scale, pale);
    let ground = Rect { min: rect.min + vec2(7.0, 11.0), max: vec2(rect.max.x - 7.0, low.min.y + 11.0) };
    ui.hud.fade(ground, blue, [0.55, 0.67, 0.80, 1.0]);
    ground
}

/// An answer in that bubble: the picture of what it is, a star for words alone, and the words.
pub fn answer(ui: &mut Ui, rect: Rect, icon: Option<&Icon>, label: &str, on: bool) -> bool {
    let draw = |ui: &mut Ui, down: bool| {
        if down {
            ui.hud.rounded(rect.shrink(1.0), 5.0, [0.07, 0.15, 0.32, 0.55]);
        }
        let mut words = rect;
        words.left(8.0);
        let star = words.left(28.0);
        let color = if on { WHITE } else { [1.0, 1.0, 1.0, 0.45] };
        let (size, star_only) = (if icon.is_some() { 34.0 } else { 26.0 }, Icon::file("icon_UI_jobs_star01_64.dds"));
        ui.tinted(Rect::around(star.center(), Vec2::splat(size)), icon.unwrap_or(&star_only), color);
        words.left(GAP);
        words.right(6.0);
        ui.two_lines(words, Face::Title, 18.0, if on { WHITE } else { [0.85, 0.90, 0.96, 0.8] }, label);
    };
    if on {
        return ui.touch(rect, label, draw);
    }
    draw(ui, false);
    ui.cover(rect);
    false
}

/// The size of a kind's name.
const KIND: f32 = 15.0;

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
            ui.two_lines(Rect { min: rest.min + vec2(0.0, 4.0), max: rest.max - vec2(0.0, 4.0) }, Face::Title, KIND, WHITE, label);
        }
    })
}

/// What the list fades into, see [`Ui::soft`].
pub const DEEP: Color = [0.075, 0.18, 0.36, 1.0];

/// A sunken panel on the ground of the window; the room in it.
pub fn sunk(ui: &mut Ui, rect: Rect) -> Rect {
    whole(ui, rect, "img1067232233962086589.dds", [1024.0, 512.0], [512.0; 2], SUNKEN);
    ui.soft = DEEP;
    Rect { min: rect.min + vec2(9.0, 14.0), max: rect.max - vec2(9.0, 8.0) }
}

/// The panel of the list, with the strip that names its columns; the room under that.
pub fn sheet(ui: &mut Ui, rect: Rect, name: &str, end: &str) -> Rect {
    whole(ui, rect, "img1067232233962086589.dds", [1024.0, 512.0], [512.0; 2], SUNKEN);
    ui.soft = DEEP;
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

/// What a card is about: its picture in the dark frame, its name and a word on it, and a line below.
pub fn entitled(ui: &mut Ui, card: &mut Rect, icon: &Icon, (name, color): (&str, Color), about: &str) {
    let mut head = card.top(50.0);
    slot(ui, head.left(50.0), icon);
    head.left(GAP);
    let two = ui.hud.width(Face::Title, 17.0, name) > head.size().x;
    if about.is_empty() {
        ui.two_lines(head, Face::Title, 17.0, color, name);
    } else {
        ui.two_lines(head.top(if two { 33.0 } else { 27.0 }), Face::Title, 17.0, color, name);
        ui.line(head, Face::Body, 13.0, WHITE, about, 0.0);
    }
    card.top(3.0);
    ui.hud.rect(card.top(1.0), LINE);
    card.top(GAP);
}

/// The dark frame of an item's picture.
pub fn slot(ui: &mut Ui, rect: Rect, icon: &Icon) {
    ui.hud.rounded(rect.shrink(rect.size().x * 0.06), 4.0, [0.10, 0.16, 0.26, 0.85]);
    ui.icon(rect.shrink(rect.size().x * 0.12), icon);
    stretched(ui, rect, "img11169300529469039376.dds", false);
}

/// The green button of a card.
pub fn green(ui: &mut Ui, rect: Rect, label: &str, on: bool) -> bool {
    square(ui, rect, label, on, ["img13290329020667210060.dds", "img3823693707280150728.dds"], [0.25, 0.50, 0.18, 1.0])
}

/// The same, pressed for good: this is so already.
pub fn held(ui: &mut Ui, rect: Rect, label: &str) {
    piece(ui, rect, "img3823693707280150728.dds", cut([64.0; 2], [1.0; 2], [62.0; 2], [14.0; 4]), 0.6, [0.17, 0.36, 0.12, 1.0]);
    ui.line(rect.shrink(4.0), Face::Title, 17.0, WHITE, label, 0.5);
    ui.cover(rect);
}

/// The red one, for what takes something away.
pub fn red(ui: &mut Ui, rect: Rect, label: &str) -> bool {
    square(ui, rect, label, true, ["img13571583104298711984.dds", "img9097286050586977635.dds"], [0.60, 0.20, 0.13, 1.0])
}

fn square(ui: &mut Ui, rect: Rect, label: &str, on: bool, [up, pressed]: [&str; 2], plain: Color) -> bool {
    let draw = |ui: &mut Ui, down: bool| {
        let file = match (on, down) {
            (false, _) => "img1072426237781027723.dds",
            (_, true) => pressed,
            _ => up,
        };
        piece(ui, rect, file, cut([64.0; 2], [1.0; 2], [62.0; 2], [14.0; 4]), 0.6, plain);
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
