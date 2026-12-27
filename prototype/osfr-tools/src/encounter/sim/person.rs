//! A more careful player than `simulate_clear`: it wears its job's weapon and stones, rests between
//! packs, picks up hearts, drinks potions and walks with an escort. It still never dodges. The
//! battle count (`tests/battle_count.rs`) asks it about the battles the plain player loses.
use super::*;
use crate::encounter::{
    director::{Life, compile, fight::{GoalKind, GoalState, Side, Trigger}},
    facts::Rank,
    kits::WeaponFacts,
};

#[derive(Clone, Debug)]
pub struct Person {
    pub job: i32,
    pub level: u32,
    pub weapon: WeaponFacts,
    /// Worn items as (slot, PassiveAbilityId).
    pub worn: Vec<(i32, i32)>,
    /// Small Health Potions carried: 2 % at once and 33 % over 5 s, one per 10 s.
    pub potions: u32,
    /// Metres the job's basic attack reaches.
    pub reach: f32,
    /// Leaves things that do nothing standing while something near them fights.
    pub foes_first: bool,
    pub seed: u64,
}

#[derive(Clone, Debug)]
pub struct Played {
    pub end: SimEnd,
    pub seconds: f32,
    pub knockouts: u32,
    pub potions: u32,
    pub health: u32,
    pub max_health: u32,
    /// The kinds still standing at the end.
    pub left: Vec<String>,
    /// Health and damage of each kind it met, as they were when the battle began.
    pub foes: BTreeMap<String, (u32, u32)>,
}

impl EncounterEngine {
    /// A copy whose fight file `id` lets a lone player take `alone` percent of the damage. Its
    /// stated health or damage gives way to the rank's own where `ranked` says so.
    pub fn eased(&self, id: u32, alone: u32, ranked: (bool, bool)) -> Self {
        let mut e = self.clone();
        if let Some(fight) = Arc::make_mut(&mut e.fight_state.fights).get_mut(&id) {
            let fight = Arc::make_mut(fight);
            fight.rules.alone_damage_percent = alone;
            for kind in fight.resolved.values_mut() {
                kind.max_health = kind.max_health.filter(|_| !ranked.0);
                kind.damage = kind.damage.filter(|_| !ranked.1);
            }
            // The arena's own enemies were made when the content loaded.
            let fresh: BTreeMap<_, _> = (compile(fight).into_iter())
                .map(|foe| (foe.guid, (foe.max_health, foe.damage)))
                .collect();
            for arena in (Arc::make_mut(&mut e.content).dungeons.iter_mut()).filter(|arena| arena.id == id) {
                for foe in &mut arena.enemies {
                    if let Some(&(health, damage)) = fresh.get(&foe.guid) {
                        (foe.max_health, foe.damage) = (health, damage);
                    }
                }
            }
        }
        e
    }

    /// `person` plays fight file `id` alone on a copy of this engine.
    pub fn simulate_person(&self, id: u32, person: &Person, home: CharacterState, limit_ms: u64) -> io::Result<Played> {
        let mut e = self.clone();
        if e.power_up_rng.is_some() {
            e.power_up_rng = Some(Rng::seeded(u64::from(id) << 16 | person.seed << 8 | u64::from(person.level)));
        }
        e.crit_seed = e.crit_seed.wrapping_add(person.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let job = person.job;
        e.set_worn_job(job, person.level, true, person.worn.iter().copied(), &mut Vec::new());
        e.equip_weapon(job, person.weapon.clone());
        e.begin(id, home.clone(), job)?;
        e.on_zone_ready(job, 0)?;
        let (mut me, mut heading) = e.dungeon().map_or((home.position, 0.0), |d| {
            (d.zone.position, d.zone.rotation[0].atan2(d.zone.rotation[2]))
        });
        let Some(def) = e.fight_run().map(|run| run.def.clone()) else {
            return Err(invalid("the careful player needs a fight file"));
        };
        // With nothing in sight it walks to the places the script waits for.
        let tour: Vec<[f32; 3]> = (def.script.iter())
            .filter_map(|rule| match &rule.when {
                Trigger::PlayerWithin { point, .. } => def.points.get(point)?.first().copied(),
                _ => None,
            })
            .collect();
        // Rooms a phase moves the player to are islands: nobody walks from one to the next, so only
        // what stands on the island of the phase can be reached, and nothing before the first move.
        let islands: Vec<_> = (def.place.rooms.iter())
            .filter_map(|room| Some((room.landing.as_ref()?.phase?, room)))
            .collect();
        let kind_of = |e: &Self, guid: u64| {
            let run = e.fight_run()?;
            Some(run.def.roster[run.slot_of(guid)?].kind.clone())
        };
        let foes_met: BTreeMap<_, _> = (e.dungeon().into_iter())
            .flat_map(|arena| &arena.enemies)
            .filter_map(|foe| Some((kind_of(&e, foe.guid)?, (foe.max_health, foe.damage))))
            .collect();
        let (mut t, mut hurt_at, mut selected, mut stop) = (0_u64, 0_u64, None, 0_usize);
        let (mut knockouts, mut down, mut potions, mut potion_ready) = (0_u32, false, 0_u32, 0_u64);
        let mut sips: Vec<(u64, u32)> = Vec::new();
        let (mut resting, mut clear_of_door, mut last_hp) = (false, false, e.player_health().0);
        // A target that does not fall for a minute and a half is left alone for a while.
        let (mut standing, mut moved_at, mut skip) = (usize::MAX, 0_u64, BTreeMap::<u64, u64>::new());
        let mut end = SimEnd::Timeout;
        while t < limit_ms {
            t += STEP_MS;
            match e.state.active.as_ref().map(|active| active.phase.clone()) {
                Some(EncounterPhase::Won) => end = SimEnd::Won,
                Some(EncounterPhase::Lost) | None => end = SimEnd::Lost,
                _ => {}
            }
            let Some(run) = e.fight_run().filter(|_| end == SimEnd::Timeout) else {
                break;
            };
            let (hp, max) = e.player_health();
            if hp < last_hp {
                hurt_at = t;
            }
            last_hp = hp;
            let slot = |guid| run.slot_of(guid).map(|i| &def.roster[i]);
            let ashore = |at| islands.is_empty()
                || islands.iter().any(|(phase, room)| *phase == run.phase() && room.contains(at));
            let foes: Vec<_> = (e.standing_enemies().into_iter())
                .filter(|foe| slot(foe.0).is_none_or(|slot| slot.side != Side::Ally))
                .filter(|foe| ashore(foe.1))
                .collect();
            if foes.len() != standing {
                (standing, moved_at) = (foes.len(), t);
            }
            let ward = (def.objectives.iter())
                .filter(|goal| {
                    goal.kind == GoalKind::Escort && goal.route.is_some()
                        && run.goal(&goal.id).is_some_and(|now| now.0 == GoalState::Active)
                })
                .flat_map(|goal| def.targets(&goal.target))
                .find(|&i| run.life(def.guid(Some(i))) == Some(Life::Alive))
                .map(|i| run.bind.spots.get(&i).map_or(def.roster[i].spot, |spot| spot.0));
            let exit = e.open_exit();
            let nearest = foes.iter().map(|foe| distance(me, foe.1)).fold(f32::MAX, f32::min);
            let boss_up = foes.iter().any(|foe| slot(foe.0).is_some_and(|slot| slot.boss));
            // A thing without rules of its own neither strikes nor calls anybody.
            let idle_thing = |foe: &(u64, [f32; 3], bool)| slot(foe.0).is_some_and(|slot| {
                let own = def.actors.get(&slot.key).and_then(|row| row.behaviour.as_ref());
                let acts = own.or_else(|| def.resolved.get(&slot.kind)?.behaviour.as_ref())
                    .and_then(|behaviour| behaviour["rules"].as_array())
                    .is_some_and(|rules| !rules.is_empty());
                slot.rank == Rank::Object && !acts
            });
            let pressed = person.foes_first
                && foes.iter().any(|foe| !foe.2 && !idle_thing(foe) && distance(me, foe.1) < 14.0);
            // What heals the boss first, then the one in hand, then the nearest.
            let far = |foe: &(u64, [f32; 3], bool)| {
                let heals = boss_up && slot(foe.0).is_some_and(|slot| slot.kind == "cauldron");
                distance(me, foe.1) - if Some(foe.0) == selected { 6.0 } else { 0.0 } - if heals { 500.0 } else { 0.0 }
            };
            let target = (foes.iter())
                .filter(|foe| exit.is_none() && !foe.2 && skip.get(&foe.0).is_none_or(|&until| t > until))
                .filter(|foe| !(pressed && idle_thing(*foe)))
                .filter(|foe| ward.is_none_or(|at| distance(at, foe.1) < 24.0 || distance(me, foe.1) < 9.0))
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .copied();
            selected = target.map(|foe| foe.0);
            if let Some(guid) = selected && t - moved_at > 90_000 {
                skip.insert(guid, t + 60_000);
                moved_at = t;
            }
            let reach = person.reach + selected.map_or(0.0, |guid| e.target_radius(guid));
            let captive = run.freeable().into_iter().find(|captive| ashore(captive.1));
            let waiting = foes.iter().find(|foe| foe.2).map(|foe| foe.1);
            let heart = (e.health_pickups().into_iter())
                .filter(|at| hp * 20 < max * 17 && distance(me, *at) < 15.0)
                .min_by(|a, b| distance(me, *a).total_cmp(&distance(me, *b)));
            let quiet = t - hurt_at > 2_500 && nearest > 9.0;
            if quiet && exit.is_none() && ward.is_none() && hp * 10 < max * 7 {
                resting = true;
            }
            if !quiet || exit.is_some() || hp * 100 >= max * 95 {
                resting = false;
            }
            let (to, near) = if let Some(at) = heart {
                (at, 0.0)
            } else if resting {
                (me, 0.0)
            } else if let Some((_, at, _)) = target {
                (at, (reach - 1.0).clamp(1.5, 13.0))
            } else if let Some(at) = ward {
                (at, 2.0)
            } else if let Some(door) = exit {
                // The door opens for who comes to it, not for who already stands in it.
                (if std::mem::replace(&mut clear_of_door, true) { door } else { me }, 0.0)
            } else if let Some(at) = captive.map(|captive| captive.1).or(waiting) {
                (at, 1.5)
            } else if tour.is_empty() {
                (me, 0.0)
            } else {
                stop += usize::from(distance(me, tour[stop % tour.len()]) < 2.0);
                (tour[stop % tour.len()], 0.5)
            };
            let arrived = !down && approach(&mut me, &mut heading, to, near);
            e.tick(me, job, t)?;
            // The gateway moves a player there (`gameplay/group_arena.rs`).
            if let Some(landing) = e.fight_run().and_then(|run| run.room_landing(me)) {
                me = landing.at;
                continue;
            }
            if arrived && heart.is_none() && target.is_none() && exit.is_some() && def.place.exit_requires_use {
                e.interact(def.guid(None), me, t);
            }
            if let (None, Some((guid, at))) = (target, captive) && !down && distance(me, at) <= 3.0 {
                e.interact(guid, me, t);
            }
            let (hp, max) = e.player_health();
            knockouts += u32::from(hp == 0 && !down);
            down = hp == 0;
            if down {
                sips.clear();
                resting = false;
                continue;
            }
            let due: Vec<u32> = sips.iter().filter(|sip| t >= sip.0).map(|sip| sip.1).collect();
            sips.retain(|sip| t < sip.0);
            for percent in due {
                e.heal_player_percent(percent);
            }
            if hp * 2 < max && !quiet && potions < person.potions && t >= potion_ready {
                potions += 1;
                potion_ready = t + 10_000;
                e.heal_player_percent(2);
                sips = [7, 7, 7, 6, 6].into_iter().zip(1..).map(|(percent, s)| (t + s * 1_000, percent)).collect();
            }
            if !resting && let Some((guid, at, _)) = target && distance(me, at) <= reach {
                if e.energy >= 100 {
                    e.cast_slot(1, guid, me, job, t)?;
                }
                e.attack(guid, me, job, 0, t)?;
            }
        }
        let (health, max_health) = e.player_health();
        let left = e.standing_enemies().iter().filter_map(|foe| kind_of(&e, foe.0)).collect::<BTreeSet<_>>();
        Ok(Played {
            end,
            seconds: t as f32 / 1000.0,
            knockouts,
            potions,
            health,
            max_health,
            left: left.into_iter().collect(),
            foes: foes_met,
        })
    }
}
