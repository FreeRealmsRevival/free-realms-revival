//! Duels on the shared gateway: "Duel" on a player's click wheel asks the other player with the
//! client's own window; their yes or no comes back here. The packets, the table of questions and
//! their times are `osfr_tools::duel`.
//!
//! Who can't be asked is never told why: a mark on the other account, an ignored player and a
//! busy one all give the same line. (R) The client's own "Block Duel Request" answers no, so that
//! looks like any other no.
use super::*;
use osfr_tools::duel::{self, Duels, Tuning, text};
use osfr_tools::encounter::EncounterPhase;
use osfr_tools::gameplay::NoDuel;
use osfr_tools::server_rules::DuelRule;

#[derive(Clone, Debug, Default)]
pub(super) struct World {
    pub(super) questions: Duels,
    /// The wheel choice of this message, as (challenger, challenged), for `run`.
    pub(super) wanted: Option<(u64, u64)>,
    running: Vec<Running>,
    /// (R) Hero wins of the local day `won_on`, as (winner's account, loser's account). In memory
    /// only: a restart starts anew. It can't tell a second account of the same person.
    won: BTreeSet<(u64, u64)>,
    won_on: i64,
}

impl World {
    /// Whether this account has no hero win of that day over the other one yet.
    fn first_win_on(&mut self, day: i64, pair: (u64, u64)) -> bool {
        if std::mem::replace(&mut self.won_on, day) != day {
            self.won.clear();
        }
        !self.won.contains(&pair)
    }
}

/// Two players in one arena. Index 0 is the challenger.
#[derive(Clone, Debug)]
struct Running {
    players: [u64; 2],
    names: [String; 2],
    stage: Stage,
    /// Hits on each player since the last tick. Both sides are counted at the same moment, so two
    /// players can knock each other out.
    pending: [u32; 2],
    /// Stuns, poisons and curses on each player since the last tick: status and duration.
    sent: [Vec<(String, u32)>; 2],
    /// Who was hit yet. Before anybody was, leaving is no defeat.
    was_hit: [bool; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Loading { until: u64 },
    Countdown { until: u64 },
    Fighting { until: u64 },
    Over,
}

/// No content or a host who turned duels off: no entry on the wheel, and nothing to ask.
pub(super) fn load(options: &Options) -> io::Result<World> {
    let Some(dir) = options.content.as_deref().filter(|_| options.rules.duels != DuelRule::Off) else {
        return Ok(World::default());
    };
    let Some(mut tuning) = Tuning::load(&osfr_tools::content::npc_content(dir))? else {
        event(json!({"event":"duels_unavailable","reason":"no duels.json in the content folder"}));
        return Ok(World::default());
    };
    tuning.arena.even_health = options.rules.duels == DuelRule::Even;
    Ok(World { questions: Duels::new(tuning), ..World::default() })
}

/// What one message left for `run`, read before its commit.
pub(super) struct Staged {
    answers: Vec<(u64, bool)>,
}

impl Staged {
    pub(super) fn new(outcome: &GatewayOutcome) -> Self {
        Self { answers: outcome.applications.iter().filter_map(|inner| duel::decode_answer(inner)).collect() }
    }
}

const NOT_NOW: &str = "This player can't duel right now.";
const YOU_NOT_NOW: &str = "You can't duel right now.";

/// Run after a committed message.
pub(super) fn run(
    me: &mut Session,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut osfr_tools::world::World,
    now_ms: u64,
    staged: Staged,
) {
    // Looked at first: `take` would copy a shared `World` on every message.
    if world.duels.wanted.is_some()
        && let Some((challenger, challenged)) = world.duels.wanted.take()
        && challenger == me.character_guid
        && let Err(line) = ask(me, challenged, sessions, world, now_ms)
    {
        say(me, &line);
    }
    for (challenger, yes) in staged.answers {
        answer(me, challenger, yes, sessions, world, membership, now_ms);
    }
}

fn say(session: &mut Session, inner: &[u8]) {
    // A full queue ends that session by its own rules, never this one.
    let _ = session.queue_shared_message(&wrap_application(inner));
}

/// Whether these two may be in a duel now; the line is for the challenger.
fn refusal(
    me: &Session,
    other: &Session,
    world: &SharedWorld,
) -> Result<(), Vec<u8>> {
    let not_now = || osfr_tools::chat::system(NOT_NOW);
    match me.gateway.can_duel() {
        _ if me.chat_permissions.is_underage() => return Err(osfr_tools::chat::system(YOU_NOT_NOW)),
        Err(NoDuel::NoCombatJob) => return Err(text::line(text::NO_COMBAT_JOB)),
        Err(NoDuel::Busy) => return Err(osfr_tools::chat::system(YOU_NOT_NOW)),
        Ok(()) => {}
    }
    if other.chat_permissions.is_underage()
        || world.social.ignores_either(me.character_guid, other.character_guid)
        || other.account_guid == me.account_guid
    {
        return Err(not_now());
    }
    let here = |session: &Session| world.players.get(session.id).map(|player| player.zone);
    if here(me).is_none() || here(me) != here(other) {
        return Err(not_now());
    }
    match other.gateway.can_duel() {
        Err(NoDuel::NoCombatJob) => Err(text::line(text::OTHER_HAS_NO_COMBAT_JOB)),
        Err(NoDuel::Busy) => Err(not_now()),
        Ok(()) => Ok(()),
    }
}

/// Ask `challenged`; the error is the line for the challenger.
fn ask(
    me: &mut Session,
    challenged: u64,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    now_ms: u64,
) -> Result<(), Vec<u8>> {
    let not_now = || osfr_tools::chat::system(NOT_NOW);
    let guid = me.character_guid;
    let other = encounter_invites::session_of(world, sessions, challenged).ok_or_else(not_now)?;
    refusal(me, other, world)?;
    // The client looks the challenger up among the players on its screen.
    if !world.players.knows_character(other.id, guid) {
        return Err(not_now());
    }
    if world.duels.questions.paused(guid, challenged, now_ms) {
        return Err(text::line(text::ASKED_TOO_SOON));
    }
    if world.duels.questions.busy(guid) {
        return Err(osfr_tools::chat::system(YOU_NOT_NOW));
    }
    if !world.duels.questions.ask(guid, challenged, now_ms) {
        return Err(not_now());
    }
    say(other, &duel::encode_question(guid, challenged));
    if let Some(identity) = world.identities.get(&challenged) {
        let line = format!("You challenged {} to a duel.", identity.name.display());
        say(me, &osfr_tools::chat::system(&line));
    }
    Ok(())
}

/// The one who answers is this session; the packet only names whose question it was.
fn answer(
    me: &mut Session,
    challenger: u64,
    yes: bool,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut osfr_tools::world::World,
    now_ms: u64,
) {
    if !world.duels.questions.answer(me.character_guid, challenger, yes, now_ms) {
        return;
    }
    let Some(other) = encounter_invites::session_of(world, sessions, challenger) else {
        return;
    };
    if !yes {
        say(other, &duel::encode_answer(challenger, false));
        return;
    }
    if let Err(line) = refusal(other, me, world) {
        say(other, &line);
        say(me, &osfr_tools::chat::system(NOT_NOW));
        return;
    }
    if let Err(error) = start(me, challenger, sessions, world, membership, now_ms) {
        event(json!({"event":"duel_not_started","reason":error.to_string()}));
        let line = osfr_tools::chat::system("The duel can't start right now.");
        say(me, &line);
        if let Some(other) = encounter_invites::session_of(world, sessions, challenger) {
            say(other, &line);
        }
    }
}

fn name_of(world: &SharedWorld, guid: u64) -> String {
    world.identities.get(&guid).map(|identity| identity.name.display()).unwrap_or_default()
}

fn missing(what: &'static str) -> io::Error {
    io::Error::other(what)
}

/// Take both players into one new instance of the arena, each with their own run there.
fn start(
    me: &mut Session,
    challenger: u64,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut osfr_tools::world::World,
    now_ms: u64,
) -> io::Result<()> {
    let tuning = world.duels.questions.tuning.clone().ok_or_else(|| missing("duels are off"))?;
    let players = [challenger, me.character_guid];
    let names = players.map(|guid| name_of(world, guid));
    let key = (world.active_sessions.get(&challenger).and_then(|id| world.session_keys.get(id)).copied())
        .ok_or_else(|| missing("no session"))?;
    let mut other = sessions.remove(&key).ok_or_else(|| missing("no session"))?;
    let result = (|| {
        let foes = [
            me.gateway.duelist(names[1].clone()).ok_or_else(|| missing("no gameplay"))?,
            other.gateway.duelist(names[0].clone()).ok_or_else(|| missing("no gameplay"))?,
        ];
        let arena = &tuning.arena;
        // Both are staged before either is moved, so a refusal leaves both where they are.
        let mut staged = [other.gateway.clone(), me.gateway.clone()];
        let mut scene = staged[1].clone();
        scene.stage_duel(arena, 1, foes[1].clone(), 1, now_ms)?;
        membership.register_runtime_zone(scene.runtime_zone()?).map_err(io::Error::other)?;
        let kind = osfr_tools::world::InstanceKind::Encounter { encounter_id: arena.encounter_id as i32 };
        let run = membership.create_child_instance(0, arena.zone.zone_id, kind, now_ms).map_err(io::Error::other)?;
        let [a, b] = foes;
        let outcomes = [
            staged[0].stage_duel(arena, 0, a, run, now_ms)?,
            staged[1].stage_duel(arena, 1, b, run, now_ms)?,
        ];
        world.duels.running.push(Running {
            players,
            names,
            stage: Stage::Loading { until: now_ms.saturating_add(tuning.load_ms) },
            pending: [0; 2],
            sent: Default::default(),
            was_hit: [false; 2],
        });
        let [first, second] = staged;
        let [out_first, out_second] = outcomes;
        // One who can't be moved is found missing by `tick`, which calls the duel off.
        commit(&mut other, first, out_first, sessions, world, membership, now_ms);
        commit(me, second, out_second, sessions, world, membership, now_ms);
        Ok(())
    })();
    sessions.insert(key, other);
    result
}

fn commit(
    session: &mut Session,
    staged: Box<Gateway>,
    outcome: GatewayOutcome,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut osfr_tools::world::World,
    now_ms: u64,
) {
    let previous = session.gateway.state().clone();
    if let Err(error) = session.commit_outcome(staged, previous, outcome, world, membership, sessions, now_ms) {
        session.fail_unsaved(error);
    }
}

/// One staged step of a duelist: the other one's health and place go in before it, and what the
/// step took from them comes out after it.
pub(super) struct Held {
    foe: Option<(u64, u32)>,
    hit: u32,
    sent: Vec<(String, u32)>,
    shown: Vec<Vec<u8>>,
}

impl Held {
    pub(super) fn enter(gateway: &mut Gateway, sessions: &mut SessionMap, world: &SharedWorld) -> Self {
        let mut held = Self { foe: None, hit: 0, sent: Vec::new(), shown: Vec::new() };
        let Some(guid) = gateway.duel_foe() else { return held };
        let me = gateway.state().guid;
        let Some((duel, i)) = world.duels.of(guid).filter(|(duel, i)| duel.players[1 - i] == me) else {
            return held;
        };
        let Some(session) = encounter_invites::session_of(world, sessions, guid) else { return held };
        let Some(mut foe) = session.gateway.duelist(duel.names[i].clone()).filter(|_| session.gateway.duel_foe() == Some(me))
        else {
            return held;
        };
        foe.health = foe.health.saturating_sub(duel.pending[i]);
        held.foe = Some((guid, foe.health));
        gateway.update_duel_foe(foe);
        held
    }

    pub(super) fn leave(&mut self, gateway: &mut Gateway, outcome: &GatewayOutcome) {
        let Some((_, before)) = self.foe else { return };
        self.hit = before.saturating_sub(gateway.duel_foe_health().unwrap_or(before));
        self.sent = gateway.take_sent_to_duel_foe();
        self.shown = (outcome.replies.iter())
            .filter(|reply| reply.get(7..).is_some_and(|inner| shown_to_foe(inner)))
            .cloned()
            .collect();
    }

    /// After the commit: keep the hit for `tick`, and show the other player what they saw coming.
    pub(super) fn publish(self, sessions: &mut SessionMap, world: &mut SharedWorld) {
        let Some((guid, _)) = self.foe else { return };
        if let Some((duel, i)) = world.duels.of_mut(guid) {
            duel.pending[i] = duel.pending[i].saturating_add(self.hit);
            duel.sent[i].extend(self.sent);
            duel.sent[i].truncate(16);
        }
        if let Some(session) = encounter_invites::session_of(world, sessions, guid) {
            for reply in &self.shown {
                let _ = session.queue_shared_message(reply);
            }
        }
    }
}

/// The attacker's swings, effects and hits, which name both players by their guids. The health
/// lines stay with the attacker: the other player's own health comes from their own engine.
fn shown_to_foe(inner: &[u8]) -> bool {
    matches!(inner, [32, 0, 7, 0, ..] | [35, 0, 8 | 16 | 20 | 41 | 42, 0, ..])
}

impl World {
    fn of(&self, guid: u64) -> Option<(&Running, usize)> {
        self.running.iter().find_map(|duel| Some((duel, duel.players.iter().position(|player| *player == guid)?)))
    }

    fn of_mut(&mut self, guid: u64) -> Option<(&mut Running, usize)> {
        self.running.iter_mut().find_map(|duel| {
            let i = duel.players.iter().position(|player| *player == guid)?;
            Some((duel, i))
        })
    }
}

/// A step the server takes for one duelist, saved and shown like any other. `false`: it did not
/// go through, and nothing changed.
fn step(
    server: &mut Server,
    guid: u64,
    work: impl FnOnce(&mut Gateway) -> io::Result<osfr_tools::gameplay::Outcome>,
) -> bool {
    let Some(session) = encounter_invites::session_of(&server.world, &mut server.sessions, guid) else {
        return false;
    };
    let mut gateway = session.gateway.clone();
    let done = work(&mut gateway).and_then(|out| {
        if out.changed {
            save(&session.state_path, &gateway.snapshot())?;
        }
        Ok(out)
    });
    match done {
        Ok(out) => {
            session.gateway = gateway;
            for reply in &out.replies {
                say(session, reply);
            }
            let foe = session.gateway.duel_foe();
            if let Some(other) = foe.and_then(|foe| encounter_invites::session_of(&server.world, &mut server.sessions, foe)) {
                for reply in out.replies.iter().filter(|reply| shown_to_foe(reply)) {
                    say(other, reply);
                }
            }
            true
        }
        Err(error) => {
            event(json!({"event":"duel_step_refused","reason":error.to_string()}));
            false
        }
    }
}

/// HeroRealms Month's share of a counted win: a step of its own, so that a refusal takes nothing
/// from the win itself, and only credit that was given uses the day up.
fn count_hero_win(server: &mut Server, winner: u64, loser: u64) {
    let mut of = |guid| {
        let session = encounter_invites::session_of(&server.world, &mut server.sessions, guid)?;
        Some((session.account_guid, session.gateway.hero_day()))
    };
    let (Some((account, Some(day))), Some((other, _))) = (of(winner), of(loser)) else {
        return;
    };
    let pair = (account, other);
    let first = server.world.duels.first_win_on(day, pair);
    if step(server, winner, |gateway| gateway.count_hero_win(first)) {
        server.world.duels.won.insert(pair);
    }
}

/// What a duelist is doing: `None` when they are not in this duel any more.
fn phase(server: &mut Server, duel: &Running, i: usize) -> Option<EncounterPhase> {
    let there = server.membership.player_location(duel.players[i]).is_some_and(|at| at.ready);
    let session = encounter_invites::session_of(&server.world, &mut server.sessions, duel.players[i])?;
    if session.gateway.duel_foe() != Some(duel.players[1 - i]) {
        return None;
    }
    let phase = session.gateway.run_phase()?;
    let loaded = there && session.gateway.is_world_loaded();
    Some(if loaded { phase } else { EncounterPhase::Loading })
}

fn share_of_health(server: &mut Server, guid: u64) -> f64 {
    let session = encounter_invites::session_of(&server.world, &mut server.sessions, guid);
    session.and_then(|session| session.gateway.duelist(String::new()))
        .map_or(0.0, |player| f64::from(player.health) / f64::from(player.max_health))
}

fn tell_both(server: &mut Server, duel: &Running, inner: &[u8]) {
    for guid in duel.players {
        if let Some(session) = encounter_invites::session_of(&server.world, &mut server.sessions, guid) {
            say(session, inner);
        }
    }
}

/// Move one duel on by a tick. `false`: it is over and both have left.
fn advance(server: &mut Server, tuning: &Tuning, duel: &mut Running, now_ms: u64) -> bool {
    use EncounterPhase::{Fighting, Loading, Lost};
    let phases = [phase(server, duel, 0), phase(server, duel, 1)];
    let gone = phases.iter().position(Option::is_none);
    if duel.stage == Stage::Over {
        return phases.iter().any(Option::is_some);
    }
    if let Some(i) = gone {
        let stays = 1 - i;
        if phases[stays].is_some() {
            let name = &duel.names[i];
            let (line, fought) = if duel.was_hit.contains(&true) {
                (format!("{name} left the duel."), true)
            } else {
                (format!("{name} left before the first hit, so there is no duel."), false)
            };
            if let Some(session) = encounter_invites::session_of(&server.world, &mut server.sessions, duel.players[stays]) {
                say(session, &osfr_tools::chat::system(&line));
            }
            step(server, duel.players[stays], |gateway| gateway.duel_step(|engine| {
                if fought {
                    return engine.finish_duel(true, now_ms);
                }
                engine.call_off_duel();
                Default::default()
            }));
        }
        duel.stage = Stage::Over;
        return true;
    }
    match duel.stage {
        Stage::Loading { until } => {
            if phases.iter().all(|phase| *phase == Some(Fighting)) {
                duel.stage = Stage::Countdown { until: now_ms.saturating_add(tuning.countdown_ms) };
                tell_both(server, duel, &osfr_tools::chat::broadcast("Get ready!"));
            } else if now_ms >= until {
                for guid in duel.players {
                    step(server, guid, |gateway| gateway.duel_step(|engine| {
                        engine.call_off_duel();
                        Default::default()
                    }));
                }
                tell_both(server, duel, &osfr_tools::chat::system("The arena took too long to load, so there is no duel."));
                duel.stage = Stage::Over;
            }
        }
        Stage::Countdown { until } if now_ms >= until => {
            for guid in duel.players {
                step(server, guid, |gateway| gateway.duel_step(|engine| engine.duel_go(now_ms)));
            }
            tell_both(server, duel, &text::line_green(text::DUEL));
            duel.stage = Stage::Fighting { until: now_ms.saturating_add(tuning.limit_ms) };
        }
        Stage::Countdown { .. } => {}
        Stage::Fighting { until } => {
            for i in 0..2 {
                for (id, ms) in std::mem::take(&mut duel.sent[i]) {
                    step(server, duel.players[i], |gateway| {
                        gateway.duel_step(|engine| engine.suffer_in_duel(&id, ms, now_ms))
                    });
                }
                let hit = std::mem::take(&mut duel.pending[i]);
                if hit > 0 && step(server, duel.players[i], |gateway| gateway.receive_arena_damage(hit, now_ms)) {
                    duel.was_hit[i] = true;
                }
            }
            let down = [0, 1].map(|i| phase(server, duel, i) == Some(Lost));
            let knocked_out = down.contains(&true);
            let mut winner = match down {
                [true, false] => Some(Some(1)),
                [false, true] => Some(Some(0)),
                [true, true] => Some(None),
                [false, false] => None,
            };
            if winner.is_none() && now_ms >= until {
                let [a, b] = duel.players.map(|guid| share_of_health(server, guid));
                winner = Some(if a > b { Some(0) } else if b > a { Some(1) } else { None });
                tell_both(server, duel, &osfr_tools::chat::system("Time is up."));
            }
            if let Some(winner) = winner {
                for i in 0..2 {
                    if phase(server, duel, i) == Some(Fighting) || phase(server, duel, i) == Some(Loading) {
                        step(server, duel.players[i], |gateway| {
                            gateway.duel_step(|engine| engine.finish_duel(winner == Some(i), now_ms))
                        });
                    }
                }
                // (R) Only a fight counts for the achievement: both were hit and one went down. A
                // win because the other one left, or because time ran out, could be handed out.
                if let Some(i) = winner.filter(|_| knocked_out && duel.was_hit == [true; 2]) {
                    step(server, duel.players[i], Gateway::count_duel_win);
                    count_hero_win(server, duel.players[i], duel.players[1 - i]);
                }
                let line = match winner {
                    Some(i) => format!("{} won the duel.", duel.names[i]),
                    None => "The duel is a draw.".to_owned(),
                };
                tell_both(server, duel, &osfr_tools::chat::system(&line));
                duel.stage = Stage::Over;
            }
        }
        Stage::Over => {}
    }
    true
}

/// Questions nobody answered, and those of players who left, moved on or ignore each other now.
pub(super) fn tick(server: &mut Server, now_ms: u64) {
    if let Some(tuning) = server.world.duels.questions.tuning.clone() {
        let mut running = std::mem::take(&mut server.world.duels.running);
        running.retain_mut(|duel| advance(server, &tuning, duel, now_ms));
        server.world.duels.running = running;
    }
    let Server { world, sessions, .. } = server;
    for (challenger, _) in world.duels.questions.expire(now_ms) {
        if let Some(session) = encounter_invites::session_of(world, sessions, challenger) {
            say(session, &text::line(text::NO_ANSWER));
        }
    }
    let mut questions = std::mem::take(&mut world.duels.questions);
    questions.retain(now_ms, |challenger, challenged| {
        let zone = |guid: u64| world.players.get(*world.active_sessions.get(&guid)?).map(|player| player.zone);
        let together = zone(challenger).is_some() && zone(challenger) == zone(challenged);
        together && !world.social.ignores_either(challenger, challenged)
    });
    world.duels.questions = questions;
}
