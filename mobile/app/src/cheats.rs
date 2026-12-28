//! The switch for cheats in the player's own world. It belongs to this device, like the answer in `age.rs`, and
//! does not travel with a world. The screens ask here; the thread that has the solo server gives and takes the
//! right (`freerealms_net::Solo::let_cheat`), so it reaches no other world.
use crate::{age, session, worlds};
use freerealms_net::{Solo, SoloConfig};
use serde_json::json;
use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

/// The field in `settings.json`. Missing until the player has turned it on once.
const FIELD: &str = "cheats";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Standing {
    #[default]
    Off,
    /// The world has not answered yet.
    Turning,
    On,
    /// It could not be done, so it is still `on` or not.
    Failed { why: String, on: bool },
}

impl Standing {
    /// What the switch shows. While it cannot be turned off it stays on, so the player can try again.
    pub fn on(&self) -> bool {
        matches!(self, Self::On | Self::Failed { on: true, .. })
    }
}

struct Now {
    standing: Standing,
    /// What the player asked for and nobody took yet.
    wanted: Option<bool>,
}

static NOW: Mutex<Now> = Mutex::new(Now { standing: Standing::Off, wanted: None });

fn now<T>(act: impl FnOnce(&mut Now) -> T) -> T {
    act(&mut NOW.lock().unwrap_or_else(PoisonError::into_inner))
}

/// How it is in the player's own world. `None` in somebody else's: there are no cheats there.
pub fn standing() -> Option<Standing> {
    worlds::visiting().is_none().then(|| now(|now| now.standing.clone()))
}

/// Whether the player has turned it on before, and so knows what it does.
pub fn known() -> bool {
    worlds::config().is_some_and(|config| age::settings(session::folder(&config))[FIELD].is_boolean())
}

pub fn turn(on: bool) {
    if worlds::visiting().is_none() {
        now(|now| (now.standing, now.wanted) = (Standing::Turning, Some(on)));
    }
}

pub(crate) fn take_wanted() -> Option<bool> {
    now(|now| now.wanted.take())
}

fn wanted(folder: &Path) -> bool {
    age::settings(folder)[FIELD] == true
}

/// Where the solo server is: do as the player asked and keep it for the next time. Without a running world the
/// switch is only kept.
pub(crate) fn set(config: &SoloConfig, solo: Option<&Solo>, on: bool) {
    let folder = session::folder(config);
    let kept = age::keep(folder, FIELD, json!(on)).map_err(|error| error.to_string());
    // Taking the right away does not wait for a full disk.
    let done = match solo {
        Some(solo) if !on || kept.is_ok() => solo.let_cheat(on).and(kept),
        _ => kept,
    };
    tell(done, on);
}

/// After every start of the world: nobody has the right yet.
pub(crate) fn started(config: &SoloConfig, solo: &Solo) {
    let on = wanted(session::folder(config));
    tell(if on { solo.let_cheat(true) } else { Ok(()) }, on);
}

fn tell(done: Result<(), String>, on: bool) {
    let standing = match done {
        Ok(()) if on => Standing::On,
        Ok(()) => Standing::Off,
        Err(error) => {
            log::error!("cheats: {error}");
            let why = if on { "Couldn't turn on cheats. Try again." } else { "Couldn't turn off cheats. Try again." };
            Standing::Failed { why: why.into(), on: !on }
        }
    };
    now(|now| now.standing = standing);
}
