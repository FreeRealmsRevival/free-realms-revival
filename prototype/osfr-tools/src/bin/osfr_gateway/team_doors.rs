//! Who still belongs into a team dungeon: a member whose connection was lost gets the battle
//! prompt again as soon as they stand in the world, also when everybody lost it and the dungeon
//! waits (`SharedArena::keep`); and a member of the party who presses Go while the others are
//! inside is asked in instead of opening a second run. The answer comes back through
//! `encounter_invites`, with all of its checks.
use super::*;

const OPEN_WORLD_ZONE: u32 = 0;

/// Once per server tick, after the arenas.
pub(super) fn tick(server: &mut Server, now_ms: u64) {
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
            let mates = arena.members.iter().chain(&arena.away).chain(&arena.back);
            let host = mates.copied()
                .find(|mate| *mate != guid && !server.world.social.ignores_either(*mate, guid));
            lost.insert(guid, (host.unwrap_or(guid), arena.row));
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
