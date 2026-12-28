//! Overworld kills, not instance victories. The route entries here are enemy
//! definitions, in journal order; the combat engine supplies the living sites.
use super::*;
use npc_quest_chain::{kill_field_enemy, pending_turnin};

const KABOOMER: u32 = 3936;
const ROUGHRIDER: u32 = 1_307_640;
const AMBUSHER: u32 = 1_307_643;
const LOYAL: u32 = 1_307_647;
const AMARAN: u32 = 1_307_648;
const SANDSCALE: u32 = 930_067;
const BRAWLER: u32 = 3965;
const SKULLZ_GEAR: u32 = 3_020_035;
const SCRAP: u32 = 3_020_037;
const GRAVE: u32 = 3_020_042;
const DRAKE: u32 = 1_415_905;
pub(crate) const HAMMERING: u32 = 3_020_039;
const GUARD: u32 = 1_415_906;
const RUFFIAN: u32 = 1_415_908;
const THIEF: u32 = 1_415_909;
const DIGGER: u32 = 1_415_910;
/// Tom Hammer's practice partner, in a task that sends the player to two people afterwards.
pub(super) const DUMMY: u32 = 1_415_911;

pub(super) const ROUTES: &[(u32, &[u32])] = &[
    (3957433, &[KABOOMER]),
    (3958640, &[ROUGHRIDER]),
    (3958643, &[AMBUSHER]),
    (3958647, &[LOYAL, AMARAN]),
    (3_958_861, &[RUFFIAN]),
    (3_958_867, &[THIEF]),
    (3_958_877, &[DIGGER]),
];

#[test]
fn sunstone_world_hunts_count_only_ordered_kills_and_pay_once_across_relogin() {
    let fixture = battle_fixture().with_bulk_quests();
    for name in ["opening-abilities.json", "job_abilities.json", "weapon_kits.json",
        "status_effects.json", "combat_wire.json", "field_kill_rewards.json"] {
        fixture.copy_content(name);
    }
    let book = shipped();
    let ids: Vec<_> = ROUTES.iter().map(|&(id, kinds)| {
        assert!(book.engine.is_enabled(id), "missing world hunt {id}");
        let quest = &book.records[&id];
        assert_eq!(quest.objectives.len(), kinds.len() + 1);
        let hand_in = &quest.objectives[kinds.len()];
        assert_eq!(hand_in["kind"], "talk_to_npc");
        assert_eq!(hand_in["npc_id"], quest.giver_npc_id);
        id
    }).collect();
    let nodes = std::cell::OnceCell::new();
    book.visit_layers(&fixture, &ids, true, |base, layer| {
        for &id in layer {
            let quest = &book.records[&id];
            let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
            let mut client = Client::new(base.clone(), at);
            play_route(&mut client, quest, giver, &nodes, 1);
            let wallet = client.game.inventory_state().coins;
            client.game = fixture.reload_serialized(&client.game);
            client.now += 100;
            client.game.initialize_world(&client.at, client.now).unwrap();
            assert_eq!(quest_status(&client.game, id), QuestStatus::Completed);
            assert_eq!(pending_turnin(&client.game), None);
            assert_eq!(client.game.inventory_state().coins, wallet);
            assert_packet_changes_nothing(&mut client.game, &client.at, &quest_end_reply(id),
                client.now + 10, "repeat claim after login");
        }
    });
}

pub(crate) fn drops_samples(id: u32) -> bool {
    matches!(id, SKULLZ_GEAR | SCRAP | GRAVE | HAMMERING)
}

#[test]
fn red_gets_her_ore_and_the_samples_of_the_valley_tribes() {
    let fixture = gathering::fixture();
    for name in ["mining_nodes.json", "opening-abilities.json", "job_abilities.json", "weapon_kits.json",
        "status_effects.json", "combat_wire.json", "field_kill_rewards.json"] {
        fixture.copy_content(name);
    }
    for id in [SKULLZ_GEAR, SCRAP, GRAVE] {
        assert!(shipped().engine.is_enabled(id), "missing sample quest {id}");
    }
    check_records(fixture, "valley samples", |q| drops_samples(q.id) && q.id != HAMMERING);
}

// A camp takes over existing Legacy bodies; the other targets are individual
// quest-gated rows. Wait for the shipped respawn, never manufacture a new pack.
fn sites(kind: u32) -> (Vec<u64>, u64) {
    if matches!(kind, KABOOMER | SANDSCALE | story_lines::HUNTER) {
        let camps = read_json(&content_dir().join("field_camps.json"));
        let name = match kind {
            KABOOMER => "robgoblin_kaboomer",
            SANDSCALE => "sandscale_water_seeker",
            _ => "w58_sandscale_hunter_l3_enemy",
        };
        let camp = camps["camps"].as_array().unwrap().iter().find(|c| c["definition"] == name).unwrap();
        let members = camp["members"].as_array().unwrap().iter().map(|m| m.as_u64().unwrap()).collect();
        return (members, camp["respawn_seconds"].as_u64().unwrap() * 1000);
    }
    static FIELD: LazyLock<serde_json::Value> =
        LazyLock::new(|| read_json(&content_dir().join("field_enemies.json")));
    let mut guids = Vec::new();
    let mut respawn = 0;
    for row in FIELD["enemies"].as_array().unwrap().iter().filter(|row| row["definition_id"] == kind) {
        guids.push(row["guid"].as_u64().unwrap());
        respawn = respawn.max(row["respawn_seconds"].as_u64().unwrap() * 1000);
    }
    assert!(!guids.is_empty(), "no field sites for {kind}");
    (guids, respawn)
}

impl Client {
    /// Kill the tribe that carries the sample until the goal is full. A kill gives one or none.
    pub(crate) fn hunt_samples(&mut self, quest: &RawQuest, i: usize) {
        let id = quest.id;
        let goal = &quest.objectives[i];
        let (kind, certain) = match goal["item_id"].as_u64().unwrap() {
            96_000_010 => (SANDSCALE, false),
            96_000_011 => (BRAWLER, true),
            96_000_012 => (KABOOMER, false),
            96_000_013 => (DRAKE, false),
            96_000_014 => (GUARD, true),
            other => panic!("quest {id}: nobody carries {other}"),
        };
        let needed = goal["quantity"].as_u64().unwrap() as u32;
        // Mining made the player a Miner; the hunt is for a fighter.
        self.send(npc_quest_chain::select_job(43)).unwrap();
        self.at.zone_id = 0;
        let (guids, respawn) = sites(kind);
        let mut have = counts(&self.game, id)[i];
        assert_eq!(have, 0);
        for _ in 0..40 {
            self.now += respawn;
            self.game.tick(&self.at, self.now).unwrap();
            let actors = self.game.known_actors(&self.at);
            for &guid in &guids {
                let target = actors.iter().find(|a| a.guid == guid)
                    .unwrap_or_else(|| panic!("quest {id}: no live {kind} at {guid}"));
                assert!(kill_field_enemy(&mut self.game, target.position, guid, &mut self.now),
                    "quest {id}: {guid} did not fall");
                let now = counts(&self.game, id)[i];
                assert!(now == have + 1 || now == have && !certain, "quest {id}: {have} to {now}");
                have = now;
                if have == needed {
                    assert_eq!(pending_turnin(&self.game), None, "quest {id} still requires the Talk");
                    return;
                }
            }
        }
        panic!("quest {id}: {have} of {needed} samples");
    }

    pub(super) fn hunt_world(&mut self, quest: &RawQuest, i: usize, kind: u32) {
        let id = quest.id;
        let goal = &quest.objectives[i];
        let needed = match kind {
            KABOOMER => 10,
            ROUGHRIDER => 6,
            AMBUSHER => 20,
            LOYAL => 2,
            AMARAN | DUMMY => 1,
            RUFFIAN => 3,
            THIEF | DIGGER => 4,
            story_lines::THUG => 8,
            story_lines::HUNTER => 20,
            _ => unreachable!(),
        };
        assert_eq!(goal["kind"], "defeat");
        assert_eq!(goal["model_id"], kind);
        assert_eq!(goal["count"], needed);
        // The journal uses regional NPC ids; field combat runs on the continent.
        self.at.zone_id = 0;
        let mut expected = counts(&self.game, id);
        assert!(expected[i..].iter().all(|&n| n == 0));
        self.now += 100;
        self.game.tick(&self.at, self.now).unwrap();
        if kind == LOYAL {
            // Amaran is already present. An early defeat cannot bank his later step.
            let (boss, respawn) = sites(AMARAN);
            let actor = self.game.known_actors(&self.at).into_iter().find(|a| a.guid == boss[0]).unwrap();
            assert!(kill_field_enemy(&mut self.game, actor.position, actor.guid, &mut self.now));
            assert_eq!(counts(&self.game, id), [0, 0, 0]);
            self.now += respawn;
            self.game.tick(&self.at, self.now).unwrap();
        }
        let (guids, respawn) = sites(kind);
        while expected[i] < needed {
            let actors = self.game.known_actors(&self.at);
            for &guid in &guids {
                let target = actors.iter().find(|a| a.guid == guid)
                    .unwrap_or_else(|| panic!("quest {id}: no live {kind} at {guid}"));
                assert!(kill_field_enemy(&mut self.game, target.position, guid, &mut self.now),
                    "quest {id}: {guid} did not fall");
                expected[i] += 1;
                assert_eq!(counts(&self.game, id), expected, "quest {id}: defeat of {guid}");
                if expected[i] == needed {
                    break;
                }
            }
            if expected[i] < needed {
                self.now += respawn;
                self.game.tick(&self.at, self.now).unwrap();
                assert_eq!(counts(&self.game, id), expected, "respawning is not a defeat");
            }
        }
        assert_eq!(pending_turnin(&self.game), None, "quest {id} still requires the return Talk");
    }
}
