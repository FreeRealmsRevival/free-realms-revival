//! What each player did in one match, for the achievements. The card client keeps the same numbers
//! for its own practice games and counts them this way (`104614d0`, `10470540`), but tells the
//! server only who won. So they count in matches between players, which the server plays itself.
use super::{
    run::Run,
    world::{kind, prop},
};
use crate::card_match::Feats;

/// Printed spheres. A card without one is a hero (`104706b8`).
const SPHERES: [(i32, &str, &str); 4] = [
    (90_002, "tcg_cards_played:nature", "tcg_cards_destroyed:nature"),
    (90_006, "tcg_cards_played:chaos", "tcg_cards_destroyed:chaos"),
    (90_007, "tcg_cards_played:machine", "tcg_cards_destroyed:machine"),
    (90_008, "tcg_cards_played:order", "tcg_cards_destroyed:order"),
];

impl Run {
    fn sphere(&self, card: i32) -> Option<(i32, &'static str, &'static str)> {
        let sphere = self.world.number(card, prop::SPHERE);
        SPHERES.into_iter().find(|one| one.0 == sphere)
    }

    fn done_once(&mut self, seat: usize, what: &'static str) {
        *self.feats[seat % 2].entry(what).or_default() += 1;
    }

    /// `card` came out of its owner's hand, face up.
    pub(super) fn note_played(&mut self, card: i32) {
        let Some(seat) = self.world.owner(card).checked_sub(1) else {
            return;
        };
        let kind = match self.world.number(card, prop::KIND) {
            kind::CREATURE => "tcg_cards_played_type:creature",
            kind::EVENT => "tcg_cards_played_type:resource",
            kind::TRICK => "tcg_cards_played_type:trick",
            _ => return,
        };
        self.done_once(seat, kind);
        self.done_once(seat, self.sphere(card).map_or("tcg_cards_played_type:hero", |one| one.1));
    }

    /// `card` is destroyed; that counts for the other player, whatever destroyed it. Tricks and
    /// cards that lie face down do not count.
    pub(super) fn note_destroyed(&mut self, card: i32) {
        let hidden = [prop::POINT, prop::FACE_DOWN, prop::FLIP];
        if hidden.iter().any(|key| self.world.number(card, *key) != 0)
            || self.world.number(card, prop::KIND) == kind::TRICK
        {
            return;
        }
        if let (Some(owner), Some(sphere)) = (self.world.owner(card).checked_sub(1), self.sphere(card)) {
            self.done_once(1 - owner.min(1), sphere.2);
        }
    }

    /// `seat` won a battle by this much.
    pub(super) fn note_battle(&mut self, seat: usize, margin: i32) {
        let best = self.feats[seat % 2].entry("tcg_battle_margin").or_default();
        *best = (*best).max(u32::try_from(margin).unwrap_or(0));
    }

    /// Everything so far; the points between the two count once `winner` has won by them.
    pub(super) fn feats_so_far(&self, winner: Option<usize>) -> [Feats; 2] {
        let mut all = self.feats.clone();
        for feats in &mut all {
            feats.insert("tcg_game_turns", self.world.turn);
        }
        if let Some(seat) = winner {
            let ahead = self.world.points(seat).saturating_sub(self.world.points(1 - seat.min(1)));
            all[seat % 2].insert("tcg_point_margin", u32::try_from(ahead).unwrap_or(0));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        play::Duel,
        script::{Card, Map, Scripts, Value},
    };
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_match_counts_what_each_player_did() {
        let mut scripts = Scripts::default();
        // Chaos creature, hero, order resource, nature trick.
        let sorts = [(kind::CREATURE, 90_006), (kind::CREATURE, 0), (kind::EVENT, 90_008), (kind::TRICK, 90_002)];
        for (id, (sort, sphere)) in (100_000_000..).zip(sorts) {
            let mut props = Map::from([(prop::KIND, Value::Int(sort))]);
            if sphere != 0 {
                props.insert(prop::SPHERE, Value::Int(sphere));
            }
            scripts.cards.insert(id, Card { id, props, ..Card::default() });
        }
        let deck: Vec<i32> = (100_000_000..100_000_004).collect();
        let mut run = Duel::new(Arc::new(scripts), [deck.clone(), deck], 1, [7; 32]).start;
        let cards = |run: &Run, seat: usize| run.world.table.inside(run.world.table.places(seat).deck);
        let (mine, theirs) = (cards(&run, 0), cards(&run, 1));
        for card in &mine {
            run.note_played(*card);
        }
        run.world.set.insert((theirs[0], prop::FACE_DOWN), 1);
        run.note_destroyed(theirs[0]);
        run.world.set.remove(&(theirs[0], prop::FACE_DOWN));
        for card in &theirs {
            run.note_destroyed(*card);
        }
        run.note_battle(0, 3);
        run.note_battle(0, 9);
        run.note_battle(0, 5);
        run.world.turn = 12;
        let [one, two] = run.feats_so_far(None);
        let expected = [
            ("tcg_battle_margin", 9),
            ("tcg_cards_destroyed:chaos", 1),
            ("tcg_cards_destroyed:order", 1),
            ("tcg_cards_played:chaos", 1),
            ("tcg_cards_played:nature", 1),
            ("tcg_cards_played:order", 1),
            ("tcg_cards_played_type:creature", 2),
            ("tcg_cards_played_type:hero", 1),
            ("tcg_cards_played_type:resource", 1),
            ("tcg_cards_played_type:trick", 1),
            ("tcg_game_turns", 12),
        ];
        assert_eq!(one, Feats::from(expected));
        assert_eq!(two, Feats::from([("tcg_game_turns", 12)]));
        assert_eq!(run.feats_so_far(Some(1))[1].get("tcg_point_margin"), Some(&0));
    }
}
