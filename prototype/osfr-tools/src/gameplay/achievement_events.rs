//! Achievement events that no quest event carries: coins earned, the store screen, Dress Up!,
//! a tipped cow and a launched Rocket Ship. Each one counts from the moment it is played; an
//! old save starts at zero, because nothing in it says how often these happened before.
use super::*;
use crate::npc_interaction::{self, INTERACTION_RADIUS};

/// Models.txt 145 `cow.adr`: `amb_oneshot_01` plays `cow_amb_tip_oneshot`.
const COW_MODEL: u32 = 145;
/// The Rocket Ship housing item, `hsg_rocket_01.adr`: `amb_oneshot_01` is `rocket_amb_01_blastoff`.
const ROCKET_SHIP: i32 = 2710;
/// AnimationGroups.xml `amb_oneshot_01`; the next ones follow it.
const ONE_SHOT: i32 = 2001;
/// (R) One rest for the player, whatever is clicked: everyone near sees each cow and rocket.
const ONE_SHOT_REST_MS: u64 = 8_000;
/// The `Dress Up!` sign in Sanctuary (`npc_spawns_extra.json`).
const DRESS_UP: u64 = 100_000_033_397;
/// (R) Standing this close to the sign is a visit: it covers the shop's open front.
const DRESS_UP_RADIUS: f32 = 25.0;

impl Gameplay {
    /// Raise everything this request or tick made true. Runs before the counters settle.
    pub(super) fn raise_achievement_events(&mut self, character: &CharacterState, out: &mut Outcome) {
        self.count_earned_coins(out);
        if !self.achievement_session.dressed_up && self.at_dress_up(character) {
            self.achievement_session.dressed_up = true;
            self.achievement_event("costume_shop_visited", 1, out);
        }
    }

    /// Also called with a battle's or field kill's pay: the host commits that outside a request,
    /// and coins left for the next one would make it save although it changed nothing.
    pub(super) fn count_earned_coins(&mut self, out: &mut Outcome) {
        let earned = self.inventory.take_earned_coins();
        if earned > 0 {
            self.achievement_event("coins_rewarded", earned.min(5_000_000), out);
        }
    }

    pub(super) fn achievement_event(&mut self, key: &str, amount: u32, out: &mut Outcome) {
        let open = self.achievement_bindings.rules().iter().any(|rule| {
            rule.counter_key == key
                && !self.progression_extras.achievement_state_ref().completed.contains(&rule.key)
        });
        if open {
            self.apply_achievement_events(vec![(key.to_owned(), amount)], out);
        }
    }

    /// A card match against another player is over. A win by the other one's giving up or running
    /// out of time is none here: two friends could trade those.
    pub fn card_match_over(&mut self, feats: &crate::card_match::Feats, won: bool) -> Outcome {
        let mut out = Outcome::default();
        let mut events: Vec<_> = feats.iter().map(|(key, value)| ((*key).to_owned(), *value)).collect();
        if won {
            events.push(("tcg_win".to_owned(), 1));
        }
        self.apply_achievement_events(events, &mut out);
        out
    }

    fn at_dress_up(&self, character: &CharacterState) -> bool {
        character.zone_id == 0
            && (self.npc_visibility.as_ref())
                .and_then(|view| view.model_location(DRESS_UP))
                .is_some_and(|(_, zone, at)| zone == 0 && within(at, character, DRESS_UP_RADIUS))
            && self.event_running("halloween")
    }

    /// 66/38 is the store screen's own `Opening` request (`00c047a0`).
    pub(super) fn note_marketplace(&mut self, inner: &[u8], out: &mut Outcome) {
        if inner.starts_with(&[66, 0, 38, 0]) && !out.replies.is_empty() {
            self.achievement_event("marketplace_visited", 1, out);
        }
    }

    /// A click on a cow tips it; a click on a placed piece that can do something (a Rocket Ship
    /// launches, a Pirate Ship fires, a Stone Head makes one of its five noises) plays the model's
    /// own one-shot, shown to everyone near.
    pub(super) fn one_shot_click(
        &mut self,
        inner: &[u8],
        character: &CharacterState,
        now_ms: u64,
    ) -> io::Result<Option<Outcome>> {
        let Ok(click) = npc_interaction::decode_npc_interact_26_8(inner) else {
            return Ok(None);
        };
        let resting =
            self.busy_outside_housing() || now_ms < self.achievement_session.one_shot_after;
        if let Some(out) = self.checkpoint_click(click.target, character, now_ms) {
            return Ok(Some(out));
        }
        if let Some(out) = self.door_click(click.target, character.position, resting, now_ms)? {
            return Ok(Some(out));
        }
        if let Some(out) = self.domino_click(click.target, resting, now_ms) {
            return Ok(Some(out));
        }
        if let Some(out) = self.song_click(click.target, resting, now_ms) {
            return Ok(Some(out));
        }
        let (event, shot) = if let Some((item, count @ 1..)) = self.click_fixture(click.target) {
            // (R) Which of several is played: the client's tables don't say, so it varies.
            let shot = ONE_SHOT + (now_ms % u64::from(count)) as i32;
            ((item == ROCKET_SHIP).then_some("rocket_launched"), shot)
        } else if self.content_npc_key(click.target).is_none()
            && (self.npc_visibility.as_ref())
                .and_then(|view| view.model_location(click.target))
                .is_some_and(|(model, zone, at)| {
                    model == COW_MODEL
                        && zone == character.zone_id
                        && within(at, character, INTERACTION_RADIUS as f32)
                })
        {
            (Some("cow_tipped"), ONE_SHOT)
        } else {
            return Ok(None);
        };
        let mut out = Outcome::default();
        if resting {
            return Ok(Some(out));
        }
        self.achievement_session.one_shot_after = now_ms.saturating_add(ONE_SHOT_REST_MS);
        let play = crate::encounter::animation(click.target, shot, false);
        out.nearby.push(play.clone());
        out.replies.push(play);
        if let Some(event) = event {
            self.achievement_event(event, 1, &mut out);
        }
        Ok(Some(out))
    }
}

fn within(at: [f32; 3], character: &CharacterState, radius: f32) -> bool {
    let squared: f32 = at.iter().zip(character.position).map(|(a, b)| (a - b).powi(2)).sum();
    squared <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::super::t013_objective_events::game;
    use super::*;
    use crate::encounter::FightFact;

    fn counted(game: &Gameplay, number: &str) -> u32 {
        let state = game.progression_extras.achievement_state_ref();
        let rule = (game.achievement_bindings.rules().iter())
            .find(|rule| rule.key.split(':').nth(2) == Some(number))
            .unwrap();
        state.counters.get(&rule.key).copied().unwrap_or(0)
    }

    #[test]
    fn the_player_rests_between_two_cows_not_each_cow() {
        let mut game = game();
        let mut view = crate::world::NpcVisibility::default();
        for cow in [5, 6] {
            view.add_static_actor(cow, "Cow", 0, COW_MODEL as i32, [1., 0., 0.], 0);
        }
        game.npc_visibility = Some(view);
        let at =
            CharacterState { guid: 77, zone_id: 0, position: [0.; 3], rotation: [0., 0., 1.] };
        let mut tip = |target, now_ms| {
            let click = npc_interaction::NpcInteractRequest { target, trailing_flag: false };
            let out = game.one_shot_click(&click.encode(), &at, now_ms).unwrap().unwrap();
            !out.nearby.is_empty()
        };
        assert!(tip(5, 1_000));
        assert!(!tip(6, 1_100) && !tip(5, 1_200) && !tip(6, 999 + ONE_SHOT_REST_MS));
        assert!(tip(6, 1_000 + ONE_SHOT_REST_MS));
    }

    /// "10 Chaos cards in a single game" is not five in each of two games.
    #[test]
    fn a_card_match_counts_by_the_best_single_game() {
        let mut game = game();
        let mut play = |chaos, margin, won| {
            let feats = [("tcg_cards_played:chaos", chaos), ("tcg_battle_margin", margin)].into();
            let out = game.card_match_over(&feats, won);
            (out.changed, ["260", "270", "271", "275"].map(|number| counted(&game, number)))
        };
        assert_eq!(play(6, 2, false), (true, [6, 2, 2, 0]));
        assert_eq!(play(5, 2, false), (false, [6, 2, 2, 0]));
        assert_eq!(play(10, 5, true), (true, [10, 5, 5, 1]));
    }

    #[test]
    fn each_new_event_moves_its_own_achievements_once() {
        let mut game = game();
        let mut out = Outcome::default();
        type Raise = fn(&mut Gameplay, &mut Outcome);
        let clear = |fight| vec![FightFact::Cleared { fight }];
        // (what happens, achievement, its counter afterwards)
        let table: [(Raise, &str, u32); 6] = [
            (|g, out| g.achievement_event("cow_tipped", 1, out), "103", 1),
            (|g, out| g.achievement_event("rocket_launched", 1, out), "090", 1),
            (|g, out| g.note_marketplace(&[66, 0, 38, 0], out), "258", 0),
            (
                |g, out| {
                    out.replies.push(vec![66, 0, 39, 0]);
                    g.note_marketplace(&[66, 0, 38, 0], out);
                },
                "258",
                1,
            ),
            // A reward counts, a sale does not.
            (
                |g, out| {
                    let at = CharacterState { guid: 77, zone_id: 0, position: [0.; 3], rotation: [0., 0., 1.] };
                    let _ = g.inventory.grant_coins(900);
                    g.raise_achievement_events(&at, out);
                    let reward = crate::encounter::EncounterReward { coins: 70, ..Default::default() };
                    g.apply_encounter_reward(reward, out).unwrap();
                    g.raise_achievement_events(&at, out);
                    g.raise_achievement_events(&at, out);
                },
                "248",
                70,
            ),
            (
                |g, out| {
                    let facts = vec![FightFact::GroupCleared { fight: 13041 }];
                    g.credit_combat(vec![], vec![], None, vec![], facts, out).unwrap();
                },
                "145",
                1,
            ),
        ];
        game.credit_combat(vec![], vec![], None, vec![], clear(13041), &mut out).unwrap();
        assert_eq!(counted(&game, "145"), 0, "a plain clear is no group clear");
        let mut solo = game.clone();
        solo.game_rules.policy.solo_achievements = true;
        solo.credit_combat(vec![], vec![], None, vec![], clear(13041), &mut Outcome::default()).unwrap();
        assert_eq!(counted(&solo, "145"), 1, "but it is where the host's rules say so");
        // What the clear itself paid is not part of the table.
        game.inventory.take_earned_coins();
        for (raise, number, value) in table {
            raise(&mut game, &mut Outcome::default());
            assert_eq!(counted(&game, number), value, "achievement {number}");
        }
        // Done ones stay done: nothing is paid or announced a second time.
        let state = game.progression_extras.state();
        let mut again = Outcome::default();
        game.achievement_event("rocket_launched", 1, &mut again);
        assert!(again.replies.is_empty() && !again.changed);
        assert_eq!(game.progression_extras.state(), state);
    }
}
