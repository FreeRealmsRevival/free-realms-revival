//! The frames of the original's heads-up display, put together from the pictures of its movies (`gamedock.gfx`,
//! `StatusPools.gfx`, `social.gfx`, `mini_map.gfx`), which the player has installed. Until one of them is read,
//! or where it is missing, a plain box in its colour stands there.
use crate::{
    fonts::Face,
    hud::{Color, Cut, Rect, WHITE},
    icons::{Icon, Picture},
    input::Disc,
    ui::{TEXT, Ui},
};
use glam::{Vec2, vec2};
use std::sync::Arc;

pub mod foes;
pub mod speech;
pub mod window;

const SILVER: Color = [0.52, 0.61, 0.82, 1.0];
const PURPLE: Color = [0.31, 0.28, 0.43, 1.0];
pub const HEALTH: Color = [0.80, 0.09, 0.09, 1.0];
pub const ENERGY: Color = [0.10, 0.37, 0.72, 1.0];

/// The orb of the jobs that have none of their own, and of an empty place for an ability.
const ORB: &str = "icon_abil_adventurer_bg_up_64.dds";
const ORBS: [(&str, &str); 9] = [
    ("Archer", "icon_abil_archer_bg_up_64.dds"),
    ("Brawler", "icon_abil_brawler_bg_up_32.dds"),
    ("Demolitionist", "icon_abil_engineer_bg_up_32.dds"),
    ("Medic", "icon_abil_medic_bg_up_64.dds"),
    ("Ninja", "icon_abil_ninja_bg_up_64.dds"),
    ("Postman", "icon_abil_mailman_bg_up_64.dds"),
    ("Thief", "icon_abil_thief_bg_up_32.dds"),
    ("Warrior", "icon_abil_warrior_bg_up_64.dds"),
    ("Wizard", "icon_abil_wizard_bg_up_64.dds"),
];

/// What a button of the bars lies in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Socket {
    Bare,
    Ring,
    /// The disc of a job's abilities.
    Orb(&'static str),
}

pub fn orb(job: &str) -> Socket {
    Socket::Orb(ORBS.iter().find(|(name, _)| *name == job).map_or(ORB, |(_, file)| file))
}

fn cut(size: [f32; 2], from: [f32; 2], to: [f32; 2], edges: [f32; 4]) -> Cut {
    Cut { size: size.into(), part: Rect { min: from.into(), max: to.into() }, edges }
}

fn piece(ui: &mut Ui, rect: Rect, file: &str, cut: Cut, scale: f32, plain: Color) {
    match ui.picture(&Icon::file(file)) {
        Some(picture) => ui.hud.frame(rect, &picture, cut, scale, WHITE),
        None => ui.hud.rounded(rect, 8.0, plain),
    }
}

/// The same for the silver bars, whose shine is an arc over all of the picture: each half has its own end of it.
fn halves(ui: &mut Ui, rect: Rect, file: &str, cut: Cut, scale: f32) {
    let (mut right, [near, top, far, bottom]) = (rect, cut.edges);
    let left = right.left(rect.size().x * 0.5);
    let reach = (left.size().x / scale).min(cut.part.size().x * 0.5);
    let (mut first, mut last) = (cut.part, cut.part);
    first.max.x = first.min.x + reach;
    last.min.x = last.max.x - reach;
    piece(ui, left, file, Cut { part: first, edges: [near, top, 0.0, bottom], ..cut }, scale, SILVER);
    piece(ui, right, file, Cut { part: last, edges: [0.0, top, far, bottom], ..cut }, scale, SILVER);
}

/// A whole picture in any shape; `mirrored` from right to left.
fn stretched(ui: &mut Ui, rect: Rect, file: &str, mirrored: bool) {
    if let Some(picture) = ui.picture(&Icon::file(file)) {
        let half = Vec2::splat(0.5);
        let (from, to) = if mirrored { (Vec2::X, Vec2::Y) } else { (Vec2::ZERO, Vec2::ONE) };
        let whole = Cut { size: Vec2::ONE, part: Rect { min: from, max: to }, edges: [half.x, half.y, half.x, half.y] };
        // As much too large as it needs to be to shrink to the box.
        ui.hud.frame(rect, &picture, whole, 1e4, WHITE);
    }
}

/// A trough with a glass tube of colour in it.
fn tube(ui: &mut Ui, rect: Rect, share: f32, file: &str, plain: Color) {
    ui.hud.rounded(rect, 3.0, [0.07, 0.10, 0.20, 1.0]);
    let mut full = rect.shrink(1.5);
    ui.hud.rounded(full, 2.0, [0.25, 0.29, 0.38, 1.0]);
    full.max.x = full.min.x + full.size().x * if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
    if full.size().x > 0.5 {
        piece(ui, full, file, cut([128.0, 16.0], [2.0, 0.0], [126.0, 16.0], [3.0, 0.0, 3.0, 0.0]), full.size().y / 16.0, plain);
    }
}

pub fn health(ui: &mut Ui, rect: Rect, value: (i32, i32)) {
    tube(ui, rect, share(value), "img2642077471089415899.dds", HEALTH);
    amount(ui, rect, value);
}

fn share((now, most): (i32, i32)) -> f32 {
    now as f32 / most.max(1) as f32
}

fn amount(ui: &mut Ui, rect: Rect, (now, most): (i32, i32)) {
    let (words, em) = (format!("{now}/{most}"), (rect.size().y * 0.82).min(TEXT));
    // Thousands of both have to fit as well.
    let room = rect.size().x - 6.0;
    let em = em * (room / ui.hud.width(Face::Bold, em, &words)).min(1.0);
    ui.line(rect, Face::Bold, em, WHITE, &words, 0.5);
}

/// Over the body of the bar.
pub const CROWN: f32 = 21.0;

/// The bar at the bottom: `body` holds the buttons and goes on under the edge of the screen; over it health and
/// energy, with the swords between them and a leaf at each end.
pub fn dock(ui: &mut Ui, body: Rect, life: Option<(i32, i32)>, power: Option<(i32, i32)>, fights: bool) {
    let edges = [22.0, 22.0, 22.0, 6.0];
    halves(ui, body, "img4008478653138261676.dds", cut([512.0, 64.0], [0.0; 2], [512.0, 64.0], edges), 0.9);
    let crown = Rect { min: vec2(body.min.x + 27.0, body.min.y - CROWN), max: vec2(body.max.x - 27.0, body.min.y + 5.0) };
    let edges = [60.0, 0.0, 60.0, 0.0];
    let scale = crown.size().y / 31.0;
    halves(ui, crown, "img12347292446648657273.dds", cut([512.0, 32.0], [0.0, 1.0], [511.0, 32.0], edges), scale);
    let mut bars = Rect { min: vec2(crown.min.x + 24.0, crown.min.y + 5.0), max: vec2(crown.max.x - 24.0, body.min.y + 1.0) };
    let middle = bars.center();
    let left = bars.left(bars.size().x * 0.5);
    let (life, power) = (life.unwrap_or((0, 0)), power.unwrap_or((0, 0)));
    tube(ui, left, share(life), "img2642077471089415899.dds", HEALTH);
    tube(ui, bars, share(power), "img5453837179109342916.dds", ENERGY);
    let swords = if fights { "img10619060354075916554.dds" } else { "img10927635667145536208.dds" };
    stretched(ui, Rect::around(middle, vec2(if fights { 38.0 } else { 32.0 }, 29.0)), swords, false);
    // Clear of the swords.
    amount(ui, Rect { max: left.max - vec2(15.0, 0.0), ..left }, life);
    amount(ui, Rect { min: bars.min + vec2(15.0, 0.0), ..bars }, power);
    for (x, mirrored) in [(crown.min.x + 5.0, true), (crown.max.x - 5.0, false)] {
        stretched(ui, Rect::around(vec2(x, body.min.y - 7.0), Vec2::splat(37.0)), "img2953397071670985413.dds", mirrored);
    }
}

/// The silver bar that hangs from the top of the screen.
pub fn top_bar(ui: &mut Ui, rect: Rect) {
    let rect = Rect { min: vec2(rect.min.x, rect.min.y - 12.0), ..rect };
    let edges = [22.0, 14.0, 22.0, 22.0];
    halves(ui, rect, "img3604076661568599293.dds", cut([512.0, 64.0], [0.0; 2], [512.0, 64.0], edges), 0.62);
}

/// A silver bar on its own, for an enemy's health.
pub fn silver(ui: &mut Ui, rect: Rect) {
    let edges = [26.0, 0.0, 26.0, 0.0];
    let scale = rect.size().y / 64.0;
    halves(ui, rect, "img3604076661568599293.dds", cut([512.0, 64.0], [0.0; 2], [512.0, 64.0], edges), scale);
}

/// What lies under the picture of a button in a bar.
pub fn socket(ui: &mut Ui, disc: Disc, socket: Socket) {
    let rect = Rect::around(disc.center, Vec2::splat(2.0 * disc.radius));
    match socket {
        Socket::Bare => {}
        Socket::Ring => stretched(ui, rect, "img13732188357539296887.dds", false),
        Socket::Orb(file) => {
            ui.hud.disc(disc, [0.07, 0.22, 0.45, 1.0], 0.0);
            stretched(ui, rect.shrink(0.5), file, false);
        }
    }
}

/// The square portrait in its frame.
pub fn portrait(ui: &mut Ui, rect: Rect, picture: Option<&Arc<Picture>>) {
    ui.hud.rounded(rect, 7.0, [0.30, 0.31, 0.50, 1.0]);
    ui.hud.rounded(rect.shrink(1.5), 6.0, [0.62, 0.75, 0.95, 1.0]);
    ui.hud.fade(rect.shrink(4.0), [0.12, 0.28, 0.55, 1.0], [0.47, 0.67, 0.88, 1.0]);
    if let Some(picture) = picture {
        ui.hud.picture(rect.shrink(4.0), picture, WHITE);
    }
}

/// The plate with the job's name, filled as far as the way to the next rank.
pub fn plate(ui: &mut Ui, rect: Rect, share: f32, words: &str) {
    ui.hud.rounded(rect, rect.size().y * 0.5, [0.33, 0.29, 0.45, 1.0]);
    let inner = rect.shrink(1.5);
    let whole = cut([128.0, 20.0], [2.0, 1.0], [124.0, 19.0], [10.0, 0.0, 10.0, 0.0]);
    ui.hud.rounded(inner, inner.size().y * 0.5, [0.62, 0.72, 0.84, 1.0]);
    let mut done = inner;
    done.max.x = done.min.x + done.size().x * share.clamp(0.0, 1.0);
    if share > 0.0 {
        ui.hud.rounded(done, inner.size().y * 0.5, [0.98, 0.80, 0.22, 0.9]);
    }
    if let Some(picture) = ui.picture(&Icon::file("ui_progression_bar_background.dds")) {
        ui.hud.frame(inner, &picture, whole, inner.size().y / 18.0, [1.0, 1.0, 1.0, 0.75]);
    }
    ui.line(rect, Face::Title, rect.size().y * 0.68, WHITE, words, 0.5);
}

/// The medal with a job's rank. It is of better metal the higher that is.
pub fn medal(ui: &mut Ui, rect: Rect, rank: i32) {
    /// (R) From which rank on each is shown.
    const METALS: [(i32, &str); 5] = [(20, "gold"), (15, "silver"), (10, "bronze"), (5, "stone"), (i32::MIN, "wood")];
    let metal = METALS.iter().find(|(from, _)| rank >= *from).map_or("wood", |(_, metal)| metal);
    stretched(ui, rect, &format!("ui_progress_badge_{metal}.dds"), false);
    let words = Rect { max: rect.max - vec2(0.0, rect.size().y * 0.08), ..rect };
    ui.line(words, Face::Bold, rect.size().y * 0.58, WHITE, &rank.to_string(), 0.5);
}

/// A small arrow to another one of a row.
pub fn arrow(ui: &mut Ui, rect: Rect, right: bool, down: bool) {
    let file = if down { "img9106960360346444729.dds" } else { "img2173813219206942672.dds" };
    stretched(ui, Rect::around(rect.center(), Vec2::splat(22.0)), file, right);
}

/// An arrow the way that somebody has to go, turned by this angle from the right.
pub fn pointer(ui: &mut Ui, at: Vec2, angle: f32) {
    let before = ui.hud.turn.replace((at, angle));
    // Longer than wide: the game's own is as long as it is wide, and turned it seems to point three ways.
    stretched(ui, Rect::around(at, vec2(25.0, 14.0)), "img2173813219206942672.dds", true);
    ui.hud.turn = before;
}

/// The words in the title of a side panel. Long ones stand on two lines beside the bump, where it is higher.
pub fn title(ui: &mut Ui, rect: Rect, words: &str) {
    if ui.hud.width(Face::Bold, 11.5, words) <= rect.size().x {
        return ui.line(rect, Face::Bold, 13.0, WHITE, words, 0.0);
    }
    let beside = Rect { min: vec2(rect.min.x + 66.0 * SIDE, rect.max.y - 25.0), ..rect };
    ui.two_lines(beside, Face::Bold, 11.0, WHITE, words);
}

/// Points for a texel of the panel at the side.
const SIDE: f32 = 0.84;
/// The height of its head with the bump, and of the lip under it.
pub const HEAD: f32 = 64.0 * SIDE;
pub const LIP: f32 = 20.0 * SIDE;

/// The panel at the side in its purple frame, with an orange title and a picture in the bump over that. Gives the
/// place for the title and the room under it.
pub fn side_panel(ui: &mut Ui, rect: Rect, icon: &Icon) -> (Rect, Rect) {
    let mut rest = rect;
    let head = rest.top(HEAD);
    let mut lip = rest.bottom(LIP);
    let title = Rect { min: head.min + vec2(9.0, 3.0) * SIDE, max: vec2(head.max.x - 9.0 * SIDE, head.max.y - 13.0 * SIDE) };
    let orange = cut([128.0, 64.0], [1.0, 0.0], [127.0, 62.0], [58.0, 0.0, 4.0, 0.0]);
    // The bump of the orange picture is narrower than the one of the frame.
    ui.hud.rounded(Rect { min: vec2(title.min.x, head.min.y + 28.0 * SIDE), ..title }, 2.0, [0.66, 0.39, 0.19, 1.0]);
    piece(ui, title, "img11313097541566256479.dds", orange, title.size().y / 62.0, [0.66, 0.39, 0.19, 1.0]);
    let edges = [96.0, 0.0, 20.0, 0.0];
    piece(ui, head, "img15913745394084125270.dds", cut([256.0, 64.0], [1.0, 0.0], [237.0, 64.0], edges), SIDE, [0.0; 4]);
    if rest.size().y > 0.0 {
        ui.hud.rect(Rect { min: rest.min + vec2(6.0, -1.0), max: rest.max + vec2(-6.0, 1.0) }, [0.16, 0.26, 0.40, 0.92]);
        for (x, wide) in [(rest.min.x, 9.0), (rest.max.x - 9.0, 9.0)] {
            let post = Rect::new(vec2(x, rest.min.y), vec2(wide, rest.size().y));
            ui.hud.rect(post, [0.17, 0.13, 0.28, 1.0]);
            ui.hud.rect(Rect { min: post.min + vec2(1.5, 0.0), max: post.max - vec2(1.5, 0.0) }, PURPLE);
        }
    }
    lip.min.y -= 0.5;
    let part = cut([256.0, 64.0], [1.0, 32.0], [237.0, 62.0], [20.0, 0.0, 20.0, 0.0]);
    piece(ui, lip, "img14948868264591843625.dds", part, lip.size().y / 30.0, PURPLE);
    ui.icon(Rect::around(head.min + vec2(46.0, 21.0) * SIDE, Vec2::splat(27.0)), icon);
    let words = Rect { min: vec2(title.min.x + 6.0, title.max.y - 21.0), max: title.max - vec2(5.0, 2.0) };
    (words, Rect { min: rest.min + vec2(14.0, 0.0), max: rest.max - vec2(14.0, 0.0) })
}

/// The colours of a round button, see `Hud::gem`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glass {
    Orange,
    Blue,
    Violet,
}

impl Glass {
    /// Dark above and light below.
    pub fn colors(self) -> [Color; 2] {
        match self {
            Self::Orange => [[0.80, 0.33, 0.06, 1.0], [1.0, 0.66, 0.26, 1.0]],
            Self::Blue => [[0.10, 0.33, 0.72, 1.0], [0.42, 0.72, 1.0, 1.0]],
            Self::Violet => [[0.42, 0.16, 0.66, 1.0], [0.76, 0.44, 1.0, 1.0]],
        }
    }
}

/// A number on a red dot at the corner of a button.
pub fn news(ui: &mut Ui, button: Rect, new: u32) {
    let mark = Disc { center: Vec2::new(button.max.x - 8.0, button.min.y + 9.0), radius: 8.5 };
    ui.hud.disc(Disc { radius: 10.0, ..mark }, WHITE, 0.0);
    ui.hud.disc(mark, [0.85, 0.12, 0.10, 1.0], 0.0);
    ui.line(Rect::around(mark.center, Vec2::splat(17.0)), Face::Bold, 10.5, WHITE, &new.min(99).to_string(), 0.5);
}
