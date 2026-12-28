//! Team dungeons: what a fight file's `rules.team` and `holds` add to a run (all of it (R)).
//!
//! - enemy strength follows the players who are in the run now (`team_strength`);
//! - the whole team down starts the room again, not the dungeon (`team_step`, `restart_room`): a
//!   goal with a `checkpoint` is where the next try begins;
//! - `holds` are places that several players must stand on at the same time;
//! - who took no part in the fighting is paid nothing, and a second clear on one day pays less.
//!
//! The numbers live in the fight file; the times below are how the client is given time to clear
//! a room and to load the same actors again.
use super::fight::*;
use super::*;
use crate::gameplay::GameplayState;

/// From the fall of the last player to the room's new start: time to read what happened.
const WIPE_MS: u64 = 4_000;
/// The client may drop an actor that is removed and added again in one update, so the room's
/// actors come back this long after they were taken away. Longer than the body of one that fell just
/// before lies and fades (`death_delay_ms` of a battle and 1 s).
const REFILL_MS: u64 = 3_500;
/// (R) How long nobody in the room can be hurt once its actors are back.
const UNHURT_MS: u64 = 2_000;
/// A player who did nothing for this long is not taking part.
const IDLE_MS: u64 = 20_000;
/// Without a life left, a team waits this long for those who still stand but do nothing.
const ABSENT_MS: u64 = 30_000;
/// Fight time counts while somebody in the team acted this recently.
const FIGHT_MS: u64 = 10_000;
/// Most team dungeons one server keeps for players who all lost their connection.
const MOST_KEPT: usize = 8;
/// (R) The client reports the flight of a pushed player as steps, for at most this long after they
/// can stand again.
const PUSH_MS: u64 = 2_000;
/// How close a player must be to where the room begins to count as brought back there.
const LANDED_M: f32 = 6.0;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Team {
    /// Percent more health of every enemy for each player after the first.
    pub health_per_player: u32,
    /// Percent more damage of every enemy for each player after the first.
    pub damage_per_player: u32,
    /// Times the team may stand up again in one room, for each player in it. After that a player
    /// who falls stays down until the room is done or starts again.
    pub lives_per_player: u32,
    /// How often a room may start again before the dungeon is lost.
    pub restarts: u32,
    /// Percent of the run's fighting that a player must take part in to be paid.
    pub least_share: u32,
    /// Clears of this dungeon on one day that pay in full, and what later ones pay in percent
    /// (coins and XP only).
    pub full_rewards_per_day: u32,
    pub repeat_percent: u32,
    /// Seconds that the dungeon waits, standing still, when everybody in it lost the connection.
    pub keep_s: u32,
}

impl Default for Team {
    fn default() -> Self {
        Self {
            health_per_player: 65,
            damage_per_player: 4,
            lives_per_player: 2,
            restarts: 10,
            least_share: 25,
            full_rewards_per_day: 1,
            repeat_percent: 25,
            keep_s: 180,
        }
    }
}

impl Team {
    pub(super) fn check(&self) -> Result<(), String> {
        let ok = self.health_per_player <= 200
            && self.damage_per_player <= 100
            && self.lives_per_player <= 20
            && (1..=99).contains(&self.restarts)
            && self.least_share <= 90
            && (1..=99).contains(&self.full_rewards_per_day)
            && self.repeat_percent <= 100
            && self.keep_s <= 600;
        ok.then_some(()).ok_or(
            "/rules/team: health_per_player 0..200, damage_per_player 0..100, lives_per_player 0..20, \
             restarts 1..99, least_share 0..90, full_rewards_per_day 1..99, repeat_percent 0..100, keep_s 0..600"
                .into(),
        )
    }
}

/// A goal's `checkpoint`: once the goal is done, a team that falls starts again here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub at: [f32; 3],
    #[serde(default = "ahead")]
    pub heading: [f32; 3],
}

fn ahead() -> [f32; 3] {
    [0.0, 0.0, 1.0]
}

/// Places that must be stood on at the same time, by as many players as `needs` says for a team
/// of 1, 2, 3 .. (the last number holds for every larger team). After `ms` the fight hears the
/// signal `held:<name>`, and again after every further `ms`; `released:<name>` when too few stand
/// there. A `hold` goal is done at the first of them.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub points: String,
    #[serde(default = "arm")]
    pub radius: f32,
    pub needs: Vec<u32>,
    pub ms: u64,
    /// Played at each place once a second while somebody stands on it.
    #[serde(default)]
    pub effect: Option<i32>,
}

fn arm() -> f32 {
    3.0
}

impl Hold {
    pub(in crate::encounter) fn need(&self, players: u8) -> u32 {
        let at = usize::from(players.max(1)) - 1;
        self.needs.get(at).or(self.needs.last()).copied().unwrap_or(1)
    }
}

/// How a hold stands: places taken, places needed, and for how long that was enough.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Holding {
    pub held: u32,
    pub need: u32,
    since: Option<u64>,
    pulse: u64,
}

/// What one player did in the run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Part {
    acted: Option<u64>,
    /// Their last sign of life: a blow, a click, a step, a turn. Standing where the team needs
    /// somebody is none, though it counts for the pay, and neither is a hit taken: weak enemies
    /// can beat a player who isn't there for minutes.
    awake: Option<u64>,
    fought_ms: u64,
}

/// The run as a room's next try finds it.
#[derive(Debug, PartialEq)]
struct RoomStart {
    saved: run::Saved,
    enemies: Vec<EnemyState>,
    at: Checkpoint,
}

/// The team's side of a run (`Bind::team`); empty in every other fight.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::encounter) struct TeamRun {
    /// Members lying down.
    pub down: BTreeSet<u64>,
    /// Falls in this room.
    falls: u32,
    /// A goal of the room failed: the room starts again although somebody stands.
    pub failed: bool,
    /// The last try is over: the next failure ends the run.
    pub last: bool,
    /// Since when those who still stand do nothing, while others lie there for good.
    absent: Option<u64>,
    /// Members who fell after the last life: who leaves and comes back lies down again.
    fallen: BTreeSet<u64>,
    /// When the room starts again, and from when its actors may show.
    wipe: Option<u64>,
    refill_at: u64,
    pub restarts: u32,
    /// Of them, those that were nobody's fault: they use up no try. `free`: the next is one.
    spared: u32,
    free: bool,
    /// The goal (place in the list, from 1) whose checkpoint counts, and the room behind it.
    reached: usize,
    room: Option<Arc<RoomStart>>,
    /// Actors on screen when the room was cleared, for every member's own client.
    cleared: Arc<Vec<u64>>,
    /// Enemies that already dropped their coins.
    pub looted: BTreeSet<u64>,
    /// Of them, those that fell again in a later try.
    pub again: BTreeSet<u64>,
    /// What was paid besides the win, and in which try each scripted drop first came.
    paid: BTreeSet<Paid>,
    dropped: BTreeMap<(usize, u64, String), Dropped>,
    /// What the script laid on the ground so far. Each member's own step picks up from here, so
    /// that everybody has their own hearts.
    gifts: Arc<Vec<Gift>>,
    /// Who had the coins of which of them: nobody twice in one run, also after leaving and coming back.
    given: BTreeSet<(u64, usize)>,
    parts: BTreeMap<u64, Part>,
    fought_ms: u64,
    pub holding: BTreeMap<String, Holding>,
    /// The members' combat levels, and the level the enemies are made for now (`rules.grow_with_level`).
    pub levels: BTreeMap<u64, u32>,
    level: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Gift {
    table: String,
    at: [f32; 3],
    now_ms: u64,
    /// With coins and bags, for those whom the dungeon pays.
    pays: Option<String>,
}

/// How often the script dropped one table in one room: paid for, and in this try.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Dropped {
    paid: u32,
    now: u32,
    of: u32,
}

/// Something that a run pays once, however often its room starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Paid {
    Chest(u64),
    /// The item for a bonus goal (place in the list), to this member.
    Bonus(usize, u64),
}

impl super::Seen {
    /// Whether the player took a step or a turn of their own since the last call.
    fn moves(&mut self, at: [f32; 3], facing: [f32; 3], now_ms: u64) -> bool {
        let old = self.stands.replace((at, facing));
        now_ms >= self.pushed_until && old.is_some_and(|old| old != (at, facing))
    }
}

impl TeamRun {
    /// `who` hit, healed, held a place or carried something.
    pub fn acted(&mut self, who: u64, now_ms: u64) {
        self.parts.entry(who).or_default().acted = Some(now_ms);
    }

    fn woke(&mut self, who: u64, now_ms: u64) {
        self.parts.entry(who).or_default().awake = Some(now_ms);
    }

    fn count_time(&mut self, elapsed: u64, now_ms: u64) {
        let within = |part: &Part, ms: u64| part.acted.is_some_and(|at| now_ms.saturating_sub(at) < ms);
        if !self.parts.values().any(|part| within(part, FIGHT_MS)) {
            return;
        }
        self.fought_ms += elapsed;
        for part in self.parts.values_mut().filter(|part| within(part, IDLE_MS)) {
            part.fought_ms += elapsed;
        }
    }

    /// Of a team of `size` some lie there, and the others all stand and have done nothing lately: a
    /// player who left the keyboard must not keep the rest on the ground. Who still loads counts as
    /// neither.
    fn nobody_fights(&self, party: impl Iterator<Item = u64>, size: usize, now_ms: u64) -> bool {
        let standing: Vec<u64> = party.filter(|who| !self.down.contains(who)).collect();
        !self.down.is_empty() && self.down.len() + standing.len() >= size && standing.iter().all(|who| {
            let awake = self.parts.get(who).and_then(|part| part.awake);
            awake.is_none_or(|at| now_ms.saturating_sub(at) >= FIGHT_MS)
        })
    }

    /// Tries of the present room that were used up.
    fn tries(&self) -> u32 {
        self.restarts.saturating_sub(self.spared)
    }

    fn earned(&self, who: u64, least_share: u32) -> bool {
        let mine = self.parts.get(&who).map_or(0, |part| part.fought_ms);
        mine * 100 >= self.fought_ms * u64::from(least_share)
    }

    /// The room is being cleared or has not come back yet: nothing in it moves.
    pub fn paused(&self, now_ms: u64) -> bool {
        self.wipe.is_some() || now_ms < self.refill_at
    }
}

impl SharedArena {
    /// Nobody is in the run. A team dungeon whose players all lost their connection waits for
    /// them, `others` such dungeons counted. `false`: it ends.
    pub fn keep(&mut self, now_ms: u64, others: usize) -> bool {
        let wait = self.run().and_then(Run::team).map_or(0, |team| u64::from(team.keep_s) * 1_000);
        let hope = !self.won() && !self.lost() && !self.faulted;
        match self.kept_since {
            Some(since) => now_ms.saturating_sub(since) < wait,
            None if hope && wait > 0 && !self.away.is_empty() && others < MOST_KEPT => {
                // Lost again before the room even started: the first wait goes on.
                let unused = self.run().is_some_and(|run| run.bind.team.free);
                let since = self.waited_since.filter(|_| unused).unwrap_or(now_ms);
                self.kept_since = Some(since);
                now_ms.saturating_sub(since) < wait
            }
            None => false,
        }
    }

    pub fn is_kept(&self) -> bool {
        self.kept_since.is_some()
    }

    /// The first of them is back: the room starts again at once, and it costs no try.
    pub fn wake(&mut self, now_ms: u64) {
        let Some(since) = self.kept_since.take() else { return };
        self.waited_since = Some(since);
        if let Some(run) = self.run.run.as_mut() {
            run.bind.team.wipe = Some(now_ms);
            run.bind.team.free = true;
        }
    }
}

/// What the end of a run pays this player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::encounter) enum Pay {
    Full,
    /// Percent of the coins and the XP, and nothing else.
    Part(u32),
    Nothing,
}

impl Pay {
    pub fn of(self, amount: u32) -> u32 {
        match self {
            Pay::Full => amount,
            Pay::Part(percent) => (u64::from(amount) * u64::from(percent) / 100) as u32,
            Pay::Nothing => 0,
        }
    }
}

/// Clears of one team dungeon on one day (UTC), saved with the character.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Clears {
    day: u64,
    count: u32,
    /// Chests, bonus items and scripted drops that paid on that day, and how often: leaving and
    /// coming in again brings no more than a second win would.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    taken: BTreeMap<String, u32>,
}

/// (R) So many different ones a day pay in full; a save stays small.
const MOST_TAKEN: usize = 200;

/// The note among the achievement counters that holds a character's clears in the save.
const NOTE: &str = "team_clears:";

/// Before a save: today's clears become one note (`ProgressionExtrasState::notes`). The counter
/// has no room for them, so all of it is in the key.
pub(crate) fn stow(game: &mut GameplayState) {
    let Some(encounter) = &game.encounter else { return };
    let clears: BTreeMap<_, _> = encounter.team_clears.iter().filter(|(_, clears)| clears.day == today()).collect();
    if !clears.is_empty() && let Ok(clears) = serde_json::to_string(&clears) {
        game.progression_extras.get_or_insert_default().notes().insert(NOTE.to_string() + &clears, 1);
    }
}

/// After a load: the note goes back into the state. One that cannot be read stays where it is.
pub(crate) fn unstow(game: &mut GameplayState) {
    let (Some(encounter), Some(extras)) = (&mut game.encounter, &mut game.progression_extras) else { return };
    extras.notes().retain(|key, _| {
        let clears = key.strip_prefix(NOTE).and_then(|note| serde_json::from_str::<BTreeMap<u32, Clears>>(note).ok());
        let read = clears.is_some();
        encounter.team_clears.extend(clears.into_iter().flatten());
        !read
    });
}

fn today() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |time| time.as_secs() / 86_400)
}

impl Run {
    fn team(&self) -> Option<&Team> {
        self.def.rules.team.as_ref()
    }

    /// How often a room of this team dungeon has started again.
    pub fn team_restarts(&self) -> u32 {
        self.bind.team.restarts
    }

    /// Whether the script pays coins and bags for this drop, and the name it goes by. In a team
    /// dungeon the first one of a table in a room pays once, the second once, and so on, however
    /// often the room starts again; hearts and power-ups come every time.
    fn pays_drop(&mut self, source: u64, table: &str) -> Option<String> {
        let team = &mut self.bind.team;
        let (room, tried) = (team.reached, team.restarts);
        let row = team.dropped.entry((room, source, table.into())).or_default();
        if row.of != tried {
            (row.of, row.now) = (tried, 0);
        }
        row.now = row.now.saturating_add(1);
        (row.now > row.paid).then(|| {
            row.paid = row.now;
            format!("drop:{room}:{source}:{table}:{}", row.now)
        })
    }

    /// Whether anything still waits for the places of hold `name`: its open goal, or a rule of the
    /// script that would answer now.
    pub(in crate::encounter) fn wants_hold(&self, name: &str) -> bool {
        let goal = self.def.objectives.iter().zip(&self.goals).any(|(goal, state)| {
            goal.kind == GoalKind::Hold && goal.target.point.as_deref() == Some(name) && state.state == GoalState::Active
        });
        goal || self.hears(&format!("held:{name}")) || self.hears(&format!("released:{name}"))
    }

    /// How many places of `hold` must be taken now. Who lies there for good can take none, so nobody
    /// waits for them. Whoever left is in `fallen` still, but no longer in `down` and in the group.
    pub(in crate::encounter) fn hold_need(&self, hold: &Hold) -> u32 {
        let team = &self.bind.team;
        let lost = team.fallen.intersection(&team.down).count() as u8;
        hold.need(self.group.saturating_sub(lost))
    }

    /// Times somebody may still stand up again in this room.
    fn lives_left(&self, team: &Team) -> u32 {
        (team.lives_per_player * u32::from(self.group.max(1))).saturating_sub(self.bind.team.falls)
    }
}

impl EncounterEngine {
    fn my_guid(&self) -> u64 {
        self.arena.acting.unwrap_or_else(|| self.solo_guid())
    }

    /// This player did something for the team, in their own action.
    pub(in crate::encounter) fn took_part(&mut self, now_ms: u64) {
        let me = self.my_guid();
        if let Some(run) = self.run.run.as_mut().filter(|run| run.team().is_some()) {
            run.bind.team.acted(me, now_ms);
            run.bind.team.woke(me, now_ms);
        }
    }

    /// Where this player stands and looks. A step or a turn shows that somebody is there.
    pub fn stands(&mut self, at: [f32; 3], facing: [f32; 3], now_ms: u64) {
        if self.fight_state.seen.moves(at, facing, now_ms) {
            self.woke(now_ms);
        }
    }

    /// An enemy's blow sends this player flying and keeps them down for `ms`.
    pub(in crate::encounter) fn pushed(&mut self, ms: u32, now_ms: u64) {
        let until = &mut self.fight_state.seen.pushed_until;
        *until = (*until).max(now_ms + u64::from(ms) + PUSH_MS);
    }

    fn woke(&mut self, now_ms: u64) {
        let me = self.my_guid();
        if let Some(run) = self.run.run.as_mut().filter(|run| run.team().is_some()) {
            run.bind.team.woke(me, now_ms);
        }
    }

    /// This member fell. `None`: no team dungeon. Else whether they may stand up again soon, and
    /// the lives left.
    pub(super) fn team_fall(&mut self, run: &mut Run) -> Option<(bool, u32)> {
        let left = run.lives_left(run.team()?);
        let me = self.my_guid();
        run.bind.team.down.insert(me);
        run.bind.team.falls += 1;
        if left == 0 {
            run.bind.team.fallen.insert(me);
        }
        Some((left > 0, left.saturating_sub(1)))
    }

    /// Whether a fallen member may stand up now; they are no longer down when so.
    pub(super) fn team_lets_stand(&mut self) -> bool {
        let me = self.my_guid();
        let Some(run) = self.run.run.as_mut() else { return true };
        if run.team().is_none() {
            return true;
        }
        // Who took the last life keeps it, whoever falls after them.
        let spent = run.bind.team.fallen.contains(&me);
        // Behind the open door the fight is won, and nobody has to lie there for it.
        if !run.exit_open && (run.bind.team.wipe.is_some() || spent) {
            return false;
        }
        run.bind.team.down.remove(&me);
        run.bind.team.fallen.remove(&me);
        true
    }

    /// Every member's own step, and the solo player's: see that the team fell, start the room
    /// again when it is time, and bring this member's client along.
    pub(super) fn team_step(&mut self, run: &mut Run, now_ms: u64, out: &mut EncounterOutcome) {
        let Some(team) = run.team().cloned() else { return };
        self.take_gifts(run, now_ms, out);
        if run.ended.is_some() || run.exit_open {
            return;
        }
        let size = self.arena.party.max(1);
        // `falls` counts the one who may still take the last life.
        let spent = run.bind.team.falls > team.lives_per_player * u32::from(run.group.max(1));
        let party = &self.arena.pace.party;
        let state = &mut run.bind.team;
        let absent = spent && state.nobody_fights(party.iter().map(|(guid, _)| *guid), size, now_ms);
        state.absent = absent.then(|| state.absent.unwrap_or(now_ms));
        let gone = state.absent.is_some_and(|since| now_ms >= since + ABSENT_MS);
        if state.wipe.is_none() && (state.failed || gone || state.down.len() >= size) {
            if state.tries() >= team.restarts {
                state.last = true;
                run.lose();
                return;
            }
            state.wipe = Some(now_ms + WIPE_MS);
        }
        if state.wipe.is_some_and(|due| now_ms >= due) {
            self.restart_room(run, now_ms);
            out.changed = true;
        }
        let state = &run.bind.team;
        // Who comes in later starts where the room does, not at the dungeon's door.
        let joining = !std::mem::replace(&mut self.fight_state.seen.inside, true);
        if joining && state.room.is_none() {
            self.fight_state.seen.restarts = state.restarts;
        }
        if state.wipe.is_some() && !self.fight_state.seen.wiping {
            self.fight_state.seen.wiping = true;
            // A kettle lost while everybody stands is no knockout, and the line must not say so.
            let line = if state.failed && state.down.len() < size {
                "This room is lost. It will start over in a moment."
            } else {
                "Your whole team was knocked out. This room will start over in a moment."
            };
            out.replies.push(crate::chat::broadcast(line));
        }
        let late = joining && state.room.is_some();
        if self.fight_state.seen.restarts == state.restarts && !late {
            self.stay_down(run, now_ms, out);
            return;
        }
        self.fight_state.seen.restarts = state.restarts;
        self.fight_state.seen.wiping = false;
        for &guid in state.cleared.iter().filter(|_| !joining) {
            if run.slot_of(guid).is_some_and(|i| run.def.roster[i].boss) {
                out.replies.push(boss_display(guid, false));
            }
            out.replies.push(remove_at_once(guid));
        }
        if !joining {
            let line = format!("Try {} of {}. You can do this!", state.tries() + 1, team.restarts + 1);
            out.replies.push(crate::chat::broadcast(&line));
        }
        let start = state.room.as_ref().map_or(
            Checkpoint { at: run.def.place.arrive, heading: run.def.place.heading },
            |room| room.at,
        );
        self.fight_state.land = Some((start.at, start.heading));
        self.rise(now_ms, out);
        let back = run.bind.team.refill_at.saturating_add(UNHURT_MS);
        self.fight_state.guarded_until = self.fight_state.guarded_until.max(back);
        self.stay_down(run, now_ms, out);
    }

    /// Out through the red X and in again is no way to stand up: who fell after the last life lies
    /// there until the room is done or starts again.
    fn stay_down(&mut self, run: &mut Run, now_ms: u64, out: &mut EncounterOutcome) {
        let me = self.my_guid();
        if self.state.player_health == 0 || !run.bind.team.fallen.contains(&me) {
            return;
        }
        run.bind.team.down.insert(me);
        self.state.player_health = 0;
        out.changed = true;
        out.replies.push(player_hp(0, self.max_health));
        self.lie_down(bind::NO_LIVES_S, now_ms, out);
    }

    /// The room as it was when the team came to it, for everybody.
    fn restart_room(&mut self, run: &mut Run, now_ms: u64) {
        let mut team = std::mem::take(&mut run.bind.team);
        let def = run.def.clone();
        let room = team.room.clone();
        let mut next = (room.as_ref())
            .and_then(|room| Run::restore(&def, &room.saved, now_ms))
            .unwrap_or_else(|| begin(&def, &Party::default()));
        next.group = run.group;
        next.knockouts = run.knockouts;
        team.cleared = Arc::new(run.bind.shown.iter().copied().collect());
        let rows: Vec<Actor> = self.dungeon().map_or_else(Vec::new, |d| d.enemies.clone());
        if let Some(active) = self.state.active.as_mut() {
            let seen = active.enemies.iter().filter(|s| s.health > 0 && !s.dormant).map(|s| s.guid);
            Arc::make_mut(&mut team.cleared).extend(seen);
            active.enemies = rows
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    let fallen = room.as_ref()
                        .and_then(|room| room.enemies.get(i))
                        .is_some_and(|enemy| enemy.health == 0);
                    EnemyState { health: if fallen { 0 } else { row.max_health }, dormant: true, ..enemy_state(row) }
                })
                .collect();
        }
        // Clocks, targets, warnings and holds of the last try end with it. The way the players
        // came and what they carry on the ground do not.
        let old = std::mem::take(&mut self.arena);
        self.arena = arena_ai::ArenaSim {
            acting: old.acting,
            party: old.party,
            pace: old.pace,
            rolls: old.rolls,
            seen: old.seen,
            rescued: old.rescued,
            ..Default::default()
        };
        self.skills.stuns.clear();
        self.skills.holds.clear();
        self.skills.target_buffs.clear();
        self.skills.kit.book.enemies = Default::default();
        self.run.signals.clear();
        team.down.clear();
        team.holding.clear();
        team.fallen.clear();
        (team.falls, team.failed, team.wipe, team.absent) = (0, false, None, None);
        team.spared += u32::from(std::mem::take(&mut team.free));
        team.refill_at = now_ms + REFILL_MS;
        team.restarts += 1;
        next.bind.team = team;
        *run = next;
    }

    /// Fully healthy and on their feet, whoever lay down and whoever did not.
    fn rise(&mut self, now_ms: u64, out: &mut EncounterOutcome) {
        let lay = self.fight_state.down_since.take().is_some();
        self.fight_state.guarded_until = now_ms.saturating_add(self.rules.revive.fight_grace_ms);
        self.state.player_health = self.max_health;
        out.changed = true;
        out.replies.push(player_hp(self.max_health, self.max_health));
        if lay {
            out.replies.push(respawn_hide(self.battle_ids()));
            out.replies.push(self.knockout_state(false));
        }
    }

    /// Where a restarted room puts this player, until they are there.
    pub(crate) fn team_landing(&self, at: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        self.fight_state.land.filter(|(to, _)| distance(at, *to) > LANDED_M)
    }

    /// The gateway moved this player: the landing is done.
    pub(super) fn landed(&mut self, at: [f32; 3]) {
        if self.team_landing(at).is_none() {
            self.fight_state.land = None;
        }
    }

    /// The parts of a team dungeon that move once for the whole team, before anything else of
    /// the run's step. `true`: the room is empty between two tries.
    pub(super) fn team_drive(
        &mut self,
        run: &mut Run,
        players: &[[f32; 3]],
        elapsed: u64,
        now_ms: u64,
        out: &mut EncounterOutcome,
    ) -> bool {
        if run.team().is_none() {
            if run.def.rules.grow_with_level && !players.is_empty() {
                self.strength(run, out);
            }
            return false;
        }
        if run.bind.team.paused(now_ms) {
            return true;
        }
        if !players.is_empty() {
            self.strength(run, out);
            let leaders: Vec<u64> = run.bind.followers.values().filter_map(|f| f.leader).collect();
            for guid in leaders {
                run.bind.team.acted(guid, now_ms);
            }
            run.bind.team.count_time(elapsed, now_ms);
        }
        false
    }

    /// Whether this battle grows with its players' levels, and how much harder it hits `self`.
    pub(in crate::encounter) fn grown_damage(&self, damage: u32) -> u32 {
        let Some(run) = self.fight_run().filter(|run| run.def.rules.grow_with_level) else { return damage };
        let more = self.scale.health_factor(self.job_level) / self.scale.health_factor(run.def.level());
        (damage as f32 * more.max(1.0)).round() as u32
    }

    /// This member's level counts from now on; the next step of the run fits the enemies to it.
    pub(super) fn tell_level(&self, run: &mut Run) {
        if run.def.rules.grow_with_level {
            run.bind.team.levels.insert(self.my_guid(), self.job_level);
        }
    }

    /// Enemy health and damage for the players in the run now. What an enemy has lost so far
    /// stays lost in proportion, so nobody gains by leaving or joining in the middle.
    fn strength(&mut self, run: &mut Run, out: &mut EncounterOutcome) {
        if self.in_rehearsal() {
            return;
        }
        let size = self.arena.party.clamp(1, MAX_MEMBERS) as u8;
        let own = run.def.level();
        let level = if run.def.rules.grow_with_level {
            run.bind.team.levels.values().copied().max().unwrap_or(own).max(own)
        } else {
            own
        };
        let fits = self.run.row.is_some() || size == 1 && level == own;
        if fits && (size == run.group || run.team().is_none()) && run.bind.team.level.max(own) == level {
            return;
        }
        let Some(id) = self.state.active.as_ref().map(|a| a.encounter_id) else { return };
        run.bind.team.level = level;
        let grown = self.scale.tier_factor(level) / self.scale.tier_factor(own);
        // A battle that is no team dungeon keeps its own rule for the number of players.
        let (health, damage) = match run.team().cloned() {
            Some(team) => {
                run.group = size;
                (team.health_per_player, team.damage_per_player)
            }
            None => (0, 0),
        };
        let old: Vec<u32> = self.dungeon().map_or_else(Vec::new, |d| d.enemies.iter().map(|a| a.max_health).collect());
        let Some(base) = self.content.dungeons.iter().find(|d| d.id == id) else { return };
        let mut row = base.clone();
        let more = |number: u32, percent: u32| {
            let more = u64::from(number) * u64::from(100 + percent * u32::from(size - 1)) / 100;
            more.min(i32::MAX as u64) as u32 // the client reads a signed number
        };
        for actor in &mut row.enemies {
            actor.max_health = more((actor.max_health as f32 * grown).round() as u32, health);
            actor.damage = more(actor.damage, damage);
        }
        if let Some(active) = self.state.active.as_mut() {
            for ((state, actor), old) in active.enemies.iter_mut().zip(&row.enemies).zip(old) {
                if state.health == 0 {
                    continue;
                }
                let part = u64::from(state.health) * u64::from(actor.max_health);
                state.health = part.div_ceil(u64::from(old.max(1))).min(u64::from(actor.max_health)) as u32;
                if !state.dormant {
                    out.replies.extend(enemy_health(state.guid, state.health, actor.max_health));
                }
            }
        }
        self.run.row = Some(Arc::new(row));
        out.changed = true;
    }

    /// Who stands on the places that must be held together. Every place counts once, whoever and
    /// however many stand on it.
    pub(super) fn holds(
        &mut self,
        run: &mut Run,
        players: &[[f32; 3]],
        now_ms: u64,
        out: &mut EncounterOutcome,
    ) {
        let def = run.def.clone();
        for (name, hold) in &def.holds {
            let Some(points) = def.points.get(&hold.points) else { continue };
            let taken: Vec<[f32; 3]> = points.iter().copied()
                .filter(|point| players.iter().any(|p| bind::near(*p, *point, hold.radius)))
                .collect();
            let need = run.hold_need(hold);
            let state = run.bind.team.holding.entry(name.clone()).or_default();
            let enough = state.held >= state.need && state.since.is_some();
            state.held = taken.len() as u32;
            state.need = need;
            if let Some(effect) = hold.effect.filter(|_| now_ms >= state.pulse) {
                state.pulse = now_ms + 1_000;
                for &at in &taken {
                    out.replies.push(composite_effect(def.guid(None), effect, at));
                }
            }
            let signal = if state.held < state.need {
                state.since = None;
                enough.then(|| format!("released:{name}"))
            } else {
                let since = *state.since.get_or_insert(now_ms);
                (now_ms.saturating_sub(since) >= hold.ms).then(|| {
                    state.since = Some(now_ms);
                    format!("held:{name}")
                })
            };
            let mut holders: Vec<u64> = self.arena.pace.party.iter()
                .filter(|(_, at)| taken.iter().any(|point| bind::near(*at, *point, hold.radius)))
                .map(|(guid, _)| *guid)
                .collect();
            // Nobody waits for these places any more, or not yet: who stands there does nothing for the team.
            if !run.wants_hold(name) {
                holders.clear();
            } else if !taken.is_empty() && self.arena.acting.is_none() {
                run.bind.team.acted(self.solo_guid(), now_ms);
            }
            for guid in holders {
                run.bind.team.acted(guid, now_ms);
            }
            if let Some(name) = signal {
                self.feed(run, &Signal::Named(name), now_ms, out);
            }
        }
    }

    /// After the run settled: a goal with a checkpoint is done, so the next try begins behind it
    /// and everybody who lay down may stand up.
    pub(super) fn team_checkpoint(&mut self, run: &mut Run) {
        if run.team().is_none() || run.ended.is_some() || run.bind.team.failed {
            return;
        }
        let done = |i: &usize| run.goals[*i].state == GoalState::Done;
        let last = (run.bind.team.reached..run.goals.len())
            .filter(done)
            .filter_map(|i| Some((i, run.def.objectives[i].checkpoint?)))
            .next_back();
        let (Some((i, at)), Some(active)) = (last, self.state.active.as_ref()) else { return };
        let room = RoomStart { saved: run.save(), enemies: active.enemies.clone(), at };
        let team = &mut run.bind.team;
        team.fallen.clear();
        (team.reached, team.falls, team.room) = (i + 1, 0, Some(Arc::new(room)));
    }

    /// Whether this player took enough part to have a share in the win.
    pub(super) fn team_earned(&self, run: &Run) -> bool {
        run.team().is_none_or(|team| run.bind.team.earned(self.my_guid(), team.least_share))
    }

    /// What this win pays. Counted into the day's clears.
    pub(in crate::encounter) fn team_pay(&mut self) -> Pay {
        let Some(run) = self.fight_run() else { return Pay::Full };
        let (fight, share) = (run.fight, self.team_share(run));
        if run.team().is_some() && !self.in_rehearsal() && share != Pay::Nothing {
            let clears = self.todays(fight);
            clears.count = clears.count.saturating_add(1);
        }
        share
    }

    /// What this player would be paid now: nothing without a part in the fighting, less after the
    /// day's full clears.
    fn team_share(&self, run: &Run) -> Pay {
        let Some(team) = run.team().filter(|_| !self.in_rehearsal()) else { return Pay::Full };
        if !self.team_earned(run) {
            return Pay::Nothing;
        }
        let clears = self.state.team_clears.get(&run.fight).filter(|clears| clears.day == today());
        if clears.map_or(0, |clears| clears.count) >= team.full_rewards_per_day {
            Pay::Part(team.repeat_percent)
        } else {
            Pay::Full
        }
    }

    fn todays(&mut self, fight: u32) -> &mut Clears {
        let clears = self.state.team_clears.entry(fight).or_default();
        let day = today();
        if clears.day != day {
            *clears = Clears { day, ..Default::default() };
        }
        clears
    }

    /// The same for one thing besides the win, which this player may have had already today.
    fn share_of(&self, run: &Run, what: &str) -> Pay {
        let share = self.team_share(run);
        let (Pay::Full, Some(team)) = (share, run.team().filter(|_| !self.in_rehearsal())) else { return share };
        let clears = self.state.team_clears.get(&run.fight).filter(|clears| clears.day == today());
        let had = clears.is_some_and(|clears| match clears.taken.get(what) {
            Some(times) => *times >= team.full_rewards_per_day,
            None => clears.taken.len() >= MOST_TAKEN,
        });
        if had { Pay::Part(team.repeat_percent) } else { share }
    }

    fn took(&mut self, run: &Run, what: String) {
        if run.team().is_some() && !self.in_rehearsal() {
            *self.todays(run.fight).taken.entry(what).or_default() += 1;
        }
    }

    /// Whether a chest gives this player nothing because they did too little.
    pub(super) fn did_too_little(&self) -> bool {
        self.fight_run().is_some_and(|run| self.team_share(run) == Pay::Nothing)
    }

    /// What this player gets for `what`, now and in no later try. Always in full in every other battle.
    pub(super) fn pay_once(&mut self, run: &mut Run, what: Paid) -> Pay {
        let name = match what {
            Paid::Chest(guid) => format!("chest:{guid}"),
            Paid::Bonus(goal, _) => format!("bonus:{goal}"),
        };
        let share = self.share_of(run, &name);
        if run.team().is_none() || share == Pay::Nothing {
            return share;
        }
        if !run.bind.team.paid.insert(what) {
            return Pay::Nothing;
        }
        self.took(run, name);
        share
    }

    /// The script lays `table` on the ground at `at`: for everybody in a team dungeon. `false`: no such dungeon.
    pub(super) fn gift(&self, run: &mut Run, table: &str, place: &str, at: [f32; 3], now_ms: u64) -> bool {
        if run.team().is_none() {
            return false;
        }
        let pays = run.pays_drop(run.def.guid(None), &format!("{table}@{place}"));
        Arc::make_mut(&mut run.bind.team.gifts).push(Gift { table: table.into(), at, now_ms, pays });
        true
    }

    /// This member's own share of what lies there since they last looked.
    fn take_gifts(&mut self, run: &mut Run, now_ms: u64, out: &mut EncounterOutcome) {
        let gifts = run.bind.team.gifts.clone();
        let seen = std::mem::replace(&mut self.fight_state.seen.gifts, gifts.len());
        // Who comes in later finds only what is still fresh.
        let me = self.my_guid();
        let fresh = |gift: &Gift| now_ms.saturating_sub(gift.now_ms) < FIGHT_MS;
        for (at, gift) in gifts.iter().enumerate().skip(seen).filter(|(_, gift)| fresh(gift)) {
            let first = run.bind.team.given.insert((me, at));
            let pays = first && gift.pays.as_ref().is_some_and(|name| self.full_today(run, name, out));
            let kill = (run.def.guid(None), gift.now_ms);
            self.drop_power_ups(&gift.table, kill, gift.at, now_ms, 1, pays, out);
        }
    }

    /// Whether a scripted drop of `table` by `source` may hold coins and bags for this player.
    pub(in crate::encounter) fn drop_pays(&mut self, run: &mut Run, source: u64, table: &str, out: &mut EncounterOutcome) -> bool {
        run.team().is_none()
            || self.team_share(run) == Pay::Full
                && run.pays_drop(source, table).is_some_and(|name| self.full_today(run, &name, out))
    }

    fn full_today(&mut self, run: &Run, name: &str, out: &mut EncounterOutcome) -> bool {
        let full = self.share_of(run, name) == Pay::Full;
        if full {
            self.took(run, name.into());
            out.changed = true;
        }
        full
    }

    /// An enemy drops its coins once, however often its room starts again.
    pub(in crate::encounter) fn first_loot(&mut self, guid: u64) -> bool {
        match self.run.run.as_mut().filter(|run| run.team().is_some()) {
            Some(run) => {
                let team = &mut run.bind.team;
                let first = team.looted.insert(guid);
                if !first {
                    team.again.insert(guid);
                }
                first
            }
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_push_is_no_step_of_the_player() {
        let mut seen = super::super::Seen::default();
        let north = [0., 0., 1.];
        assert!(!seen.moves([0.; 3], north, 1_000), "the first look");
        assert!(seen.moves([1., 0., 0.], north, 1_100));
        seen.pushed_until = 4_000;
        assert!(!seen.moves([4., 0., 0.], north, 1_500), "they fly");
        assert!(!seen.moves([4., 0., 0.], north, 4_500), "and lie where they landed");
        assert!(seen.moves([5., 0., 0.], north, 4_600));
    }
}
