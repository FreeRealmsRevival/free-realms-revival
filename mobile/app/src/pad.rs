//! A game controller. The shells tell how its sticks and buttons stand; what they do is decided here, so that it is
//! the same on every device. The names on the screen are those of the player's own controller.
use crate::{
    fonts::Face,
    hud::{Color, Hud, Rect, WHITE},
    input::Disc,
};
use glam::Vec2;

/// As the shells number them, by their place: `South` is A on an Xbox controller and the cross on a PlayStation's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Button {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Up,
    Down,
    Left,
    Right,
    Menu,
    View,
    LeftStick,
    RightStick,
}

impl Button {
    /// The names that a script may use, those of an Xbox controller.
    pub const NAMES: [(&str, Self); 16] = [
        ("a", Self::South),
        ("b", Self::East),
        ("x", Self::West),
        ("y", Self::North),
        ("lb", Self::LeftShoulder),
        ("rb", Self::RightShoulder),
        ("lt", Self::LeftTrigger),
        ("rt", Self::RightTrigger),
        ("up", Self::Up),
        ("down", Self::Down),
        ("left", Self::Left),
        ("right", Self::Right),
        ("menu", Self::Menu),
        ("view", Self::View),
        ("ls", Self::LeftStick),
        ("rs", Self::RightStick),
    ];

    fn bit(self) -> u32 {
        1 << self as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Xbox,
    PlayStation,
    /// Nintendo's: A and B, X and Y have changed places.
    Switch,
}

impl Kind {
    pub fn from_shell(number: u32) -> Self {
        match number {
            2 => Self::PlayStation,
            3 => Self::Switch,
            _ => Self::Xbox,
        }
    }

    /// The name of a button and the colour of its letter.
    pub fn name(self, button: Button) -> (&'static str, Color) {
        const GREY: Color = [0.93, 0.95, 1.0, 1.0];
        const GREEN: Color = [0.45, 0.86, 0.30, 1.0];
        const RED: Color = [1.0, 0.38, 0.32, 1.0];
        const BLUE: Color = [0.42, 0.72, 1.0, 1.0];
        const YELLOW: Color = [1.0, 0.83, 0.22, 1.0];
        match (self, button) {
            (Self::Xbox, Button::South) => ("A", GREEN),
            (Self::Xbox, Button::East) => ("B", RED),
            (Self::Xbox, Button::West) => ("X", BLUE),
            (Self::Xbox, Button::North) => ("Y", YELLOW),
            (Self::Switch, Button::South) => ("B", GREY),
            (Self::Switch, Button::East) => ("A", GREY),
            (Self::Switch, Button::West) => ("Y", GREY),
            (Self::Switch, Button::North) => ("X", GREY),
            // The letters have no such signs; `badge` draws them.
            (Self::PlayStation, Button::South) => ("cross", BLUE),
            (Self::PlayStation, Button::East) => ("circle", RED),
            (Self::PlayStation, Button::West) => ("square", [1.0, 0.55, 0.85, 1.0]),
            (Self::PlayStation, Button::North) => ("triangle", GREEN),
            (Self::Xbox, Button::LeftShoulder) => ("LB", GREY),
            (Self::Xbox, Button::RightShoulder) => ("RB", GREY),
            (Self::Xbox, Button::LeftTrigger) => ("LT", GREY),
            (Self::Xbox, Button::RightTrigger) => ("RT", GREY),
            (Self::PlayStation, Button::LeftShoulder) => ("L1", GREY),
            (Self::PlayStation, Button::RightShoulder) => ("R1", GREY),
            (Self::PlayStation, Button::LeftTrigger) => ("L2", GREY),
            (Self::PlayStation, Button::RightTrigger) => ("R2", GREY),
            (Self::Switch, Button::LeftShoulder) => ("L", GREY),
            (Self::Switch, Button::RightShoulder) => ("R", GREY),
            (Self::Switch, Button::LeftTrigger) => ("ZL", GREY),
            (Self::Switch, Button::RightTrigger) => ("ZR", GREY),
            (_, Button::Menu) => ("menu", GREY),
            // Pressed down.
            (Self::PlayStation, Button::RightStick) => ("R3", GREY),
            (_, Button::RightStick) => ("RS", GREY),
            _ => ("", GREY),
        }
    }
}

/// What works the round buttons of the games, by the words on them, as in the launcher's `gamepad.json`. The first
/// one's name stands beside the button.
pub fn of_round(label: &str) -> &'static [Button] {
    match label {
        "GAS" => &[Button::RightTrigger, Button::South],
        "BRAKE" => &[Button::West],
        // The original has a key for the boost and one for what was picked up; here one place serves both.
        "BOOST" | "ROCKET" | "MINE" | "SHIELD" => &[Button::East, Button::RightShoulder, Button::North, Button::LeftShoulder],
        "SHOOT" | "TACKLE" => &[Button::South],
        "PASS" | "Use" => &[Button::East],
        "DODGE" | "CAST" | "TUG" | "REEL" => &[Button::West],
        "Next" => &[Button::LeftShoulder],
        // The two sides of a ship are its first two abilities.
        "Left" => &[Button::West],
        "Right" => &[Button::North],
        _ => &[],
    }
}

/// The button's name in a small dark disc, or a bar for a longer one.
pub fn badge(hud: &mut Hud, at: Vec2, kind: Kind, button: Button) {
    let (name, color) = kind.name(button);
    if name.is_empty() {
        return;
    }
    let sign = name.len() > 2;
    let wide = if name.len() == 2 { 25.0 } else { 19.0 };
    let rect = Rect::around(at, Vec2::new(wide, 19.0));
    hud.rounded(Rect { min: rect.min - 1.5, max: rect.max + 1.5 }, 11.0, [0.80, 0.86, 0.96, 0.95]);
    hud.rounded(rect, 9.5, [0.09, 0.10, 0.16, 1.0]);
    if !sign {
        let em = if name.len() == 2 { 12.0 } else { 14.0 };
        return hud.label(at, Face::Bold, em, color, name);
    }
    let mut line = |from: Vec2, to: Vec2, color: Color| {
        let (way, middle) = (to - from, (from + to) * 0.5);
        let before = hud.turn.replace((middle, way.to_angle()));
        hud.rounded(Rect::around(middle, Vec2::new(way.length() + 2.0, 2.0)), 1.0, color);
        hud.turn = before;
    };
    let corner = |x: f32, y: f32| at + Vec2::new(x, y) * 4.5;
    match name {
        "cross" => {
            line(corner(-1.0, -1.0), corner(1.0, 1.0), color);
            line(corner(-1.0, 1.0), corner(1.0, -1.0), color);
        }
        "square" => {
            let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            (0..4).for_each(|i| line(corners[i], corners[(i + 1) % 4], color));
        }
        "triangle" => {
            let corners = [corner(0.0, -1.2), corner(1.1, 0.8), corner(-1.1, 0.8)];
            (0..3).for_each(|i| line(corners[i], corners[(i + 1) % 3], color));
        }
        "circle" => hud.disc(Disc { center: at, radius: 5.5 }, color, 2.0),
        _ => (-1i8..=1).for_each(|i| line(corner(-1.0, f32::from(i) * 0.8), corner(1.0, f32::from(i) * 0.8), WHITE)),
    }
}

/// How the controller stands. Up and right are positive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct State {
    pub left: Vec2,
    pub right: Vec2,
    pub triggers: Vec2,
    pub buttons: u32,
}

#[derive(Default)]
pub struct Pad {
    pub kind: Kind,
    state: State,
    was: u32,
    /// Pressed since the last frame, and perhaps let go again already.
    brief: u32,
    /// It was used later than a finger: its names show, and the buttons for the thumbs do not.
    pub active: bool,
    held: Option<Vec2>,
    wait: f32,
}

/// (R) As the launcher's: a stick at rest is never quite in the middle.
const DEAD: f32 = 0.25;
/// (R) From here on a trigger is pressed.
const PULLED: f32 = 0.35;
/// How long a direction is held before it goes on by itself, and then from one step to the next, as in the launcher.
const FIRST_S: f32 = 0.35;
const NEXT_S: f32 = 0.12;

/// The stick beyond its dead middle, up to length 1.
fn live(stick: Vec2) -> Vec2 {
    if !stick.is_finite() {
        return Vec2::ZERO;
    }
    stick.normalize_or_zero() * ((stick.length() - DEAD) / (1.0 - DEAD)).clamp(0.0, 1.0)
}

impl Pad {
    /// From the shell, whenever something of it changes or once a frame. `None`: it is gone.
    pub fn set(&mut self, state: Option<State>, kind: Kind) {
        self.kind = kind;
        let Some(mut state) = state else {
            self.active = false;
            (self.state, self.brief) = (State::default(), 0);
            return;
        };
        for (pull, button) in state.triggers.to_array().into_iter().zip([Button::LeftTrigger, Button::RightTrigger]) {
            if pull > PULLED {
                state.buttons |= button.bit();
            }
        }
        self.brief |= state.buttons & !self.state.buttons;
        self.state = state;
    }

    /// For the scripts: press or let go of one button.
    pub fn press(&mut self, button: Button, down: bool) {
        if down {
            self.state.buttons |= button.bit();
        } else {
            self.state.buttons &= !button.bit();
        }
    }

    pub fn sticks(&mut self, left: Vec2, right: Vec2) {
        (self.state.left, self.state.right) = (left, right);
    }

    pub fn left(&self) -> Vec2 {
        live(self.state.left)
    }

    pub fn right(&self) -> Vec2 {
        live(self.state.right)
    }

    /// The cross as a stick: right and up are positive.
    pub fn cross(&self) -> Vec2 {
        let held = |button| f32::from(u8::from(self.holds(button)));
        Vec2::new(held(Button::Right) - held(Button::Left), held(Button::Up) - held(Button::Down)).normalize_or_zero()
    }

    /// Whether it is used, or was until this frame.
    pub fn stirs(&self) -> bool {
        self.active || self.was != 0
    }

    pub fn is_used(&self) -> bool {
        self.buttons() != 0 || self.left() != Vec2::ZERO || self.right() != Vec2::ZERO
    }

    fn buttons(&self) -> u32 {
        self.state.buttons | self.brief
    }

    pub fn holds(&self, button: Button) -> bool {
        self.buttons() & button.bit() != 0
    }

    pub fn pressed(&self, button: Button) -> bool {
        self.holds(button) && self.was & button.bit() == 0
    }

    pub fn let_go(&self, button: Button) -> bool {
        !self.holds(button) && self.was & button.bit() != 0
    }

    /// The way to the next button of a menu, by the cross or the left stick; it repeats while it is held. Down is
    /// positive, as on the screen.
    pub fn step(&mut self, dt: f32) -> Option<Vec2> {
        let cross = [(Button::Up, Vec2::NEG_Y), (Button::Down, Vec2::Y), (Button::Left, Vec2::NEG_X), (Button::Right, Vec2::X)];
        let stick = self.left();
        let way = cross.into_iter().find(|(button, _)| self.holds(*button)).map(|(_, way)| way).or_else(|| {
            (stick.length() > 0.4).then(|| if stick.x.abs() > stick.y.abs() { Vec2::new(stick.x.signum(), 0.0) } else { Vec2::new(0.0, -stick.y.signum()) })
        });
        let same = way.is_some() && self.held == way;
        self.wait = if same { self.wait - dt } else { FIRST_S };
        self.held = way;
        if same && self.wait > 0.0 {
            return None;
        }
        if same {
            self.wait = NEXT_S;
        }
        way
    }

    /// At the end of a frame: what is held now was not pressed anew.
    pub fn done(&mut self) {
        self.was = self.buttons();
        self.brief = 0;
    }
}

/// The nearest of the `rects` from here in this way: what lies straight ahead comes before what is nearer but aside.
pub fn beside(from: Rect, way: Vec2, rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    let cost = |rect: &Rect| {
        let by = rect.center() - from.center();
        let ahead = by.dot(way);
        // How far the two miss each other to the side.
        let aside = by.dot(way.perp()).abs();
        let half = |rect: &Rect| (rect.size() * 0.5).dot(way.perp().abs());
        let gap = (aside - half(rect) - half(&from)).max(0.0);
        (ahead > 4.0 && ahead > gap * 0.5).then_some(ahead + aside * 0.5 + gap * 3.0)
    };
    rects.filter_map(|rect| Some((cost(&rect)?, rect))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, rect)| rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cross_goes_to_what_lies_straight_ahead() {
        let at = |x: f32, y: f32| Rect::around(Vec2::new(x, y), Vec2::new(80.0, 40.0));
        // Two columns of buttons and one far below.
        let all = [at(0.0, 0.0), at(100.0, 0.0), at(0.0, 50.0), at(100.0, 60.0), at(60.0, 300.0)];
        let go = |from: usize, way| beside(all[from], way, all.into_iter());
        assert_eq!(go(0, Vec2::X), Some(all[1]));
        assert_eq!(go(0, Vec2::Y), Some(all[2]));
        assert_eq!(go(1, Vec2::Y), Some(all[3]));
        assert_eq!(go(3, Vec2::Y), Some(all[4]));
        assert_eq!(go(0, Vec2::NEG_Y), None);
    }

    #[test]
    fn a_direction_repeats_and_a_button_is_pressed_once() {
        let mut pad = Pad::default();
        pad.press(Button::Down, true);
        assert!(pad.pressed(Button::Down));
        assert_eq!([0.1; 6].map(|dt| pad.step(dt).is_some()), [true, false, false, false, true, false]);
        pad.done();
        assert!(!pad.pressed(Button::Down) && pad.holds(Button::Down));
        // A stick that rests a little beside its middle does nothing.
        pad.set(Some(State { left: Vec2::new(0.15, -0.1), triggers: Vec2::new(0.0, 0.9), ..State::default() }), Kind::Xbox);
        assert!(pad.left() == Vec2::ZERO && pad.pressed(Button::RightTrigger) && pad.let_go(Button::Down));
    }
}
