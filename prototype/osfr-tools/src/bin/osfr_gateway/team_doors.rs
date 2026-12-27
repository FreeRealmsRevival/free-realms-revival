//! Who still belongs into a team dungeon: a member whose connection was lost gets the battle
//! prompt again as soon as they stand in the world, also when everybody lost it and the dungeon
//! waits (`SharedArena::keep`); and a member of the party who presses Go while the others are
//! inside is asked in instead of opening a second run. The answer comes back through
//! `encounter_invites`, with all of its checks.
use super::*;

const OPEN_WORLD_ZONE: u32 = 0;

/// A player alone in a team dungeon gets the shared run that a second member would open: only that
/// one can wait for who lost the connection.
fn share_lone_runs(server: &mut Server) {
    let mut lone = Vec::new();
    for session in server.sessions.values() {
        let guid = session.character_guid;
        if let Some((_, run, _)) = session.gateway.team_run()
            && session.gateway.is_world_loaded()
            && server.membership.arena(run).is_none()
            && server.membership.player_location(guid).is_some_and(|at| at.ready && at.instance_id == run)
            && let Some(arena) = session.gateway.open_arena()
        {
            lone.push((run, arena));
        }
    }
    for (run, arena) in lone {
        server.membership.install_arena(run, arena);
    }
}

/// (R) So often a player is asked back into a run, when they give no answer.
const MOST_ASKED: u8 = 3;

/// Who let the invitation back run out is asked again; who answered it is not (`encounter_invites`).
fn forget_unanswered(server: &mut Server, now_ms: u64) {
    for instance in server.membership.arena_instances() {
        let Some(asked) = server.membership.arena(instance).map(|arena| &arena.back).filter(|back| !back.is_empty()) else {
            continue;
        };
        let mut missed: Vec<u64> = asked.iter().copied().collect();
        missed.retain(|&guid| {
            let row = server.membership.invites_mut().live(guid, now_ms);
            !row.is_some_and(|row| row.run == instance)
        });
        if missed.is_empty() {
            continue;
        }
        let Some(mut arena) = server.membership.arena(instance).cloned() else { continue };
        for guid in missed {
            arena.back.remove(&guid);
            let times = arena.missed.entry(guid).or_default();
            *times += 1;
            if *times < MOST_ASKED {
                arena.away.insert(guid);
            }
        }
        server.membership.install_arena(instance, arena);
    }
}

/// Once per server tick, after the arenas.
pub(super) fn tick(server: &mut Server, now_ms: u64) {
    share_lone_runs(server);
    forget_unanswered(server, now_ms);
    // The live run of each group that is inside a team dungeon, and a member who is in it.
    let mut runs: BTreeMap<u32, (u64, (u32, i32, i32))> = BTreeMap::new();
    for session in server.sessions.values() {
        if let Some(group) = server.world.social.group_of(session.character_guid)
            && let Some(run) = session.gateway.team_run()
        {
            runs.entry(group).or_insert((session.character_guid, run));
        }
    }
    // The run each lost member was in, and somebody of that run for the prompt to name.
    let mut lost: BTreeMap<u64, (u64, (u32, i32, i32))> = BTreeMap::new();
    for instance in server.membership.arena_instances() {
        let Some(arena) = server.membership.arena(instance) else { continue };
        for &guid in &arena.away {
            let mates: Vec<u64> = (arena.members.iter().chain(&arena.away).chain(&arena.back))
                .copied().filter(|mate| *mate != guid).collect();
            let host = mates.iter().copied().find(|mate| !server.world.social.ignores_either(*mate, guid));
            // Alone in there, the player is asked in their own name; among people who are all blocked, not at all.
            if let Some(host) = host.or(mates.is_empty().then_some(guid)) {
                lost.insert(guid, (host, arena.row));
            }
        }
    }
    let mut asked = Vec::new();
    for (key, session) in &mut server.sessions {
        let guid = session.character_guid;
        let inside = |run: i32| {
            server.membership.player_location(guid).is_some_and(|at| at.instance_id == run)
        };
        let group = server.world.social.group_of(guid).and_then(|group| runs.get(&group));
        let run = group.filter(|(_, (_, run, _))| !inside(*run)).copied();
        let encounter = run.map(|(_, (encounter, _, _))| encounter);
        if session.gateway.group_inside() != encounter
            && let Some(game) = session.gateway.gameplay_mut()
        {
            game.set_group_inside(encounter);
        }
        let wanted = lost.get(&guid).copied();
        if let Some((host, run)) = wanted.or(run.filter(|_| session.gateway.asks_in())) {
            asked.push((*key, host, run, wanted.is_some()));
        }
    }
    for (key, host, at, lost) in asked {
        let Some(session) = server.sessions.get_mut(&key) else { continue };
        let guid = session.character_guid;
        if session.gateway.state().zone_id != OPEN_WORLD_ZONE
            || server.world.social.ignores_either(host, guid)
            || !session.gateway.can_join_group_battle(at.0)
        {
            continue;
        }
        if let Some(game) = session.gateway.gameplay_mut() {
            game.asked_in();
        }
        let most = server.world.max_sessions;
        if encounter_invites::prompt(session, &mut server.membership, most, host, at, now_ms)
            && lost
            && let Some(mut arena) = server.membership.arena(at.1).cloned()
        {
            arena.away.remove(&guid);
            arena.back.insert(guid);
            server.membership.install_arena(at.1, arena);
        }
    }
}
