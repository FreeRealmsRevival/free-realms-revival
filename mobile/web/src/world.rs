//! The world of the demo, in the page itself: the server's own quest engine, enemies, abilities and
//! rewards (`osfr_tools`), over small tables that are all written here. It takes requests and gives the
//! server's packets, which `game.rs` reads with the phone client's own readers.
//!
//! Not in here: the gateway with its start messages and the encounter engine, which need tables with the
//! original game's data. README.md says more.
use crate::island;
use freerealms_net::wire::{Reader, Writer};
use osfr_tools::{
    abilities::{AbilityCatalog, ActorKind, CombatState},
    enemies::{EnemyEngine, EnemyMode, ZoneInstanceKey},
    inventory::Inventory,
    profiles::ProfileState,
    quest_engine::{
        CharacterEligibility, ObjectiveKind, OutboundMessage, QuestDefinition, QuestEngine, QuestEvent, QuestObjective,
        QuestOutcome, QuestRequirements, QuestStatus,
    },
    rewards::{RewardDisplay, RewardGrant, RewardState},
};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;

pub const ME: u64 = 1;
pub const HUSH: u64 = 100;
/// The rows of the fight's table (`tables`), by the number of their model.
pub const BUNNY: i32 = 1;
pub const GRANDMOTHER: i32 = 2;

const QUEST: u32 = 1;
const JOB: i32 = 1;
const HEALTH: i32 = 100;
const ENERGY: i32 = 100;
const ZONE: u32 = 1;
/// The bunnies in the meadow; the grandmother comes when they are gone.
const MEADOW: ZoneInstanceKey = ZoneInstanceKey { zone_id: ZONE, instance_id: 0 };
const HOLLOW: ZoneInstanceKey = ZoneInstanceKey { zone_id: ZONE + 1, instance_id: 0 };
const BUNNIES: u32 = 4;
/// How near one must be to talk.
const TALK_M: f32 = 4.5;
/// Quiet for so long, health comes back.
const CALM_MS: u64 = 4000;
const DOWN_MS: u64 = 3500;

/// What the page shows beside the packets.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Told {
    /// Somebody speaks; `then` is what the button of the last page asks for.
    Talk { name: &'static str, pages: Vec<&'static str>, button: &'static str, then: &'static str },
    Tracker { title: String, lines: Vec<(String, u32, u32)> },
    /// The quest is done and paid.
    Reward { coins: u32, stars: u32, total_coins: u32 },
    Notice { text: String },
    Down,
    Up,
}

#[derive(Default)]
pub struct Out {
    pub packets: Vec<Vec<u8>>,
    pub told: Vec<Told>,
}

pub struct World {
    quests: QuestEngine,
    enemies: EnemyEngine,
    abilities: AbilityCatalog,
    me: CombatState,
    purse: RewardState,
    now: u64,
    hurt_at: u64,
    down_at: Option<u64>,
    /// What is left over of the next point of energy and health.
    rest: (f32, f32),
    grandmother: bool,
    out: Out,
}

fn enemy(id: &str, name: &str, model: i32, health: i32, damage: i32, speed: f32, sees: f32, reach: f32, rest_ms: u64) -> serde_json::Value {
    json!({
        "id": id, "kind": name, "actor_kind_id": model, "definition_id": model, "model_id": model, "name_string_id": 1,
        "texture_alias": "", "level": 1, "max_health": health, "damage": damage, "move_speed": speed, "aggro_radius": sees,
        "leash_radius": 26.0, "attack_range": reach, "attack_cooldown_ms": rest_ms, "respawn_ms": 45_000,
        "boss": model == GRANDMOTHER, "reward": { "coins": 2, "xp": 5, "items": [], "source": "demo" }, "source": "demo",
    })
}

/// Every number here is a guess for the demo (R): a fight that nobody loses who strikes back.
fn enemies() -> serde_json::Value {
    let spawn = |definition: &str, guid: u64, x: f32, z: f32, way: &[[f32; 2]]| {
        let at = |[x, z]: [f32; 2]| [x, island::height(x, z), z];
        let way: Vec<_> = way.iter().copied().map(at).collect();
        json!({ "definition": definition, "guid": guid, "position": at([x, z]), "waypoints": way, "source": "demo" })
    };
    let ([mx, mz], [hx, hz]) = (island::MEADOW, island::HOLLOW);
    json!({
        "schema_version": 1, "sources": ["demo"],
        "definitions": [
            enemy("bunny", "Dust Bunny", BUNNY, 36, 4, 3.4, 7.5, 2.2, 1900),
            enemy("grandmother", "Grandmother Fluff", GRANDMOTHER, 210, 9, 3.0, 13.0, 3.4, 2500),
        ],
        "spawn_groups": [
            { "zone_id": MEADOW.zone_id, "stage_id": null, "source": "demo", "spawns": [
                spawn("bunny", 201, mx - 3.0, mz + 3.0, &[[mx - 3.0, mz + 3.0], [mx + 1.0, mz + 5.0]]),
                spawn("bunny", 202, mx + 5.0, mz + 1.0, &[]),
                spawn("bunny", 203, mx + 2.0, mz - 5.0, &[[mx + 2.0, mz - 5.0], [mx + 6.0, mz - 5.5]]),
                spawn("bunny", 204, mx + 8.0, mz - 3.0, &[]),
                spawn("bunny", 205, mx - 2.0, mz - 3.0, &[]),
            ]},
            { "zone_id": HOLLOW.zone_id, "stage_id": null, "source": "demo", "spawns": [
                spawn("grandmother", 301, hx, hz, &[]),
                spawn("bunny", 302, hx - 4.0, hz + 1.5, &[]),
                spawn("bunny", 303, hx + 3.5, hz + 3.0, &[]),
            ]},
        ],
    })
}

fn abilities() -> serde_json::Value {
    let of = |value: serde_json::Value| json!({ "value": value, "source": "demo" });
    let ability = |id: i32, name: &str, slot: i32, range: f32, cost: i32, rest_ms: u64, on: &str, kind: &str, amount: i32| {
        let whom = if on == "self_only" { "caster" } else { "target" };
        json!({
            "id": of(json!(id)), "name": of(json!(name)), "job_profile": of(json!(JOB)), "slot": of(json!(slot)),
            "target_kind": of(json!(on)), "range": of(json!(range)), "cost": of(json!(cost)), "cooldown_ms": of(json!(rest_ms)),
            "cast_time_ms": of(json!(0)),
            "effects": [{ "kind": of(json!(kind)), "recipient": of(json!(whom)), "amount": of(json!(amount)) }],
        })
    };
    json!({ "schema_version": of(json!(1)), "abilities": [
        ability(1, "Sweep", 0, 4.2, 0, 650, "hostile", "damage", 12),
        ability(2, "Spring Clean", 1, 5.5, 35, 4000, "hostile", "damage", 42),
        ability(3, "Deep Breath", 2, 0.0, 40, 9000, "self_only", "heal", 45),
    ]})
}

fn quest() -> QuestDefinition {
    let goal = |id, required, description: &str, kind| QuestObjective { id, required, description: description.into(), kind };
    QuestDefinition {
        id: QUEST,
        title: "Lights Out".into(),
        description: "Dust has put out the lighthouse.".into(),
        giver_npc_id: HUSH,
        turnin_npc_id: HUSH,
        prerequisite_quest_ids: Vec::new(),
        requirements: QuestRequirements::default(),
        ordered: true,
        objectives: vec![
            goal(1, BUNNIES, "Sweep up dust bunnies in the meadow", ObjectiveKind::KillActorKind { actor_kind_id: BUNNY as u32 }),
            goal(2, 1, "Wake Grandmother Fluff in the hollow", ObjectiveKind::KillActorKind { actor_kind_id: GRANDMOTHER as u32 }),
            goal(3, 1, "Tell Mister Hush", ObjectiveKind::TalkToNpc { npc_id: HUSH }),
        ],
        reward: RewardGrant {
            coins: 50,
            items: Vec::new(),
            job_xp: BTreeMap::from([(JOB, 100)]),
            sc: 0,
            display: RewardDisplay { source_guid: HUSH, player_guid: ME, reward_kind: 0, icon_id: 0, name_id: 0, rows: Vec::new() },
        },
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
}

impl World {
    pub fn new() -> std::io::Result<Self> {
        let eligibility = CharacterEligibility {
            player_level: 1,
            job_levels: BTreeMap::new(),
            member: false,
            nonmember_quest_limit: 5,
            member_quest_limit: 5,
        };
        let mut me = CombatState::new(ME, ActorKind::Player, JOB, island::START, HEALTH, HEALTH, ENERGY, ENERGY);
        let abilities = AbilityCatalog::from_json(&serde_json::to_vec(&abilities())?)?;
        for ability in abilities.iter() {
            me.owned_abilities.insert(ability.id.value);
            me.slots.insert(ability.slot.value, ability.id.value);
        }
        let profiles = ProfileState { version: 1, active: JOB, unlocked: [JOB].into(), experience: BTreeMap::new() };
        let mut world = Self {
            quests: QuestEngine::new(ME, vec![quest()], eligibility, None)?,
            enemies: EnemyEngine::from_json(&serde_json::to_vec(&enemies())?)?,
            abilities,
            me,
            purse: RewardState::new(Inventory::without_content(None), profiles, 100),
            now: 0,
            hurt_at: 0,
            down_at: None,
            rest: (0.0, 0.0),
            grandmother: false,
            out: Out::default(),
        };
        let come = world.enemies.enter_instance(MEADOW, None)?;
        world.out.packets.extend(come.messages);
        world.vitals();
        world.track();
        Ok(world)
    }

    /// What has happened since the last call.
    pub fn take(&mut self) -> Out {
        std::mem::take(&mut self.out)
    }

    pub fn walk(&mut self, feet: [f32; 3]) {
        if feet.iter().all(|v| v.is_finite()) {
            self.me.position = feet;
        }
    }

    pub fn status(&self) -> Option<&QuestStatus> {
        self.quests.progress(QUEST).map(|progress| &progress.status)
    }

    /// Whether the porter has something new to say.
    pub fn wanted(&self) -> bool {
        match self.status() {
            None | Some(QuestStatus::Offered | QuestStatus::Abandoned) => true,
            Some(QuestStatus::Active) => self.quests.current_objectives(QUEST).iter().any(|goal| goal.id == 3),
            Some(QuestStatus::Completed) => false,
        }
    }

    pub fn near_hush(&self) -> bool {
        let [x, z] = island::HUSH;
        distance(self.me.position, [x, island::height(x, z), z]) < TALK_M
    }

    /// The seconds until each ability can be used again.
    pub fn resting(&self) -> [f32; 3] {
        [0, 1, 2].map(|slot| {
            let until = self.me.cooldown_until_ms.get(&slot).copied().unwrap_or(0);
            until.saturating_sub(self.now) as f32 / 1000.0
        })
    }

    fn vitals(&mut self) {
        self.out.packets.push(Writer::new(38, 1).i32(self.me.health).i32(self.me.max_health).done());
        self.out.packets.push(Writer::new(38, 13).i32(self.me.energy).i32(self.me.max_energy).u8(0).done());
    }

    fn track(&mut self) {
        let mut lines = Vec::new();
        if self.status() == Some(&QuestStatus::Active)
            && let Some(progress) = self.quests.progress(QUEST)
        {
            for goal in self.quests.current_objectives(QUEST) {
                let count = progress.counts.get(goal.id as usize - 1).copied().unwrap_or(0);
                lines.push((goal.description.clone(), count, goal.required));
            }
        }
        self.out.told.push(Told::Tracker { title: quest().title, lines });
    }

    /// Pass on what the quest engine says, and what follows from it here.
    fn quest_news(&mut self, outcome: QuestOutcome) -> std::io::Result<()> {
        for message in outcome.outbound {
            match message {
                OutboundMessage::Quest(message) => self.out.packets.extend(message.encode_exact()),
                OutboundMessage::Reward(packet) => self.out.packets.push(packet),
            }
        }
        if outcome.changed {
            self.track();
        }
        let hollow = self.status() == Some(&QuestStatus::Active) && self.quests.current_objectives(QUEST).iter().any(|goal| goal.id == 2);
        if hollow && !self.grandmother {
            self.grandmother = true;
            let come = self.enemies.enter_instance(HOLLOW, None)?;
            self.out.packets.extend(come.messages);
            self.out.told.push(Told::Notice { text: "Something large turns over in its sleep, in the hollow beyond the meadow.".into() });
        }
        Ok(())
    }

    pub fn talk(&mut self) -> std::io::Result<()> {
        if !self.near_hush() || self.down_at.is_some() {
            return Ok(());
        }
        let name = "Mister Hush";
        let say = |pages: &[&'static str], button, then| Told::Talk { name, pages: pages.to_vec(), button, then };
        let told = match self.status() {
            Some(QuestStatus::Completed) => say(
                &["Listen. The whole island is asleep, and nobody has bumped into anything. That is your doing.", "There is a much larger world past the water, you know. I hear it is loud. You would like it."],
                "Good night",
                "end",
            ),
            Some(QuestStatus::Active) => {
                let ready = self.wanted();
                if ready {
                    let outcome = self.quests.on_event(QuestEvent::TalkToNpc { npc_id: HUSH })?;
                    self.quest_news(outcome)?;
                    let outcome = self.quests.begin_turnin(QUEST, HUSH);
                    self.quest_news(outcome)?;
                    say(
                        &["She was in the lamp room the whole time? Dear me. I have been wishing that lump of dust a good night for eleven years.", "Watch the hill now. There. There it is.", "Take this for your trouble. And keep the little light, it seems to like you."],
                        "Thank you",
                        "finish",
                    )
                } else {
                    say(&["The meadow is up the path and to the right. Sweep gently. No, on second thought, sweep hard."], "On my way", "close")
                }
            }
            _ => {
                self.quests.offer(QUEST, HUSH);
                say(
                    &["Shh. Ah, a visitor. Good. I am Hush, the night porter. I look after the light on the hill.", "It has gone out. Dust bunnies got into the lamp and carried off every bit of the shine. Now nobody can find their slippers.", "You will find a broom in your hands. I took the liberty. Would you sweep the meadow for me?"],
                    "I will do it",
                    "accept",
                )
            }
        };
        self.out.told.push(told);
        Ok(())
    }

    pub fn accept(&mut self) -> std::io::Result<()> {
        // Nothing is handed over with it, so there is nothing to pay.
        let outcome = self.quests.accept_with(QUEST, |_| Ok(()));
        self.quest_news(outcome)
    }

    pub fn finish(&mut self) -> std::io::Result<()> {
        let (outcome, purse) = self.quests.finish_turnin(QUEST, &self.purse)?;
        let paid = outcome.rewards.first().map(|reward| reward.coins);
        self.purse = purse;
        self.quest_news(outcome)?;
        if let Some(coins) = paid {
            let stars = quest().reward.job_xp.values().sum();
            self.out.told.push(Told::Reward { coins, stars, total_coins: self.purse.inventory.state().coins });
        }
        Ok(())
    }

    /// The client's own request for an ability (36/10): the slot and whom it is for. With 0 the server
    /// chooses, as the real one does.
    pub fn attack(&mut self, request: &[u8]) -> std::io::Result<()> {
        let mut r = Reader(request);
        let Some((36, 10, _, slot, _, target)) =
            (|| Some((r.u16()?, r.u16()?, r.i32()?, r.i32()?, r.i32()?, r.u64()?)))()
        else {
            return Ok(());
        };
        let Some(ability) = self.me.slots.get(&slot).and_then(|id| self.abilities.get(*id)).cloned() else { return Ok(()) };
        if self.down_at.is_some() {
            return Ok(());
        }
        if ability.range.value == 0.0 {
            let used = osfr_tools::abilities::use_ability(&mut self.me, osfr_tools::abilities::AbilityTarget::SelfTarget, &ability, self.now);
            self.out.packets.extend(used.packets);
            return Ok(());
        }
        let Some((key, guid)) = self.target(target, ability.range.value) else { return Ok(()) };
        let used = self.enemies.use_ability_on_enemy(key, &mut self.me, guid, &ability, self.now, &self.purse)?;
        self.out.packets.extend(used.ability.packets);
        if let Some(kill) = used.kill {
            self.purse = kill.reward_state;
            self.out.packets.extend(kill.reward_packets.into_iter().chain(kill.messages));
            let outcome = self.quests.on_event(kill.quest_event)?;
            self.quest_news(outcome)?;
        }
        Ok(())
    }

    fn awake(&self) -> impl Iterator<Item = (ZoneInstanceKey, u64, [f32; 3])> + '_ {
        [MEADOW, HOLLOW].into_iter().flat_map(move |key| {
            let standing = move |guid| self.enemies.enemy(key, guid).filter(|enemy| enemy.mode != EnemyMode::Dead);
            self.enemies.enemy_guids(key).into_iter().filter_map(standing).map(move |enemy| (key, enemy.guid, enemy.position))
        })
    }

    /// The one that was asked for if it is in reach, else the nearest that is.
    fn target(&self, wanted: u64, range: f32) -> Option<(ZoneInstanceKey, u64)> {
        let far = |at: [f32; 3]| distance(at, self.me.position);
        let mut near: Vec<_> = self.awake().filter(|(_, _, at)| far(*at) <= range).collect();
        near.sort_by(|a, b| (a.1 != wanted, far(a.2)).partial_cmp(&(b.1 != wanted, far(b.2))).unwrap_or(std::cmp::Ordering::Equal));
        near.first().map(|(key, guid, _)| (*key, *guid))
    }

    /// The world goes on by so many milliseconds.
    pub fn tick(&mut self, ms: u64) -> std::io::Result<()> {
        self.now += ms;
        if let Some(at) = self.down_at {
            if self.now - at >= DOWN_MS {
                self.down_at = None;
                let [x, z] = island::HUSH;
                let (x, z) = (x - 2.0, z + 3.0);
                self.me.position = [x, island::height(x, z), z];
                (self.me.health, self.me.energy) = (HEALTH, ENERGY);
                self.vitals();
                self.out.told.push(Told::Up);
            }
        }
        let before = self.me.health;
        // Who is down is not there for the enemies: they go home.
        let mut players = if self.down_at.is_none() { vec![self.me.clone()] } else { Vec::new() };
        for key in [Some(MEADOW), self.grandmother.then_some(HOLLOW)].into_iter().flatten() {
            let news = self.enemies.tick(key, &mut players, self.now)?;
            self.out.packets.extend(news.messages);
        }
        if let Some(me) = players.pop() {
            self.me = me;
        }
        if self.me.health < before {
            self.hurt_at = self.now;
            if self.me.health == 0 {
                self.down_at = Some(self.now);
                self.out.told.push(Told::Down);
            }
        }
        if self.down_at.is_none() {
            self.recover(ms as f32 / 1000.0);
        }
        Ok(())
    }

    /// (R) Energy always comes back, health only after some quiet.
    fn recover(&mut self, seconds: f32) {
        let gain = |rest: &mut f32, per_second: f32, now: &mut i32, most: i32| {
            if *now >= most {
                *rest = 0.0;
                return false;
            }
            *rest += per_second * seconds;
            let whole = rest.floor();
            *rest -= whole;
            *now = (*now + whole as i32).min(most);
            whole > 0.0
        };
        let calm = self.now - self.hurt_at > CALM_MS;
        let energy = gain(&mut self.rest.0, 9.0, &mut self.me.energy, ENERGY);
        let health = calm && gain(&mut self.rest.1, 8.0, &mut self.me.health, HEALTH);
        if energy || health {
            self.vitals();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freerealms_net::wire::combat;

    /// The whole demo, by a player who walks to whoever is nearest and strikes, and takes a breath when it is time.
    #[test]
    fn the_quest_can_be_played_to_its_reward() {
        let mut world = World::new().unwrap();
        let place = |[x, z]: [f32; 2]| [x, island::height(x, z), z];
        world.attack(&combat::attack(0, 0)).unwrap();
        world.walk(place(island::HUSH));
        world.talk().unwrap();
        world.accept().unwrap();
        assert_eq!(world.status(), Some(&QuestStatus::Active));

        let (mut lowest, mut downs) = (HEALTH, 0);
        for step in 0..6000 {
            if world.wanted() {
                break;
            }
            world.tick(50).unwrap();
            let me = world.me.position;
            let next = world.awake().min_by(|a, b| distance(a.2, me).total_cmp(&distance(b.2, me)));
            if let Some((_, guid, at)) = next {
                let far = distance(at, me);
                if world.me.health < 45 {
                    world.attack(&combat::attack(2, 0)).unwrap();
                }
                if far > 3.0 {
                    let share = (8.0 * 0.05 / far).min(1.0);
                    world.walk([0, 1, 2].map(|i| me[i] + (at[i] - me[i]) * share));
                } else if step % 4 == 0 {
                    world.attack(&combat::attack(i32::from(world.me.energy > 80), guid)).unwrap();
                }
            }
            lowest = lowest.min(world.me.health);
            downs += world.take().told.iter().filter(|told| **told == Told::Down).count();
        }
        assert!(world.wanted(), "the fights did not end");
        assert!(lowest < HEALTH && downs == 0, "lowest health {lowest}, {downs} knockouts");
        world.walk(place(island::HUSH));
        world.talk().unwrap();
        world.take();
        world.finish().unwrap();
        let out = world.take();
        assert_eq!(world.status(), Some(&QuestStatus::Completed));
        let paid = out.told.iter().find_map(|told| if let Told::Reward { coins, total_coins, .. } = told { Some((*coins, *total_coins)) } else { None });
        let (coins, total) = paid.unwrap();
        assert!(coins == 50 && total > coins, "{total}");
        // It pays once.
        world.finish().unwrap();
        assert!(!world.take().told.iter().any(|told| matches!(told, Told::Reward { .. })));
    }

    #[test]
    fn who_does_not_strike_back_is_knocked_out_and_stands_up_again() {
        let mut world = World::new().unwrap();
        let [x, z] = island::MEADOW;
        world.walk([x, island::height(x, z), z]);
        let mut told = Vec::new();
        for _ in 0..1200 {
            world.tick(50).unwrap();
            told.extend(world.take().told);
        }
        assert!(told.contains(&Told::Down) && told.contains(&Told::Up));
        assert_eq!(world.me.health, HEALTH);
    }
}
