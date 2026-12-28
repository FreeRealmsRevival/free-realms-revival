//! What a player may choose now, for one who has no window: the engine's own checks say it, and a
//! card that player does not know is never named as a target.
use super::{
    run::{ANSWERING, CHOOSING, FIRST_BUTTON, PICKING, Run, player},
    world::prop,
};
use crate::card_match::{Choice, wire};

/// What the turn waits for.
#[derive(Clone, Debug)]
pub(super) enum Asked {
    /// Cards and abilities until "End".
    Plays,
    /// One card or ability in answer to what happens, or none.
    Answer,
    Pick { among: Vec<i32>, may_stop: bool },
    /// One of so many buttons.
    Buttons(usize),
}

impl Run {
    pub(super) fn options(&self, seat: usize) -> Vec<Choice> {
        let turn = self.world.turn as i32;
        let press = |button, state| Choice {
            body: wire::button(player(seat), self.game, [button, turn, state]),
            uses: None,
        };
        match &self.asked {
            None => Vec::new(),
            Some(Asked::Plays) => self.with_plays(seat, press(FIRST_BUTTON, super::run::PLAYING)),
            Some(Asked::Answer) => self.with_plays(seat, press(FIRST_BUTTON, ANSWERING)),
            Some(Asked::Pick { among, may_stop }) => {
                let pick = |card: &i32| {
                    let owner = self.world.owner(*card) as i32;
                    Choice { body: wire::picked(player(seat), self.game, *card, 0, owner), uses: None }
                };
                among.iter().map(pick).chain(may_stop.then(|| press(FIRST_BUTTON, PICKING))).collect()
            }
            Some(Asked::Buttons(count)) => (1..=*count as i32).map(|button| press(button, CHOOSING)).collect(),
        }
    }

    fn with_plays(&self, seat: usize, last: Choice) -> Vec<Choice> {
        let world = &self.world;
        let (hand, on_table) = (world.hand(seat), world.in_play());
        let known = |card: &i32| {
            world.owner(*card) == seat + 1 || self.open.contains(card) || world.number(*card, prop::FACE_DOWN) == 0
        };
        let targets: Vec<i32> = on_table.iter().filter(|card| known(card)).chain(&hand).copied().collect();
        let own = on_table.iter().filter(|card| world.owner(**card) == seat + 1);
        let cards = hand.iter().map(|card| (*card, prop::PLAYS));
        let mut all = Vec::new();
        for (card, list) in cards.chain(own.map(|card| (*card, prop::ABILITIES))) {
            for action in world.actions(card, list) {
                let play = |target: i32| {
                    let name = |card| world.table.archetype(card).unwrap_or(0);
                    let on = (target != 0).then(|| (target, name(target)));
                    let body = wire::play(player(seat), self.game, card, name(card), on, action);
                    Choice { body, uses: Some((card, action)) }
                };
                let aimed = |target: i32| self.ready_to(card, action, false, target).map(|env| env.asked);
                match aimed(0) {
                    Some(false) => all.push(play(0)),
                    Some(true) => {
                        let fits = targets.iter().filter(|target| aimed(**target) == Some(true));
                        all.extend(fits.map(|target| play(*target)));
                    }
                    None => {}
                }
            }
        }
        all.push(last);
        all
    }
}
