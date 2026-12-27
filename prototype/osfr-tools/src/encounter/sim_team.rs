//! A group in one shared run without a server: what the gateway's arena driver does each tick
//! (`osfr_gateway/group_arena.rs`), on copies of the engine. The team dungeon tests and the
//! group simulations run on it; nothing it does reaches a save.
use super::director::{Life, fight::{GoalKind, GoalState}};
use super::*;
use crate::opening_abilities::JobAbility;

/// One member of the group.
#[derive(Clone)]
pub struct Seat {
    pub engine: EncounterEngine,
    pub guid: u64,
    pub profile: i32,
    pub at: [f32; 3],
    /// Has not left and is not disconnected.
    pub here: bool,
    /// Every packet the last step made for this member, their own and the group's.
    pub replies: Vec<Vec<u8>>,
    /// What the run paid them.
    pub rewards: Vec<EncounterReward>,
    pub facts: Vec<FightFact>,
    /// Most packets one step made for this member.
    pub busiest: usize,
}

/// How well a simulated group plays (all numbers (R)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// Chance to notice the warning of a blast at all.
    pub care: f32,
    /// How late each of them steps out of a blast they noticed; also the pause between two blows.
    pub react_ms: u64,
    /// How late the group sees a new task.
    pub slow_ms: u64,
    /// This many, the last ones, only stand where they are.
    pub idle: usize,
    pub seed: u64,
}

impl Skill {
    pub const GOOD: Skill = Skill { care: 0.8, react_ms: 0, slow_ms: 2_000, idle: 0, seed: 1 };
    /// People on an evening: late, a third of the warnings missed, and one of them is getting tea.
    pub const CLUMSY: Skill = Skill { care: 0.67, react_ms: 900, slow_ms: 6_000, idle: 1, seed: 1 };
}

#[derive(Clone)]
pub struct TeamRig {
    pub seats: Vec<Seat>,
    pub arena: SharedArena,
    pub now: u64,
}

/// How a group's simulated run went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TeamClear {
    pub won: bool,
    pub seconds: f32,
    /// Knockouts of each player.
    pub falls: Vec<u32>,
    pub restarts: u32,
    /// When each goal with a checkpoint was done.
    pub rooms: Vec<(String, f32)>,
    /// The worst of the run for the server: enemies standing at once, packets for one player in one step.
    pub most_enemies: usize,
    pub busiest: usize,
    /// The longest time in which nothing moved on: no goal, no boss's health, no new try. Seconds.
    pub still: f32,
}

/// (R) A run in which nothing moves on for so long is stuck, and the simulation gives up.
const STUCK_MS: u64 = 300_000;

impl TeamRig {
    /// `jobs` (job, level) enter battle `id` together. The first of them starts it.
    pub fn enter(engine: &EncounterEngine, id: u32, home: &CharacterState, jobs: &[(i32, u32)]) -> io::Result<Self> {
        let mut seats = Vec::new();
        for (i, &(profile, level)) in jobs.iter().enumerate() {
            let mut engine = engine.clone();
            if engine.power_up_rng.is_some() {
                engine.power_up_rng = Some(Rng::seeded(u64::from(id) << 8 | i as u64));
            }
            let guid = i as u64 + 1;
            engine.set_player_guid(guid);
            engine.set_player_job(profile, level);
            engine.begin(id, CharacterState { guid, ..home.clone() }, profile)?;
            let replies = engine.on_zone_ready(profile, 1_000)?.replies;
            let at = engine.dungeon().map_or(home.position, |d| d.zone.position);
            seats.push(Seat {
                engine, guid, profile, at, here: true, replies,
                rewards: Vec::new(), facts: Vec::new(), busiest: 0,
            });
        }
        let mut arena = (seats.first())
            .and_then(|seat| seat.engine.arena_of(seat.guid, (id, 0, 0)))
            .ok_or_else(|| invalid("this battle has no shared run"))?;
        arena.members.extend(seats.iter().map(|seat| seat.guid));
        Ok(Self { seats, arena, now: 1_000 })
    }

    /// One action of member `i` in the shared run.
    pub fn act(
        &mut self,
        i: usize,
        action: impl FnOnce(&mut EncounterEngine, u64) -> io::Result<EncounterOutcome>,
    ) -> io::Result<()> {
        let seat = &mut self.seats[i];
        if !seat.engine.enter_arena(&self.arena, seat.guid) {
            return Ok(());
        }
        let out = action(&mut seat.engine, self.now);
        seat.engine.leave_arena(&mut self.arena);
        let out = out?;
        seat.replies.extend(out.replies);
        seat.rewards.extend(out.rewards);
        seat.facts.extend(out.facts);
        Ok(())
    }

    /// Member `i` clicks the actor `guid` from beside it.
    pub fn click(&mut self, i: usize, guid: u64, at: [f32; 3]) -> io::Result<()> {
        self.seats[i].at = at;
        self.act(i, |engine, now| Ok(engine.interact(guid, at, now)))
    }

    /// Member `i` is gone: left, or their connection was lost.
    pub fn drop_member(&mut self, i: usize) {
        self.seats[i].here = false;
        self.arena.members.remove(&self.seats[i].guid);
    }

    /// The next tick of the run, for everybody in it.
    pub fn step(&mut self, ms: u64) -> io::Result<()> {
        self.now += ms;
        let now = self.now;
        for seat in &mut self.seats {
            seat.replies.clear();
        }
        let here: Vec<usize> = (0..self.seats.len()).filter(|&i| self.seats[i].here).collect();
        if self.arena.won() {
            for &i in &here {
                self.act(i, |engine, now| Ok(engine.finish_shared_win(now)))?;
            }
        } else if let Some(&driver) = here.first() {
            let players: Vec<FieldParticipant> = (here.iter())
                .filter_map(|&i| self.seats[i].engine.arena_participant(self.seats[i].guid, self.seats[i].at))
                .collect();
            if !players.is_empty() {
                let (mut hits, mut shared) = (Vec::new(), Vec::new());
                self.act(driver, |engine, now| {
                    hits = engine.tick_arena_enemies(&players, now, ms);
                    shared = engine.tick_shared_run(&players, now);
                    Ok(EncounterOutcome::default())
                })?;
                for &i in &here {
                    self.seats[i].replies.extend(hits.iter().flat_map(|hit| hit.2.iter().cloned()));
                    self.seats[i].replies.extend(shared.iter().cloned());
                }
                for (guid, damage, _) in hits.into_iter().filter(|hit| hit.1 > 0) {
                    let Some(&i) = here.iter().find(|&&i| self.seats[i].guid == guid) else { continue };
                    self.act(i, |engine, now| {
                        let mut out = engine.receive_arena_damage(damage, now);
                        engine.react_to_arena_hits(now, &mut out)?;
                        Ok(out)
                    })?;
                }
            }
        }
        for &i in &here {
            let (at, profile) = (self.seats[i].at, self.seats[i].profile);
            self.act(i, |engine, _| engine.tick(at, profile, now))?;
            if let Some((spot, _)) = self.seats[i].engine.team_landing(at) {
                self.seats[i].at = spot;
            }
        }
        for seat in &mut self.seats {
            seat.busiest = seat.busiest.max(seat.replies.len());
        }
        Ok(())
    }

    /// Steps of a tenth of a second for `ms`.
    pub fn wait(&mut self, ms: u64) -> io::Result<()> {
        (0..ms.div_ceil(100)).try_for_each(|_| self.step(100))
    }

    /// The whole group plays until the run is over or `limit_ms` is up. Each plays the rotation
    /// of their own bar (`simulate_clear`): a strike when the energy allows, First Aid below 60 %
    /// health, hearts below 85 %. They stand at the places that must be held together, lead who
    /// must be led, go where a goal sends them, click what it wants clicked, and step out of a warned blast as well as
    /// `skill` lets them. They walk straight at 8 m/s, through walls, so a real group needs longer.
    pub fn play(&mut self, bars: &[Vec<JobAbility>], skill: &Skill, limit_ms: u64) -> io::Result<TeamClear> {
        let begun = self.now;
        let mut out = TeamClear { falls: vec![0; self.seats.len()], ..Default::default() };
        let mut down = vec![false; self.seats.len()];
        let mut rng = Rng::seeded(skill.seed << 40 | (self.seats.len() as u64) << 32 | skill.slow_ms);
        // For each warning and player, when they start to run, if they noticed it.
        let mut dodges: BTreeMap<(u64, u64, usize), Option<u64>> = BTreeMap::new();
        let awake = self.seats.len() - skill.idle.min(self.seats.len() - 1);
        let pause = 1 + skill.react_ms / 100;
        let mut task_since = None;
        let mut rooms = Vec::new();
        let mut moved = (Vec::new(), begun);
        while self.now < begun + limit_ms {
            let phases: Vec<_> = self.seats.iter().filter(|s| s.here).map(|s| s.engine.run_phase()).collect();
            if phases.iter().all(|phase| *phase == Some(EncounterPhase::Won)) {
                out.won = true;
                break;
            }
            if phases.iter().all(|phase| !matches!(phase, Some(EncounterPhase::Fighting | EncounterPhase::Loading))) {
                break;
            }
            let Some(run) = self.arena.run().cloned() else { break };
            let def = run.def.clone();
            for (goal, state) in def.objectives.iter().zip(&run.goals) {
                if goal.checkpoint.is_some() && state.state == GoalState::Done && !rooms.iter().any(|(id, _)| *id == goal.id) {
                    rooms.push((goal.id.clone(), (self.now - begun) as f32 / 1_000.0));
                }
            }
            out.restarts = run.team_restarts();
            let mut mark: Vec<u32> = run.goals.iter().flat_map(|goal| [goal.state as u32, goal.done]).collect();
            mark.push(out.restarts);
            mark.extend(self.arena.enemies().iter().filter(|e| run.slot_of(e.guid).is_some_and(|i| def.roster[i].boss)).map(|e| e.health));
            if mark != moved.0 {
                moved = (mark, self.now);
            }
            out.still = out.still.max((self.now - moved.1) as f32 / 1_000.0);
            if self.now - moved.1 > STUCK_MS {
                break;
            }
            let enemies = self.seats.iter().find(|s| s.here).map_or_else(Vec::new, |s| {
                let mut engine = s.engine.clone();
                engine.enter_arena(&self.arena, s.guid);
                engine.standing_enemies()
            });
            out.most_enemies = out.most_enemies.max(enemies.len());
            // Places to hold: those of an open goal, or those round a shielded enemy once they count.
            let hold = def.holds.iter().find(|(name, hold)| {
                let shielded = def.points.get(&hold.points).is_some_and(|points| {
                    enemies.iter().any(|e| e.2 && points.iter().any(|at| distance(*at, e.1) < 40.0))
                });
                def.objectives.iter().zip(&run.goals).any(|(goal, state)| {
                    goal.kind == GoalKind::Hold && goal.target.point.as_ref() == Some(name) && state.state == GoalState::Active
                }) || shielded && run.wants_hold(name) && !def.objectives.iter().any(|goal| goal.kind == GoalKind::Hold && goal.target.point.as_ref() == Some(name))
            });
            task_since = hold.is_some().then(|| task_since.unwrap_or(self.now));
            let ready = task_since.is_some_and(|since| self.now >= since + skill.slow_ms);
            let mut free: Vec<[f32; 3]> = hold.filter(|_| ready).and_then(|(_, hold)| {
                let need = run.hold_need(hold) as usize;
                Some(def.points.get(&hold.points)?.iter().copied().take(need).collect())
            }).unwrap_or_default();
            // Whom to lead, and where.
            let mut lead = def.objectives.iter().zip(&run.goals).find_map(|(goal, state)| {
                let to = def.roster.iter().find(|slot| Some(&slot.key) == goal.to.as_ref())?.spot;
                let i = def.targets(&goal.target).into_iter().find(|&i| run.lives[i] == Life::Alive)?;
                (state.state == GoalState::Active && goal.route.is_none()).then(|| (i, run.bind.followers.get(&i).cloned(), to))
            });
            // Who walks a fixed way: where they are, and whether they still wait to be asked.
            let walker = def.objectives.iter().zip(&run.goals).find_map(|(goal, state)| {
                goal.route.as_ref().filter(|_| goal.kind == GoalKind::Escort && state.state == GoalState::Active)?;
                let i = def.targets(&goal.target).into_iter().find(|&i| run.lives[i] == Life::Alive)?;
                let held = goal.stops.get(&1).and_then(|stop| stop.blocked_by.as_ref()).is_some_and(|tag| {
                    def.roster.iter().zip(&run.lives).any(|(slot, life)| slot.tags.contains(tag) && matches!(life, Life::Waiting | Life::Alive))
                });
                Some((i, run.bind.spots.get(&i).map_or(def.roster[i].spot, |spot| spot.0), held))
            });
            // What an open goal wants clicked. Half the group does it, the others fight.
            let mut clicks: Vec<(u64, [f32; 3])> = (def.roster.iter().enumerate())
                .filter(|(i, slot)| {
                    run.lives[*i] == Life::Alive && slot.interact.as_ref().and_then(|a| a.goal.as_ref()).is_some_and(|id| {
                        def.objectives.iter().zip(&run.goals).any(|(goal, state)| {
                            let asks = goal.kind != GoalKind::Escort || walker.is_some_and(|w| w.0 == *i && w.2);
                            goal.id == *id && asks && state.state == GoalState::Active
                        })
                    })
                })
                .map(|(i, slot)| (def.guid(Some(i)), slot.spot))
                .collect();
            let mut hands = awake.div_ceil(2);
            // Where to go when nobody is left to fight: the place an open goal names, or the next wave's.
            let named = def.objectives.iter().zip(&run.goals).find_map(|(goal, state)| {
                (goal.kind == GoalKind::Reach && state.state == GoalState::Active).then_some(goal.target.point.as_deref()?)
            });
            let ahead = walker.map(|w| w.1).or_else(|| named.or_else(|| run.places_ahead().first().copied())
                .and_then(|name| def.points.get(name)?.first().copied()));
            let door = run.exit_open.then(|| run.door_spot());
            for i in 0..self.seats.len() {
                if !self.seats[i].here {
                    continue;
                }
                let (hp, most) = self.seats[i].engine.player_health();
                out.falls[i] += u32::from(hp == 0 && !down[i]);
                down[i] = hp == 0;
                if down[i] {
                    continue;
                }
                if i >= awake && door.is_none() {
                    continue;
                }
                let me = self.seats[i].at;
                let nearest = |from: [f32; 3]| enemies.iter().filter(|e| !e.2)
                    .min_by(|a, b| distance(from, a.1).total_cmp(&distance(from, b.1)));
                let heart = (hp * 20 < most * 17).then(|| {
                    let hearts = self.seats[i].engine.health_pickups();
                    hearts.into_iter().min_by(|a, b| distance(me, *a).total_cmp(&distance(me, *b)))
                }).flatten().filter(|at| distance(me, *at) < 15.0);
                let blast = self.arena.sim.landings.iter().find(|l| {
                    l.attack.radius >= 4.0 && distance(me, l.point) < l.attack.radius + 0.5
                }).filter(|l| {
                    dodges.entry((l.guid, l.due, i))
                        .or_insert_with(|| (rng.next_f64() < f64::from(skill.care)).then_some(self.now + skill.react_ms))
                        .is_some_and(|from| self.now >= from)
                });
                let mut target = None;
                let (to, stop) = if let Some(l) = blast {
                    let away = [me[0] - l.point[0], 0.0, me[2] - l.point[2]];
                    let far = (away[0] * away[0] + away[2] * away[2]).sqrt().max(0.1);
                    let step = l.attack.radius + 2.0;
                    ([l.point[0] + away[0] / far * step, me[1], l.point[2] + away[2] / far * step], 0.0)
                } else if let Some(at) = door {
                    (at, 0.0)
                } else if !free.is_empty() {
                    let place = (0..free.len()).min_by(|a, b| distance(me, free[*a]).total_cmp(&distance(me, free[*b])));
                    let at = free.remove(place.unwrap_or(0));
                    target = nearest(at).filter(|e| distance(at, e.1) < 5.0).copied();
                    (at, 1.0)
                } else if let Some((slot, follower, goal)) = lead.take_if(|l| l.1.as_ref().is_none_or(|f| f.leader.is_none_or(|g| g == self.seats[i].guid))) {
                    match follower {
                        Some(f) if f.leader.is_some() => (if distance(me, f.at) > 9.0 { me } else { goal }, 0.0),
                        follower => {
                            let at = follower.map_or(def.roster[slot].spot, |f| f.at);
                            if distance(me, at) < 4.0 {
                                let guid = def.guid(Some(slot));
                                self.act(i, |engine, now| Ok(engine.interact(guid, me, now)))?;
                            }
                            (at, 2.0)
                        }
                    }
                } else if hands > 0 && let Some(place) = (0..clicks.len())
                    .min_by(|a, b| distance(me, clicks[*a].1).total_cmp(&distance(me, clicks[*b].1)))
                {
                    hands -= 1;
                    let (guid, at) = clicks.remove(place);
                    if distance(me, at) < 2.5 {
                        self.act(i, |engine, now| Ok(engine.interact(guid, me, now)))?;
                    }
                    target = nearest(me).filter(|e| distance(me, e.1) < 4.5).copied();
                    (at, 1.0)
                } else if let Some(at) = heart {
                    (at, 0.0)
                } else if let Some(enemy) = nearest(me) {
                    target = Some(*enemy);
                    (enemy.1, 2.0)
                } else {
                    (ahead.unwrap_or(me), 2.0)
                };
                let left = distance(me, to);
                if left > stop {
                    let step = (0.8_f32).min(left - stop) / left;
                    for (here, there) in self.seats[i].at.iter_mut().zip(to) {
                        *here += (there - *here) * step;
                    }
                }
                let (me, profile, bar) = (self.seats[i].at, self.seats[i].profile, &bars[i]);
                let heal = bar.iter().find(|a| a.heal > 0 && a.damage_multiplier == 0.0).filter(|_| hp * 10 < most * 6);
                if let Some(heal) = heal {
                    self.act(i, |engine, now| engine.job_ability(heal, 1, me, profile, now))?;
                }
                let ready = (self.now / 100 + i as u64).is_multiple_of(pause);
                if let Some((guid, at, _)) = target && ready && distance(me, at) < 4.5 {
                    if let Some(strike) = bar.iter().find(|a| a.damage_multiplier > 0.0) {
                        self.act(i, |engine, now| engine.job_ability(strike, guid, me, profile, now))?;
                    }
                    self.act(i, |engine, now| engine.attack(guid, me, profile, 0, now))?;
                }
            }
            self.step(100)?;
        }
        out.seconds = (self.now - begun) as f32 / 1_000.0;
        out.rooms = rooms;
        out.busiest = self.seats.iter().map(|seat| seat.busiest).max().unwrap_or(0);
        Ok(out)
    }

    /// The run as its last action left it.
    pub fn run(&self) -> Option<&director::Run> {
        self.arena.run()
    }
}
