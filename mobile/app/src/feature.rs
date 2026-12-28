//! Where a part of the game plugs in: quests, shops, fights, karts. `app.rs` runs the world and the
//! player's walking, and hands everything else to the features listed in `features/mod.rs`.
//!
//! In one frame a feature gets, in this order: the events and packets that came, `update`, a tap or
//! the action button if the player used one, then `hud` and its open `screen`s. All of them get the
//! [`Game`], through which it acts.
use crate::{
    actor::Player,
    app::World,
    cast::{Cast, Person, View},
    ground,
    icons::{Icon, Picture},
    input::{Input, Key, Mode},
    stage::{Mark, On, Paint, Shape, Shot, Stage},
    ui::{self, Ui},
};
use freerealms_net::{Client, Event, Zone, wire::{Op, READ}};
use glam::{Vec2, Vec3};
use std::{collections::{HashMap, VecDeque}, sync::Arc};

/// What the action button does now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Action {
    pub word: String,
    pub icon: Option<Icon>,
    /// Whom or what it is about, to be shown beside the button.
    pub name: String,
    pub who: Option<u64>,
}

impl From<&str> for Action {
    fn from(word: &str) -> Self {
        Self { word: word.into(), ..Self::default() }
    }
}

/// A button of the main menu that opens one of the feature's screens.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub label: &'static str,
    pub icon: Icon,
    pub screen: &'static str,
}

/// Everything is optional but the name. A feature that panics is dropped until the game starts again.
pub trait Feature {
    /// Its name in logs, scripts (`wait shop.main`) and as the owner of modes, marks and screens.
    fn name(&self) -> &'static str;

    /// The packets it gets in [`Feature::packet`]. Several features may want the same ones.
    ///
    /// Some never come here, because [`Feature::event`] tells of them: the families 31 and 43 (a zone),
    /// 77 (a system line) and 125 (an actor moved); 15/3 and 15/4 (chat); 35/1, 35/8 and 35/26 (a
    /// player comes, animations); 38/12 (the player is put somewhere). 35/2 and 35/3 (an NPC comes, an
    /// actor goes) come here too, but only with an effect, and 15/1 (chat) for every channel but the one
    /// for talking aloud. The list is `wire::READ`; a debug build logs a
    /// wish for one of these as an error, and a test fails.
    fn wants(&self) -> &'static [Op] {
        &[]
    }

    fn packet(&mut self, _game: &mut Game, _packet: &[u8]) {}

    /// What the network client reads for everybody: a new zone, actors that come and go, chat. By then
    /// the world knows it. At `Event::Zone` every screen, mode, camera and mark is gone; a
    /// feature that goes on in the new place takes them again.
    fn event(&mut self, _game: &mut Game, _event: &Event) {}

    /// The connection was lost; the player will enter again. Forget what the server has forgotten. As in
    /// a new zone every screen, mode, camera and mark is gone.
    fn reset(&mut self) {}

    /// The app leaves the screen, and time goes on without it.
    fn hidden(&mut self, _game: &mut Game) {}

    /// Once per frame, after the events. `game.dt` is the time since the last one.
    fn update(&mut self, _game: &mut Game) {}

    /// A tap in the world that no button took. True when it was for this feature; when none wants it,
    /// the actor there is selected.
    fn tap(&mut self, _game: &mut Game, _at: Vec2, _actor: Option<u64>) -> bool {
        false
    }

    /// What the action button does now, if this feature has a use for it. The first that has one gets
    /// the button, `talk` as the last of all.
    fn action(&self, _game: &Game) -> Option<Action> {
        None
    }

    /// The action button, while it shows what this feature said in [`Feature::action`]. False when there
    /// was nothing to do after all.
    fn act(&mut self, _game: &mut Game) -> bool {
        false
    }

    /// Small things on the screen while no window is open. Ask `ui.slot` for a place.
    fn hud(&mut self, _game: &mut Game, _ui: &mut Ui) {}

    /// Draw a screen that this feature opened, and do what the player pressed.
    fn screen(&mut self, _game: &mut Game, _screen: &'static str, _ui: &mut Ui) {}

    /// One of its screens is gone: closed by the player, by a change of place or by itself.
    fn closed(&mut self, _game: &mut Game, _screen: &'static str) {}

    fn menu(&self) -> Option<Entry> {
        None
    }
}

/// Whether a feature gets a packet.
pub fn wants(feature: &dyn Feature, packet: &[u8]) -> bool {
    feature.wants().iter().any(|op| op.matches(packet))
}

/// What a feature asks for and never gets, see [`Feature::wants`].
pub fn in_vain(feature: &dyn Feature) -> impl Iterator<Item = Op> {
    feature.wants().iter().copied().filter(|op| READ.contains(op))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    pub owner: &'static str,
    pub name: &'static str,
    /// It leaves the world to the player, who can walk away from it.
    pub beside: bool,
}

/// The open screens, the newest on top.
#[derive(Default)]
pub struct Screens {
    open: Vec<Open>,
    /// Those whose features have not been told yet.
    closed: Vec<Open>,
}

impl Screens {
    /// Put a screen on top; one that is open already comes up again. One that closed a moment ago, with
    /// the place for example, is open again: told of its end now, its owner would drop what it shows.
    pub fn open(&mut self, screen: Open) {
        for all in [&mut self.open, &mut self.closed] {
            all.retain(|one| (one.owner, one.name) != (screen.owner, screen.name));
        }
        self.open.push(screen);
    }

    pub fn close(&mut self, owner: &str, name: &str) {
        let gone = self.open.iter().position(|one| (one.owner, one.name) == (owner, name));
        self.closed.extend(gone.map(|at| self.open.remove(at)));
    }

    /// Close the newest.
    pub fn back(&mut self) {
        self.closed.extend(self.open.pop());
    }

    pub fn clear(&mut self) {
        self.closed.append(&mut self.open);
    }

    pub fn is_open(&self, owner: &str, name: &str) -> bool {
        self.open.iter().any(|one| (one.owner, one.name) == (owner, name))
    }

    /// The newest window that covers the world.
    pub fn window(&self) -> Option<Open> {
        self.open.iter().rev().find(|one| !one.beside).copied()
    }

    /// What is drawn, from below: the newest window, and what was opened beside or over it.
    pub fn shown(&self) -> Vec<Open> {
        let from = self.open.iter().rposition(|one| !one.beside).unwrap_or(0);
        self.open[from..].to_vec()
    }

    pub fn beside(&self) -> bool {
        self.open.iter().any(|one| one.beside)
    }

    pub fn take_closed(&mut self) -> Vec<Open> {
        std::mem::take(&mut self.closed)
    }
}

/// Whose the input is. Of all who took it the strongest mode has it, in the order `Walk`, `Fight`,
/// `Drive`, `Board`, `Window`, and of equal ones the last; when it leaves, the next one has it. So a
/// blow does not give the controls of walking to who drives, plays a board or is knocked out.
#[derive(Default)]
pub struct Modes(Vec<(&'static str, Mode)>);

impl Modes {
    pub fn take(&mut self, owner: &'static str, mode: Mode) {
        if self.0.last() != Some(&(owner, mode)) {
            self.leave(owner);
            self.0.push((owner, mode));
        }
    }

    pub fn leave(&mut self, owner: &str) {
        self.0.retain(|(one, _)| *one != owner);
    }

    /// Whether somebody drives, whatever lies over it: they put the player where they are.
    pub fn driving(&self) -> bool {
        self.0.iter().any(|(_, mode)| *mode == Mode::Drive)
    }

    pub fn now(&self) -> (&'static str, Mode) {
        self.0.iter().copied().max_by_key(|(_, mode)| *mode).unwrap_or_default()
    }
}

/// The camera behind the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

/// What the features share and the app reads.
pub struct Desk {
    pub screens: Screens,
    pub modes: Modes,
    pub stage: Stage,
    pub follow: Follow,
    /// The actor the player chose.
    pub selected: Option<u64>,
    /// Whom the action button is about while nobody is chosen: their name stands out like a chosen one's.
    pub meant: Option<u64>,
    /// Who was chosen for the player, as the one of a quest. An attacker takes their place.
    pub offered: Option<u64>,
    /// What was said, with the seconds it still shows. It waits while a window or panels leave it no room.
    pub lines: VecDeque<(String, f32)>,
    /// Something is wrong and stays so: it is on the screen until this is `None` again.
    pub warning: Option<String>,
    /// The player's own name, and their head as a picture once it is painted.
    pub name: String,
    pub portrait: Option<Arc<Picture>>,
    /// Where the player is; `None` before the first zone.
    pub zone: Option<Zone>,
    /// Draw the player's own body. A feature that puts them into a kart draws it itself.
    pub show_me: bool,
    /// The goals of a battle or game stand at the right edge, in place of the quest list.
    pub goals: bool,
    /// The buttons of a fight stand in two rows: the goals above them have less room.
    pub high_buttons: bool,
    /// Where the way on the ground to the quest's goal leads next: along the roads, not straight to the goal.
    pub ahead: Option<Vec3>,
    /// Who offers a quest or gives thanks for one, while that is on the screen: the camera looks at them.
    pub speaker: Option<u64>,
    /// Who offered the last quest: they speak once its card is up.
    pub offers: Option<u64>,
    /// Whom the player fights here, with how much of their health is left, 0 to 1: a bar floats over them.
    pub foes: HashMap<u64, f32>,
    /// The one whose bar is at the top.
    pub boss: Option<u64>,
    /// The run that the player left with the Quit button that all games share.
    pub given_up: Option<i32>,
    /// The buttons of a fight are there, also while an enemy is only near.
    pub armed: bool,
    /// The player is in a house or on a farm, their own or somebody else's.
    pub housed: bool,
    /// The piece of furniture that the player moves now, by its actor.
    pub in_hand: Option<u64>,
    /// The button of a fight for what is no enemy was pressed: it does what the action button does outside of one.
    pub uses: bool,
    /// How strongly a controller is to shake, 0 to 1.
    pub shake: f32,
    /// A test plays: features may show their test screens.
    pub testing: bool,
}

impl Desk {
    /// Whether somebody talks with the player, who then does not walk.
    pub fn talks(&self) -> bool {
        self.speaker.is_some() || self.screens.shown().iter().any(|open| open.owner == "talk")
    }

    pub fn new(follow: Follow) -> Self {
        Self {
            screens: Screens::default(),
            modes: Modes::default(),
            stage: Stage::default(),
            follow,
            selected: None,
            meant: None,
            name: String::new(),
            portrait: None,
            offered: None,
            lines: VecDeque::new(),
            warning: None,
            zone: None,
            show_me: true,
            goals: false,
            high_buttons: false,
            ahead: None,
            speaker: None,
            offers: None,
            foes: HashMap::new(),
            boss: None,
            given_up: None,
            armed: false,
            housed: false,
            in_hand: None,
            uses: false,
            shake: 0.0,
            testing: false,
        }
    }

    /// Whether the bar at the bottom is there: not while the player drives, plays or talks.
    pub fn bars(&self) -> bool {
        matches!(self.mode(), Mode::Walk | Mode::Fight) && !self.screens.beside()
    }

    /// The same for what a fight or a game has no room for.
    pub fn calm(&self) -> bool {
        self.bars() && self.mode() == Mode::Walk && !self.goals
    }

    /// Nothing that a feature opened or took outlives the place it was in.
    pub fn leave_place(&mut self) {
        (self.speaker, self.offers) = (None, None);
        self.foes.clear();
        self.boss = None;
        (self.armed, self.uses) = (false, false);
        self.screens.clear();
        self.modes = Modes::default();
        self.stage.clear();
        self.meant = None;
        (self.selected, self.show_me, self.goals, self.ahead, self.given_up) = (None, true, false, None, None);
    }

    /// The player themselves chose nobody.
    pub fn free(&self) -> bool {
        self.selected.is_none() || self.selected == self.offered
    }

    /// Let go of everything one feature opened, took or put into the world.
    pub fn forget(&mut self, owner: &str) {
        self.screens.open.retain(|screen| screen.owner != owner);
        self.modes.leave(owner);
        self.stage.marks.retain(|(one, _), _| *one != owner);
        self.stage.shot = self.stage.shot.filter(|(one, _)| *one != owner);
        (self.show_me, self.goals) = (true, false);
        self.speaker = None;
        // Only the fight says these, and nobody would take them back.
        if owner == "combat" {
            self.foes.clear();
            self.boss = None;
            (self.armed, self.uses) = (false, false);
        }
    }

    pub fn say(&mut self, line: impl Into<String>) {
        const SHOWN_S: f32 = 7.0;
        const MOST: usize = 6;
        /// (R) More than the rows that one line gets on a tablet.
        const LETTERS: usize = 600;
        let line = line.into();
        let line = ui::head(&line, LETTERS);
        // A greeting said again and again behind a window stands there once.
        self.lines.retain(|(old, _)| old != line);
        self.lines.push_back((line.into(), SHOWN_S));
        if self.lines.len() > MOST {
            self.lines.pop_front();
        }
    }

    pub fn mode(&self) -> Mode {
        if self.screens.window().is_some() { Mode::Window } else { self.modes.now().1 }
    }
}

/// The game as a feature sees and moves it.
pub struct Game<'a> {
    pub(crate) owner: &'static str,
    /// Everybody else, and the client's files as `cast.library`.
    pub cast: &'a mut Cast,
    pub player: &'a mut Player,
    pub input: &'a mut Input,
    pub desk: &'a mut Desk,
    /// `None` while there is no connection.
    pub client: Option<&'a Client>,
    pub(crate) world: Option<&'a World>,
    /// Keys that went down in this frame.
    pub pressed: &'a [Key],
    /// The camera of the last frame: `view.point` finds a place on the screen.
    pub view: View,
    pub dt: f32,
    pub time: f32,
}

impl Game<'_> {
    /// Let go of everything that the owner took. Who holds the player on a ride or wants the tilt says so
    /// in every frame, so both are free without asking whose they were.
    pub(crate) fn forget(&mut self) {
        self.desk.forget(self.owner);
        self.input.tilt.wanted = false;
        self.cast.ride(On::Me, None);
    }

    /// Send a request, made by a function of `freerealms_net::wire`.
    pub fn send(&self, request: &[u8]) {
        if let Some(client) = self.client {
            client.send(request);
        }
    }

    /// The player's own guid, 0 without a connection.
    pub fn me(&self) -> u64 {
        self.client.map_or(0, Client::guid)
    }

    /// Show a line to the player, beside panels and after a window: what a window has to say stands in it.
    pub fn say(&mut self, line: impl Into<String>) {
        self.desk.say(line);
    }

    pub fn person(&self, guid: u64) -> Option<&Person> {
        self.cast.get(guid)
    }

    /// The middle of somebody's head on the screen.
    pub fn head(&self, guid: u64) -> Option<Vec2> {
        /// (R) Of the height of a body with its hat, as measured in pictures.
        const HEAD: f32 = 0.80;
        let person = self.person(guid)?;
        self.view.point(person.feet.lerp(person.top(), HEAD))
    }

    /// A sound of the interface, by the client's name for it.
    pub fn hear(&mut self, name: &str) {
        self.cast.sound.play_named(name, crate::sound::At::Everywhere);
    }

    /// How far an actor is, in metres.
    pub fn distance(&self, guid: u64) -> Option<f32> {
        self.person(guid).map(|person| person.feet.distance(self.player.feet))
    }

    /// Open one of this feature's screens over the world.
    pub fn open(&mut self, screen: &'static str) {
        self.desk.screens.open(Open { owner: self.owner, name: screen, beside: false });
    }

    /// Open a screen that lets the player go on walking.
    pub fn open_beside(&mut self, screen: &'static str) {
        self.desk.screens.open(Open { owner: self.owner, name: screen, beside: true });
    }

    pub fn close(&mut self, screen: &str) {
        self.desk.screens.close(self.owner, screen);
    }

    pub fn is_open(&self, screen: &str) -> bool {
        self.desk.screens.is_open(self.owner, screen)
    }

    /// Own the fingers in this mode until [`Game::leave`], unless another feature has a stronger one:
    /// see [`Modes`]. Nothing held before goes on, but between walking and a fight.
    pub fn take(&mut self, mode: Mode) {
        self.desk.modes.take(self.owner, mode);
    }

    pub fn leave(&mut self) {
        self.desk.modes.leave(self.owner);
    }

    /// Whether this feature has the input, with no window over it.
    pub fn mine(&self) -> bool {
        self.desk.modes.now().0 == self.owner && self.desk.screens.window().is_none()
    }

    /// Point the camera, every frame or once for a still one.
    pub fn shoot(&mut self, shot: Shot) {
        self.desk.stage.shot = Some((self.owner, shot));
    }

    /// Give the camera back to the player.
    pub fn unshoot(&mut self) {
        if self.desk.stage.shot.is_some_and(|(owner, _)| owner == self.owner) {
            self.desk.stage.shot = None;
        }
    }

    /// Put something on an actor or a place, or change it; it stays until [`Game::unmark`].
    pub fn mark(&mut self, name: impl Into<String>, on: On, shape: Shape) {
        self.desk.stage.marks.insert((self.owner, name.into()), Mark { on, shape });
    }

    pub fn unmark(&mut self, name: impl Into<String>) {
        self.desk.stage.marks.remove(&(self.owner, name.into()));
    }

    /// Simple shapes in the world, for this frame only.
    pub fn paint(&mut self) -> &mut Paint {
        &mut self.desk.stage.paint
    }

    /// The height of the ground under a point, at most `up` above it.
    pub fn floor(&self, at: Vec3, up: f32) -> Option<f32> {
        ground::floor(self.world?.regions().map(|region| &region.ground), at, up)
    }

    /// How far a ray goes before the world stops it, up to `reach`.
    pub fn free(&self, from: Vec3, way: Vec3, reach: f32) -> f32 {
        self.world.map_or(reach, |world| {
            ground::clear(world.regions().map(|region| &region.ground), from, way.normalize_or_zero(), reach)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features;

    struct Listener;
    impl Feature for Listener {
        fn name(&self) -> &'static str {
            "listener"
        }
        fn wants(&self) -> &'static [Op] {
            &[Op::Family(33), Op::Kind(26, 3)]
        }
    }

    #[test]
    fn packets_go_to_those_who_want_them() {
        assert!(wants(&Listener, &[33, 0]) && wants(&Listener, &[26, 0, 3, 0, 9]));
        assert!(!wants(&Listener, &[26, 0, 4, 0]) && !wants(&Listener, &[]));
        // The registered ones: a menu is for a talk, but `social` looks whether a player's has a duel. Every name is
        // its own.
        let all = features::all();
        let readers: Vec<_> = all.iter().filter(|f| wants(f.as_ref(), &[26, 0, 9, 0])).map(|f| f.name()).collect();
        assert_eq!(readers, ["social", "talk"]);
        let mut names: Vec<_> = all.iter().map(|f| f.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
        for feature in &all {
            assert_eq!(in_vain(feature.as_ref()).next(), None, "{} gets this as an event", feature.name());
        }
    }

    #[test]
    fn a_screen_that_is_open_again_is_not_told_as_closed() {
        let card = Open { owner: "quests", name: "card", beside: false };
        let mut screens = Screens::default();
        screens.open(card);
        screens.clear();
        screens.open(card);
        assert_eq!((screens.shown(), screens.take_closed()), (vec![card], vec![]));
    }

    #[test]
    fn screens_close_from_the_top_and_tell_their_owners() {
        let screen = |owner, name, beside| Open { owner, name, beside };
        let (talk, shop, item) = (screen("talk", "panel", true), screen("shop", "main", false), screen("shop", "item", false));
        let mut screens = Screens::default();
        screens.open(talk);
        assert!(screens.window().is_none() && screens.beside());
        screens.open(shop);
        screens.open(item);
        screens.open(item);
        assert_eq!((screens.window(), screens.shown()), (Some(item), vec![item]));
        screens.back();
        assert_eq!(screens.shown(), [shop]);
        screens.close("shop", "main");
        screens.close("shop", "main");
        assert_eq!((screens.shown(), screens.take_closed()), (vec![talk], vec![item, shop]));
        screens.back();
        screens.back();
        assert_eq!((screens.take_closed(), screens.shown()), (vec![talk], vec![]));
    }

    #[test]
    fn the_input_goes_back_to_who_had_it_before() {
        let mut modes = Modes::default();
        modes.take("combat", Mode::Fight);
        modes.take("kart", Mode::Drive);
        modes.take("kart", Mode::Drive);
        assert_eq!(modes.now(), ("kart", Mode::Drive));
        modes.leave("kart");
        assert_eq!(modes.now(), ("combat", Mode::Fight));
        modes.leave("combat");
        assert_eq!(modes.now(), ("", Mode::Walk));
    }

    #[test]
    fn a_blow_does_not_give_the_controls_back_to_who_is_knocked_out() {
        let mut modes = Modes::default();
        modes.take("knockout", Mode::Board);
        modes.take("combat", Mode::Fight);
        assert_eq!(modes.now(), ("knockout", Mode::Board));
        modes.leave("knockout");
        assert_eq!(modes.now(), ("combat", Mode::Fight));
        modes.take("boss", Mode::Fight);
        assert_eq!(modes.now().0, "boss", "of equals the last");
    }
}
