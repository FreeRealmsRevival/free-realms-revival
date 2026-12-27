//! Drawing in points on the screen: boxes, discs, pictures and text, and the walking controls. The
//! kit for windows and lists is `ui.rs`.
use crate::{
    fonts::{Face, Fonts},
    icons::Picture,
    classic::Glass,
    input::{Disc, Input, STICK_RADIUS, Screen},
    scene::HudVertex,
};
use glam::Vec2;
use std::{cell::RefCell, f32::consts::TAU, ops::Range, rc::Rc, sync::Arc};

pub type Color = [f32; 4];
pub const WHITE: Color = [1.0; 4];
pub const GOLD: Color = [1.0, 0.86, 0.35, 1.0];
/// The round buttons over the world, and their rims.
pub const ROUND: Color = [0.04, 0.13, 0.28, 0.42];
pub const RIM: Color = [0.82, 0.91, 1.0, 0.75];

/// A box on the screen, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn meets(&self, other: &Self) -> bool {
        self.min.cmplt(other.max).all() && other.min.cmplt(self.max).all()
    }

    /// How far a point is from it; 0 inside.
    pub fn away(&self, p: Vec2) -> f32 {
        p.distance(p.clamp(self.min, self.max))
    }

    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    pub fn new(min: Vec2, size: Vec2) -> Self {
        Self { min, max: min + size }
    }

    pub fn around(center: Vec2, size: Vec2) -> Self {
        Self::new(center - size * 0.5, size)
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn shrink(&self, by: f32) -> Self {
        Self { min: self.min + by, max: self.max - by }
    }

    pub fn overlap(&self, other: &Self) -> Self {
        let min = self.min.max(other.min);
        Self { min, max: self.max.min(other.max).max(min) }
    }

    /// Cut a strip off the top; `self` keeps the rest.
    pub fn top(&mut self, high: f32) -> Self {
        let cut = Self { min: self.min, max: Vec2::new(self.max.x, (self.min.y + high).min(self.max.y)) };
        self.min.y = cut.max.y;
        cut
    }

    pub fn bottom(&mut self, high: f32) -> Self {
        let cut = Self { min: Vec2::new(self.min.x, (self.max.y - high).max(self.min.y)), max: self.max };
        self.max.y = cut.min.y;
        cut
    }

    pub fn left(&mut self, wide: f32) -> Self {
        let cut = Self { min: self.min, max: Vec2::new((self.min.x + wide).min(self.max.x), self.max.y) };
        self.min.x = cut.max.x;
        cut
    }

    pub fn right(&mut self, wide: f32) -> Self {
        let cut = Self { min: Vec2::new((self.max.x - wide).max(self.min.x), self.min.y), max: self.max };
        self.max.x = cut.min.x;
        cut
    }
}

/// Break a text into lines of at most `columns` letters.
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            if !line.is_empty() && line.chars().count() + 1 + word.len() > columns {
                lines.push(std::mem::take(&mut line));
            }
            while word.len() > columns {
                lines.push(word.drain(..columns).collect());
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.extend(word);
        }
        lines.push(line);
    }
    lines
}

/// Triangles with one picture and one clip.
#[derive(Clone)]
pub struct Run {
    pub vertices: Range<u32>,
    /// `None` for the letters.
    pub picture: Option<Arc<Picture>>,
    pub clip: Option<Rect>,
}

/// What has been drawn, back to front.
#[derive(Default, Clone)]
pub struct Layer {
    pub vertices: Vec<HudVertex>,
    pub runs: Vec<Run>,
}

impl Layer {
    /// Put another layer on top.
    pub fn append(&mut self, other: &Layer) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.runs.extend(other.runs.iter().map(|run| Run {
            vertices: run.vertices.start + base..run.vertices.end + base,
            ..run.clone()
        }));
    }
}

/// The size older callers give is an 8x8 letter's; the fonts' em is larger.
const EM: f32 = 1.3;

pub struct Hud {
    scale: f32,
    fonts: Rc<RefCell<Fonts>>,
    pub layer: Layer,
    pub clip: Option<Rect>,
    /// What is drawn next stands turned around this point, by this angle. The clip does not turn.
    pub turn: Option<(Vec2, f32)>,
    /// Letters throw a shadow. Dark ones on a light ground do better without.
    pub shadow: bool,
}

/// Which part of a picture makes a frame of any size: its corners keep their shape, the rest is stretched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// The picture's size in texels, and the part that is used.
    pub size: Vec2,
    pub part: Rect,
    /// Left, top, right and bottom of what keeps its shape, in texels.
    pub edges: [f32; 4],
}

/// What the action button shows.
pub struct Act<'a> {
    pub word: &'a str,
    pub picture: Option<Arc<Picture>>,
    /// Seconds since it is there for this one.
    pub age: f32,
}

/// The part of a shape inside a box, one side of that after the other.
fn crop(mut shape: Vec<Vec2>, place: Rect) -> Vec<Vec2> {
    let sides = [(Vec2::X, place.min.x), (Vec2::NEG_X, -place.max.x), (Vec2::Y, place.min.y), (Vec2::NEG_Y, -place.max.y)];
    for (way, edge) in sides {
        let deep = |at: Vec2| at.dot(way) - edge;
        let next = shape.iter().skip(1).chain(shape.first());
        shape = shape.iter().zip(next).flat_map(|(a, b)| {
            let (from, to) = (deep(*a), deep(*b));
            let cross = (from >= 0.0) != (to >= 0.0);
            [(from >= 0.0).then_some(*a), cross.then(|| a.lerp(*b, from / (from - to)))]
        }).flatten().collect();
    }
    shape
}

impl Hud {
    pub fn new(scale: f32, fonts: Rc<RefCell<Fonts>>) -> Self {
        Self { scale, fonts, layer: Layer::default(), clip: None, turn: None, shadow: true }
    }

    fn quad(&mut self, corners: [Vec2; 2], uv: [Vec2; 2], color: Color, shape: [f32; 3], picture: Option<Arc<Picture>>) {
        let [min, max] = corners;
        if self.clip.is_some_and(|clip| !clip.meets(&Rect { min, max })) {
            return;
        }
        // The middle of a frame that is all edge.
        if min.x >= max.x || min.y >= max.y {
            return;
        }
        let [from, to] = uv;
        let corner = |x: bool, y: bool| {
            let at = Vec2::new(if x { max.x } else { min.x }, if y { max.y } else { min.y });
            let at = self.turn.map_or(at, |(middle, angle)| middle + Vec2::from_angle(angle).rotate(at - middle));
            HudVertex {
                position: (at * self.scale).to_array(),
                uv: [if x { to.x } else { from.x }, if y { to.y } else { from.y }],
                color,
                shape,
            }
        };
        let [a, b, c, d] = [corner(false, false), corner(true, false), corner(false, true), corner(true, true)];
        // A box or disc reads no picture, so it goes on with any run.
        self.push(&[a, b, c, c, b, d], shape[0] == 0.0, picture);
    }

    fn push(&mut self, vertices: &[HudVertex], plain: bool, picture: Option<Arc<Picture>>) {
        let first = self.layer.vertices.len() as u32;
        self.layer.vertices.extend(vertices);
        let end = self.layer.vertices.len() as u32;
        let same = |a: &Option<Arc<Picture>>, b: &Option<Arc<Picture>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        match self.layer.runs.last_mut() {
            Some(run) if run.clip == self.clip && (plain || same(&run.picture, &picture)) => {
                run.vertices.end = end;
            }
            _ => self.layer.runs.push(Run { vertices: first..end, picture, clip: self.clip }),
        }
    }

    /// `ring` is the width of the rim in points, 0 for a full disc.
    pub fn disc(&mut self, disc: Disc, color: Color, ring: f32) {
        let r = Vec2::splat(disc.radius);
        let pixel = 1.0 / (disc.radius * self.scale);
        let shape = [0.0, pixel, ring / disc.radius];
        self.quad([disc.center - r, disc.center + r], [-Vec2::ONE, Vec2::ONE], color, shape, None);
    }

    /// A round thing over the world, which shows through it: a dark edge, a bright rim and a shine.
    pub fn knob(&mut self, disc: Disc, color: Color) {
        self.disc(Disc { radius: disc.radius + 1.5, ..disc }, [0.01, 0.05, 0.12, 0.55], 4.0);
        self.disc(disc, color, 0.0);
        // Its edge is as soft as it is wide, so it looks like light and not like another disc.
        let (at, r) = (disc.center - Vec2::new(0.0, disc.radius * 0.28), Vec2::splat(disc.radius * 0.70));
        self.quad([at - r, at + r], [-Vec2::ONE, Vec2::ONE], [1.0, 1.0, 1.0, 0.26], [0.0, 1.0, 0.0], None);
        self.disc(disc, RIM, 2.5);
    }

    /// A round button of glass in a purple ring, `dark` above and `light` below.
    pub fn gem(&mut self, disc: Disc, [dark, light]: [Color; 2], down: bool) {
        let r = disc.radius;
        self.disc(Disc { radius: r + 1.0, ..disc }, [0.05, 0.04, 0.12, 0.85], 0.0);
        self.disc(disc, [0.22, 0.18, 0.40, 1.0], 0.0);
        self.disc(Disc { radius: r * 0.94, ..disc }, [0.37, 0.32, 0.62, 1.0], r * 0.06);
        let glass = Disc { radius: r * 0.80, ..disc };
        self.disc(Disc { radius: r * 0.83, ..disc }, [0.09, 0.07, 0.18, 1.0], 0.0);
        self.disc(glass, if down { dark.map(|part| part * 0.8) } else { dark }, 0.0);
        let mut glow = |middle: Vec2, size: Vec2, color: Color| {
            self.quad([middle - size, middle + size], [-Vec2::ONE, Vec2::ONE], color, [0.0, 1.0, 0.0], None);
        };
        glow(disc.center + Vec2::new(0.0, r * 0.26), Vec2::new(r * 0.72, r * 0.52), light);
        glow(disc.center - Vec2::new(0.0, r * 0.44), Vec2::new(r * 0.56, r * 0.28), [1.0, 1.0, 1.0, 0.55]);
    }

    /// A round button.
    pub fn button(&mut self, disc: Disc, label: &str) {
        self.knob(disc, ROUND);
        let wide = self.width(Face::Title, 1.0, label).max(0.1);
        self.label(disc.center, Face::Title, 16.0f32.min(disc.radius * 1.6 / wide), [1.0, 1.0, 1.0, 0.9], label);
    }

    pub fn width(&self, face: Face, em: f32, text: &str) -> f32 {
        self.fonts.borrow().width(face, em, text)
    }

    pub fn wrap(&self, face: Face, em: f32, text: &str, width: f32) -> Vec<String> {
        self.fonts.borrow().wrap(face, em, text, width)
    }

    /// One line from its top left corner; `em` is its height in points.
    pub fn write(&mut self, at: Vec2, face: Face, em: f32, color: Color, text: &str) {
        let mut letters = Vec::new();
        let scale = self.scale;
        self.fonts.borrow_mut().line(face, em * scale, at * scale, text, |glyph, at| letters.push((glyph, at)));
        let shadow = Vec2::splat((em / 13.0).max(1.0 / scale));
        let passes = [(shadow, [0.0, 0.0, 0.0, color[3] * 0.6]), (Vec2::ZERO, color)];
        for (offset, color) in passes.into_iter().skip(usize::from(!self.shadow)) {
            for (glyph, at) in &letters {
                let min = at / scale + offset;
                self.quad([min, min + glyph.size / scale], glyph.uv, color, [1.0, 0.0, 0.0], None);
            }
        }
    }

    /// One line around its middle.
    pub fn label(&mut self, at: Vec2, face: Face, em: f32, color: Color, text: &str) {
        // A line's letters stand between a fifth of the em and its baseline.
        let half = Vec2::new(self.width(face, em, text) * 0.5, em * 0.6);
        self.write(at - half, face, em, color, text);
    }

    pub fn text(&mut self, at: Vec2, size: f32, color: Color, text: &str) {
        self.write(at, Face::Body, size * EM, color, text);
    }

    /// The room a text around a point takes.
    pub fn around(&self, at: Vec2, size: f32, text: &str) -> Rect {
        Rect::around(at, Vec2::new(self.width(Face::Bold, size * EM, text), size * EM))
    }

    /// A text around a point, as wide as it needs.
    pub fn centered(&mut self, at: Vec2, size: f32, color: Color, text: &str) {
        self.label(at, Face::Bold, size * EM, color, text);
    }

    /// A box that goes from one colour at its top to another one at its bottom.
    pub fn fade(&mut self, rect: Rect, top: Color, bottom: Color) {
        let from = self.layer.vertices.len();
        self.rect(rect, top);
        // In the order of `quad`: two corners above and one below, then the other way round.
        for (vertex, low) in self.layer.vertices[from..].iter_mut().zip([false, false, true, true, false, true]) {
            vertex.color = if low { bottom } else { top };
        }
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        // The middle of a disc.
        self.quad([rect.min, rect.max], [Vec2::ZERO; 2], color, [0.0, 1.0, 0.0], None);
    }

    /// A box with round corners.
    pub fn rounded(&mut self, rect: Rect, radius: f32, color: Color) {
        let size = rect.size();
        let r = radius.min(size.x * 0.5).min(size.y * 0.5).max(0.0);
        if r < 0.5 {
            return self.rect(rect, color);
        }
        let shape = [0.0, 1.0 / (r * self.scale), 0.0];
        let (xs, ys) = ([rect.min.x, rect.min.x + r, rect.max.x - r, rect.max.x], [rect.min.y, rect.min.y + r, rect.max.y - r, rect.max.y]);
        let uv = [-1.0, 0.0, 0.0, 1.0];
        for y in 0..3 {
            for x in 0..3 {
                let corners = [Vec2::new(xs[x], ys[y]), Vec2::new(xs[x + 1], ys[y + 1])];
                self.quad(corners, [Vec2::new(uv[x], uv[y]), Vec2::new(uv[x + 1], uv[y + 1])], color, shape, None);
            }
        }
    }

    /// A picture as large as fits, in its own shape.
    pub fn picture(&mut self, rect: Rect, picture: &Arc<Picture>, color: Color) {
        self.fitted(rect, picture, color, 3.0);
    }

    /// The same for a picture whose colours are multiplied with its alpha already, as a movie's are.
    pub fn film(&mut self, rect: Rect, picture: &Arc<Picture>) {
        self.fitted(rect, picture, WHITE, 4.0);
    }

    fn fitted(&mut self, rect: Rect, picture: &Arc<Picture>, color: Color, shape: f32) {
        let size = rect.size();
        let wide = size.x.min(size.y * picture.aspect);
        let fit = Rect::around(rect.center(), Vec2::new(wide, wide / picture.aspect.max(1e-3)));
        self.quad([fit.min, fit.max], [Vec2::ZERO, Vec2::ONE], color, [shape, 0.0, 0.0], Some(picture.clone()));
    }

    /// A picture cut round.
    pub fn round_picture(&mut self, disc: Disc, picture: &Arc<Picture>, color: Color) {
        let r = Vec2::splat(disc.radius);
        let shape = [5.0, 1.0 / (disc.radius * self.scale), 0.0];
        self.quad([disc.center - r, disc.center + r], [Vec2::ZERO, Vec2::ONE], color, shape, Some(picture.clone()));
    }

    /// The part of a picture lying at `place` that is inside a disc: a round window on something larger.
    pub fn through(&mut self, disc: Disc, place: Rect, picture: &Arc<Picture>, color: Color) {
        /// (R) Its edge lies under a frame.
        const CORNERS: u8 = 40;
        let around = (0..CORNERS).map(|i| disc.center + Vec2::from_angle(TAU * f32::from(i) / f32::from(CORNERS)) * disc.radius);
        let shape = crop(around.collect(), place);
        let size = place.size();
        let vertex = |at: Vec2| HudVertex {
            position: (at * self.scale).to_array(),
            uv: ((at - place.min) / size).to_array(),
            color,
            shape: [3.0, 0.0, 0.0],
        };
        let fan = shape.windows(2).skip(1).flat_map(|pair| [shape[0], pair[0], pair[1]].map(vertex));
        let vertices: Vec<_> = fan.collect();
        if !vertices.is_empty() {
            self.push(&vertices, false, Some(picture.clone()));
        }
    }

    /// A frame made from a picture; `scale` is the points of one of its texels.
    pub fn frame(&mut self, rect: Rect, picture: &Arc<Picture>, cut: Cut, scale: f32, color: Color) {
        let [left, top, right, bottom] = cut.edges;
        // Where the box is smaller than its edges, they shrink.
        let fit = |a: f32, b: f32, room: f32| scale * (room / ((a + b) * scale).max(1e-3)).min(1.0);
        let (sx, sy) = (fit(left, right, rect.size().x), fit(top, bottom, rect.size().y));
        let xs = [rect.min.x, rect.min.x + left * sx, rect.max.x - right * sx, rect.max.x];
        let ys = [rect.min.y, rect.min.y + top * sy, rect.max.y - bottom * sy, rect.max.y];
        // A part given from right to left stands mirrored.
        let way = (cut.part.max.x - cut.part.min.x).signum();
        let us = [cut.part.min.x, cut.part.min.x + left * way, cut.part.max.x - right * way, cut.part.max.x];
        let vs = [cut.part.min.y, cut.part.min.y + top, cut.part.max.y - bottom, cut.part.max.y];
        // Of a middle that is wider than its place only the beginning shows: squeezed, it would come from a
        // coarser size of the picture than the edges beside it, and stand out from them.
        // Rounding may leave edges that fill the box a little less than nothing between them.
        let end = |from: f32, to: f32, room: f32, scale: f32| {
            let most = (room / scale.max(1e-6)).max(0.0);
            from + (to - from).max(-most).min(most)
        };
        let (u, v) = (end(us[1], us[2], xs[2] - xs[1], sx), end(vs[1], vs[2], ys[2] - ys[1], sy));
        for y in 0..3 {
            for x in 0..3 {
                let corners = [Vec2::new(xs[x], ys[y]), Vec2::new(xs[x + 1], ys[y + 1])];
                let to = Vec2::new(if x == 1 { u } else { us[x + 1] }, if y == 1 { v } else { vs[y + 1] });
                let uv = [Vec2::new(us[x], vs[y]) / cut.size, to / cut.size];
                self.quad(corners, uv, color, [3.0, 0.0, 0.0], Some(picture.clone()));
            }
        }
    }

    /// The ground of what stands over the world while the game goes on: dark enough for its words, and no more.
    pub fn glass(&mut self, rect: Rect, dark: f32) {
        self.rounded(rect, 10.0, [0.17, 0.13, 0.28, 0.9]);
        self.rounded(rect.shrink(1.0), 9.0, [0.39, 0.35, 0.60, 0.9]);
        self.rounded(rect.shrink(3.0), 7.0, [0.10, 0.18, 0.31, dark.max(0.8)]);
    }

    /// A button where the client's pictures may be missing.
    pub fn push_button(&mut self, rect: Rect, label: &str) {
        self.rounded(rect, 10.0, [0.20, 0.34, 0.03, 1.0]);
        let mut shine = rect.shrink(2.0);
        self.rounded(shine, 8.0, [0.42, 0.66, 0.08, 1.0]);
        self.rounded(shine.top(rect.size().y * 0.4), 8.0, [1.0, 1.0, 1.0, 0.18]);
        let wide = self.width(Face::Title, 1.0, label).max(0.1);
        self.label(rect.center(), Face::Title, 17.0f32.min((rect.size().x - 12.0) / wide), WHITE, label);
    }

    /// The stick while it is held, and jump and the action when they can be used.
    pub fn controls(&mut self, screen: &Screen, input: &Input, act: &Act) {
        let steers = !input.buttons();
        // With a controller nothing lies under the thumbs but what can be done here.
        if !input.padded
            && let Some((center, offset, shown)) = input.guide.shown(screen.stick_rest(), steers) {
            let ground = Disc { center, radius: STICK_RADIUS };
            self.disc(ground, [0.10, 0.09, 0.24, 0.42 * shown], 0.0);
            self.disc(ground, [0.37, 0.32, 0.62, 0.9 * shown], 5.0);
            self.disc(Disc { radius: STICK_RADIUS - 4.0, ..ground }, [0.70, 0.80, 1.0, 0.55 * shown], 1.5);
            let thumb = Disc { center: center + offset, radius: 21.0 };
            self.disc(Disc { radius: 22.5, ..thumb }, [0.12, 0.16, 0.34, 0.8 * shown], 0.0);
            self.disc(thumb, [0.62, 0.72, 0.92, 0.95 * shown], 0.0);
            let shine = thumb.center - Vec2::new(0.0, 7.0);
            self.quad([shine - 15.0, shine + 15.0], [-Vec2::ONE, Vec2::ONE], [1.0, 1.0, 1.0, 0.7 * shown], [0.0, 1.0, 0.0], None);
        }
        if input.buttons() {
            if !input.padded {
                let jump = screen.jump();
                self.gem(jump, Glass::Blue.colors(), false);
                self.label(jump.center, Face::Title, 19.0, WHITE, "Jump");
            }
            if !input.idle {
                self.act(screen.act(), act);
            }
        }
    }

    /// The action button. It jumps up once when there is something else to do.
    fn act(&mut self, place: Disc, act: &Act) {
        // Up to a fifth larger and back, twice.
        let hop = (act.age * 14.0).sin().max(0.0) * 0.22 * (1.0 - act.age / 0.45).clamp(0.0, 1.0);
        let disc = Disc { radius: place.radius * (1.0 + hop), ..place };
        self.gem(disc, Glass::Orange.colors(), false);
        let r = disc.radius * 0.8;
        let mut words = disc.center;
        if let Some(picture) = &act.picture {
            self.picture(Rect::around(disc.center - Vec2::new(0.0, r * 0.2), Vec2::splat(r * 1.35)), picture, WHITE);
            words.y += r * 0.66;
        }
        let wide = self.width(Face::Title, 1.0, act.word).max(0.1);
        self.label(words, Face::Title, (r * 0.52).min(r * 1.6 / wide), WHITE, act.word);
    }

    /// Lines in the middle of the screen, the first one larger.
    pub fn message(&mut self, screen: &Screen, lines: &[String]) {
        let [left, _, right, _] = screen.insets;
        let width = screen.size.x - left - right - 32.0;
        let mut y = screen.size.y * 0.5 - lines.len() as f32 * 11.0;
        for (i, line) in lines.iter().enumerate() {
            let (face, em) = if i == 0 { (Face::Title, 26.0f32) } else { (Face::Body, 14.0) };
            let em = em.min(width / self.width(face, 1.0, line).max(0.1));
            let x = left + 16.0 + (width - self.width(face, em, line)) * 0.5;
            self.write(Vec2::new(x, y), face, em, WHITE, line);
            y += if i == 0 { 30.0 } else { 18.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_are_cut_and_empty_lines_stay() {
        assert_eq!(wrap("aaaaaa b\n\nc", 4), ["aaaa", "aa b", "", "c"]);
    }
}
