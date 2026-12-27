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
        if !self.pad.active {
            self.ui.focus = None;
        }
        self.pad.done();
        self.ui.pad = self.pad.active.then_some(self.pad.kind);
        self.input.padded = self.pad.active;
    }

    fn steer_world(&mut self, fights: bool, dt: f32) {
        let look = self.pad.right();
        // Slow near the middle, for aiming.
        self.input.turn(Vec2::new(look.x, -look.y) * look.length() * LOOK * dt);
        let press = |app: &mut Self, key: Key| {
            app.input.key(key, true);
            app.input.key(key, false);
        };
        // A does what can be done here, and jumps where there is nothing; B the first alone.
        let deed = !fights && !self.input.idle;
        if self.pad.pressed(Button::South) {
            match &self.ui.focus {
                Some(focus) => self.input.click(focus.rect.center()),
                None => press(self, if deed { Key::Act } else { Key::Jump }),
            }
        }
        if self.pad.pressed(Button::East) && deed {
            press(self, Key::Act);
        }
        let abilities = [(Button::West, 2), (Button::North, 3), (Button::LeftShoulder, 4), (Button::RightShoulder, 5)];
        for (button, slot) in abilities {
            if self.pad.pressed(button) {
                press(self, Key::Number(slot));
            }
        }
        self.again -= dt;
        if let Some(place) = self.labelled(&["SHOOT"]) {
            // Held, it charges.
            if self.pad.pressed(Button::RightTrigger) {
                self.input.point(finger(Button::RightTrigger), Phase::Down, place.center());
            }
        } else if self.pad.pressed(Button::RightTrigger) || self.pad.holds(Button::RightTrigger) && self.again <= 0.0 {
            self.again = AGAIN_S;
            press(self, Key::Number(1));
        }
        if self.pad.pressed(Button::LeftTrigger) {
            self.push_label(&["Next"]);
        }
        if self.pad.pressed(Button::RightStick) {
            self.dance = true;
        }
        let cross = [Button::Up, Button::Left, Button::Right, Button::Down];
        for (slot, button) in cross.into_iter().enumerate() {
            if !self.pad.pressed(button) {
                continue;
            }
            if fights {
                // The four places for things of the bag.
                if let Some(place) = self.ui.things[slot] {
                    self.input.click(place.center());
                }
            } else {
                const SCREENS: [(&str, &str); 4] = [("social", "main"), ("map", "atlas"), ("jobs", "main"), ("bag", "main")];
                let (owner, name) = SCREENS[slot];
                self.desk.screens.open(feature::Open { owner, name, beside: false });
            }
        }
        if self.pad.pressed(Button::View) {
            self.desk.screens.open(feature::Open { owner: "quests", name: "journal", beside: false });
        }
        // Whatever clicked was no finger.
        self.input.touched = false;
    }

    /// A race or a ship: every round button has its own, and the start and the end one main button.
    fn steer_drive(&mut self) {
        if self.pad.pressed(Button::South)
            && let Some(focus) = &self.ui.focus
        {
            return self.input.click(focus.rect.center());
        }
        for (_, button) in Button::NAMES {
            let round = self.ui.labels.iter().find(|label| pad::of_round(&label.text) == Some(button));
            if let Some(place) = round.filter(|_| self.pad.pressed(button)).map(|label| label.rect.center()) {
                self.input.point(finger(button), Phase::Down, place);
            }
        }
    }

    fn labelled(&self, labels: &[&str]) -> Option<Rect> {
        self.ui.labels.iter().rev().find(|label| labels.contains(&label.text.as_str())).map(|label| label.rect)
    }

    fn push_label(&mut self, labels: &[&str]) {
        if let Some(place) = self.labelled(labels) {
            self.input.click(place.center());
        }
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
