//! Quest-gated field selectors and the Farnum wolves. Re-enter cleared packs
//! through their world card rather than injecting kills or editing counters.
use super::*;
use npc_quest_chain::{counts, objective_update};
use osfr_tools::{
    encounter::EncounterPhase,
    item_bar::use_wire::{Target, encode_client_request_start_ability},
};
use std::sync::LazyLock;

static FIELD: LazyLock<serde_json::Value> =
    LazyLock::new(|| read_json(&content_dir().join("field_enemies.json")));

#[test]
fn skirmish_quests_reach_their_own_end_screen_and_pay_once() {
    let fixture = Fixture::new();
    fixture.copy_content("quest_nodes.json");
    fixture.copy_content("opening-abilities.json");
    fixture.copy_content("job_abilities.json");
    let routes = [3000009, 3000010, 3000019, 3000029, 3000040, 3010005, 3010008, 3010011, 3150007, 3160006];
    for id in routes {
        assert!(shipped().engine.is_enabled(id), "missing field quest {id}");
    }
    check_records(fixture, "field skirmish", |q| routes.contains(&q.id));
}

impl Client {
    pub(super) fn fight_pack(&mut self, quest: &RawQuest, i: usize) {
        let id = quest.id;
        let goal = &quest.objectives[i];
        let needed = goal["count"].as_u64().unwrap() as u32;
        let kind = if goal["model_id"].is_null() { &goal["kinds"][0] } else { &goal["model_id"] };
        let row = FIELD["enemies"].as_array().unwrap().iter().find(|row| {
            row["definition_id"] == *kind && row["instance"].is_null()
                && row["quest_ids"].as_array().is_none_or(|ids| {
                    ids.is_empty() || ids.iter().any(|q| *q == id)
                })
        });
        let guid = row.map_or_else(
            || story_lines::camp_member(kind.as_u64().unwrap() as u32),
            |row| row["guid"].as_u64().unwrap(),
        );
        self.at.zone_id = 0;
        self.now += 100;
        self.game.tick(&self.at, self.now).unwrap();
        let position = row.map(|row| serde_json::from_value(row["position"].clone()).unwrap())
            .unwrap_or_else(|| {
                self.game.known_actors(&self.at).iter().find(|a| a.guid == guid).unwrap().position
            });
        self.at = character_at_for(CHARACTER, 0, position);
        let mut kills = 0;
        while kills < needed {
            self.now += 100;
            self.game.tick(&self.at, self.now).unwrap();
            let mut arena = quest_battle::enter(&mut self.game, &self.at, guid, id, &mut self.now);
            assert_eq!(npc_quest_chain::active_job(&self.game), quest.job.unwrap_or(43), "quest {id}");
            loop {
                let standing = self.game.state().encounter.unwrap().active.unwrap().enemies;
                let lethal = quest_battle::kill(&mut self.game, &mut arena, &mut self.now);
                // An Archer's volley can fell the whole pack with one shot. Each body counts once.
                let after = self.game.state().encounter.unwrap().active.unwrap().enemies;
                let felled = standing.iter().filter(|a| a.health > 0 && !a.dormant
                    && after.iter().any(|b| b.guid == a.guid && b.health == 0)).count() as u32;
                assert!(felled > 0, "quest {id}: nobody fell");
                kills = needed.min(kills + felled);
                assert!(objective_update(&lethal, id, i as u32 + 1, kills), "quest {id} kill {kills}");
                assert_eq!(counts(&self.game, id)[i], kills, "quest {id}");
                if kills == needed {
                    break;
                }
                if self.game.state().encounter.unwrap().active.unwrap().phase == EncounterPhase::Won {
                    break;
                }
            }
            if kills == needed && let Some(cast) = quest.objectives.get(i + 1)
                && cast["kind"] == "use_ability"
            {
                assert_eq!(cast["ability_id"], 62019);
                assert_eq!(cast["target_actor_kind_id"], goal["model_id"]);
                assert_eq!(counts(&self.game, id)[i + 1], 0);
                let target = quest_battle::target(&self.game);
                arena.position = target.position;
                arena.position[2] += 5.0;
                self.now += 1_000;
                let packet = encode_client_request_start_ability(1, 2, Target::Guid(target.guid));
                let hit = npc_quest_chain::send(&mut self.game, &arena, &packet, self.now);
                assert!(objective_update(&hit, id, i as u32 + 2, 1), "quest {id}: Explosive Arrow");
            }
            quest_battle::leave(&mut self.game, &arena, &mut self.now);
            assert_eq!(counts(&self.game, id)[i], kills, "quest {id} after world return");
        }
        println!("quest {id}: {kills} defeats from selector {guid}");
    }
}
