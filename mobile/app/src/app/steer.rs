//! What a game controller does: in the world it walks, looks and fights, in a menu it goes from button to button.
use super::*;
use crate::{
    input::Phase,
    pad::{self, Button},
    ui::Label,
};

/// A button's finger on the screen, unlike any other's.
fn finger(button: Button) -> u64 {
    u64::MAX - 100 - button as u64
}

/// (R) How fast the right stick turns the camera and moves a list, in points a second.
const LOOK: f32 = 420.0;
const LIST: f32 = 620.0;
/// (R) While the attack is held it is asked for again after so long.
const AGAIN_S: f32 = 0.25;
/// (R) A screen that comes by itself is not answered for so long, by a press that was meant for a jump; and it came
/// by itself when nothing was chosen for so long.
const HUSH_S: f32 = 0.4;
const CHOSE_S: f32 = 0.5;

impl App {
    /// Once a frame, before anything else hears of it.
    pub(super) fn steer(&mut self, dt: f32) {
        if self.input.touched {
            self.pad.active = false;
        }
        if self.pad.is_used() {
            (self.pad.active, self.input.touched) = (true, false);
        }
        self.input.pushed = Vec2::ZERO;
        for (_, button) in Button::NAMES {
            if self.pad.let_go(button) {
                self.input.point(finger(button), Phase::Up, Vec2::ZERO);
            }
        }
        if self.pad.active {
            let window = matches!(self.input.mode(), Mode::Window | Mode::Board);
            let menus = window || self.failure().is_some() || !self.desk.screens.shown().is_empty();
            (self.chose, self.hush) = (self.chose + dt, self.hush - dt);
            let newest = self.desk.screens.shown().last().copied();
            if std::mem::replace(&mut self.newest, newest) != newest && self.chose > CHOSE_S {
                self.hush = HUSH_S;
            }
            if menus {
                self.runs = false;
                self.steer_menu(dt);
            } else {
                // Such as "Got it" under a hint: what is offered over the world.
                let first = self.ui.first;
                self.ui.focus = self.ui.labels.iter().find(|label| first.is_some_and(|first| label.rect.holds(first.center()))).cloned();
                self.input.pushed = self.pad.left();
                match self.input.mode() {
                    Mode::Drive => self.steer_drive(),
                    mode => self.steer_world(mode == Mode::Fight, dt),
                }
            }
            if self.pad.pressed(Button::Menu) && !self.choosing() {
                if menus {
                    self.back();
                } else {
                    self.desk.screens.open(MENU);
                }
            }
        }
        // What comes after these was asked for.
        let asks = [Button::East, Button::Menu, Button::View, Button::Up, Button::Down, Button::Left, Button::Right];
        if asks.into_iter().any(|button| self.pad.pressed(button)) {
            self.chose = 0.0;
        }
        if !self.pad.active {
            (self.ui.focus, self.runs) = (None, false);
        }
        self.pad.done();
        self.ui.pad = self.pad.active.then_some(self.pad.kind);
        self.input.padded = self.pad.active;
    }

    /// The keys are those of the launcher's `gamepad.json`, so that a player finds the same on a computer and here.
    fn steer_world(&mut self, fights: bool, dt: f32) {
        let look = self.pad.right();
        // Slow near the middle, for aiming.
        self.input.turn(Vec2::new(look.x, -look.y) * look.length() * LOOK * dt);
        // A match has the buttons and the cross for itself.
        let plays = self.round(Button::South).is_some();
        let pressed = self.press_rounds();
        let has = |button| pressed.contains(&button);
        let press = |app: &mut Self, key: Key| {
            app.input.key(key, true);
            app.input.key(key, false);
        };
        if has(Button::South) {
            press(self, Key::Jump);
        }
        if has(Button::East) && !fights && !self.input.idle {
            press(self, Key::Act);
        }
        self.again -= dt;
        let held = self.pad.holds(Button::West) && self.again <= 0.0 && self.round(Button::West).is_none();
        if has(Button::West) || held {
            self.again = AGAIN_S;
            press(self, Key::Number(1));
        }
        for (button, slot) in [(Button::North, 2), (Button::RightShoulder, 3), (Button::RightTrigger, 4), (Button::RightStick, 5)] {
            if has(button) {
                press(self, Key::Number(slot));
            }
        }
        if plays {
            self.input.pushed = (self.input.pushed + self.pad.cross()).clamp_length_max(1.0);
        } else {
            self.runs ^= has(Button::LeftStick);
            self.runs &= self.input.pushed.y.abs() < 0.5;
            if self.runs {
                self.input.pushed.y = 1.0;
            }
            const SCREENS: [(Button, &str, &str); 5] = [
                (Button::Up, "quests", "journal"),
                (Button::Down, "bag", "things"),
                (Button::Left, "map", "atlas"),
                (Button::Right, "bag", "worn"),
                (Button::View, "jobs", "main"),
            ];
            if let Some((_, owner, name)) = SCREENS.into_iter().find(|(button, ..)| has(*button)) {
                self.desk.screens.open(feature::Open { owner, name, beside: false });
            }
        }
        // Whatever clicked was no finger.
        self.input.touched = false;
    }

    /// A race or a ship: every round button has its own.
    fn steer_drive(&mut self) {
        self.input.pushed = (self.input.pushed + self.pad.cross()).clamp_length_max(1.0);
        self.press_rounds();
    }

    /// The round button on the screen that this one of the controller works.
    fn round(&self, button: Button) -> Option<Vec2> {
        let label = self.ui.labels.iter().rev().find(|label| pad::of_round(&label.text).contains(&button))?;
        Some(label.rect.center())
    }

    /// Press what is offered and the round buttons, for as long as the controller's are held. What was pressed and
    /// had none of them.
    fn press_rounds(&mut self) -> Vec<Button> {
        let mut rest = Vec::new();
        for (_, button) in Button::NAMES {
            if !self.pad.pressed(button) {
                continue;
            }
            let offered = self.ui.focus.as_ref().filter(|_| button == Button::South).map(|focus| focus.rect.center());
            match offered.or_else(|| self.round(button)) {
                Some(place) => self.input.point(finger(button), Phase::Down, place),
                None => rest.push(button),
            }
        }
        rest
    }

    fn steer_menu(&mut self, dt: f32) {
        // Only what lies on top can be pressed.
        let top = self.ui.labels.iter().map(|label| label.layer).max().unwrap_or(0);
        let labels: Vec<_> = self.ui.labels.iter().filter(|label| label.layer == top).cloned().collect();
        let nearest = |to: Vec2, text: Option<&str>| {
            let same = labels.iter().filter(|label| text.is_none_or(|text| label.text == text));
            same.min_by(|a, b| a.rect.center().distance(to).total_cmp(&b.rect.center().distance(to)))
        };
        // A list may have moved, or another screen has come: the same button again, then the one in its place.
        let before = self.ui.focus.take().filter(|focus| focus.layer == top);
        let stays = before.and_then(|focus| nearest(focus.rect.center(), Some(&focus.text)).or(nearest(focus.rect.center(), None)));
        // What the screen offers first, else what stands first and is not the way out.
        let first = || {
            let main = self.ui.first.and_then(|main| labels.iter().find(|label| label.rect.holds(main.center())));
            let order = |label: &&Label| label.rect.min.y * 8.0 + label.rect.min.x;
            let ways = labels.iter().filter(|label| !matches!(label.text.as_str(), "Back" | "Close"));
            main.or_else(|| ways.min_by(|a, b| order(a).total_cmp(&order(b)))).or(labels.first())
        };
        let focus = stays.or_else(first).cloned();
        let step = self.pad.step(dt);
        self.ui.focus = match (&focus, step) {
            (Some(from), Some(way)) => {
                let next = pad::beside(from.rect, way, labels.iter().map(|label| label.rect));
                let next = next.and_then(|rect| labels.iter().find(|label| label.rect == rect)).cloned();
                if next.is_none() {
                    // Nothing more in sight: a list may have more.
                    self.ui.wheel += way.y * 60.0;
                }
                next.or(focus)
            }
            _ => focus,
        };
        let pages = [(Button::LeftShoulder, -200.0), (Button::RightShoulder, 200.0)];
        self.ui.wheel += pages.iter().filter(|(button, _)| self.pad.pressed(*button)).map(|(_, by)| by).sum::<f32>();
        self.ui.wheel -= self.pad.right().y * LIST * dt;
        if let Some(focus) = &self.ui.focus {
            let at = focus.rect.center();
            if self.pad.pressed(Button::South) && self.hush <= 0.0 {
                self.chose = 0.0;
                self.input.point(finger(Button::South), Phase::Down, at);
            }
        }
        // The line of a fishing rod.
        if self.pad.pressed(Button::West)
            && let Some(at) = self.round(Button::West)
        {
            self.input.point(finger(Button::West), Phase::Down, at);
        }
        if self.pad.pressed(Button::East) {
            self.back();
        }
        self.input.touched = false;
    }

    /// How strongly the controller is to shake since this was asked last, 0 to 1.
    pub fn take_shake(&mut self) -> f32 {
        let shake = std::mem::take(&mut self.desk.shake);
        if self.pad.active { shake } else { 0.0 }
    }
}
