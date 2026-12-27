//! T440 (Shared World slice 5): the group encounter invitation route. After a committed Go
//! starts a grouped member's field-battle run, every other connected, eligible member gets the
//! original 41/102 prompt; their 41/103 answer comes back here. Accept enters the inviter's
//! World instance through `stage_encounter_join` and the member's own `commit_outcome`. Decline,
//! expiry and every mismatch leave zone, instance, pose, save and party untouched. The codecs and
//! the pending table are `osfr_tools::encounter_invite`.
use super::*;
use osfr_tools::encounter_invite::{self as invite, InvitePacket, Pending, Reply};

const INVITER_LEFT: &str = "The player who invited you has left the battle, so you can't join it.";

const NOT_ANYMORE: &str = "You can't join this battle anymore.";
const NOT_IN_THE_GROUP: &str = "You and the player who invited you are no longer in the same group, so you can't join this battle.";
const NOT_NOW: &str = "You can't join this battle right now. Check your job, your level, and the space in your bag.";

fn tell(who: &mut Session, line: &str) {
    let _ = who.queue_shared_message(&wrap_application(&osfr_tools::chat::system(line)));
}

/// What one dispatched message left for the route, read before its commit replaces the gateway.
pub(super) struct Staged {
    replies: Vec<Reply>,
    ignore_request: bool,
    /// The message zoned the player while they had no run: a start, not a reconnect or a move.
    may_start: bool,
    zone: u32,
}

impl Staged {
    pub(super) fn new(gateway: &Gateway, outcome: &GatewayOutcome) -> Self {
        Self {
            replies: outcome
                .applications
                .iter()
                .filter_map(|inner| invite::decode_reply(inner))
                .collect(),
            ignore_request: outcome
                .applications
                .iter()
                .any(|inner| inner.starts_with(&[26, 0, 30, 0])),
            may_start: outcome.began_zoning && gateway.joinable_run().is_none(),
            zone: gateway.state().zone_id,
        }
    }
}

/// Run after a committed transaction: answer first, then offer a run this message started.
pub(super) fn run(
    me: &mut Session,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut World,
    now_ms: u64,
    staged: Staged,
) -> Result<(), Box<dyn std::error::Error>> {
    // Revoke both kinds of World invitations only after the social save commits.
    // Unignoring later must not revive a stale battle prompt or a planner Join row.
    if staged.ignore_request {
        let actor = me.character_guid;
        let keep = |host, guest| {
            (host != actor && guest != actor) || !world.social.ignores_either(host, guest)
        };
        membership
            .invites_mut()
            .retain(|target, row| keep(row.inviter, target));
        membership.parties_mut().retain_invites(keep);
    }
    for reply in &staged.replies {
        answer(me, sessions, world, membership, now_ms, reply)?;
    }
    if staged.may_start {
        offer(me, sessions, world, membership, now_ms, staged.zone)?;
    }
    Ok(())
}

pub(super) fn session_of<'a>(
    world: &SharedWorld,
    sessions: &'a mut SessionMap,
    guid: u64,
) -> Option<&'a mut Session> {
    let key = world.session_keys.get(world.active_sessions.get(&guid)?)?;
    sessions.get_mut(key)
}

/// One 41/102 to each other group member standing in `zone` who could start the battle.
fn offer(
    me: &Session,
    sessions: &mut SessionMap,
    world: &SharedWorld,
    membership: &mut World,
    now_ms: u64,
    zone: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some((encounter, run, title_id)) = me.gateway.joinable_run() else {
        return Ok(());
    };
    let Some(group) = world.social.group_of(me.character_guid) else {
        return Ok(());
    };
    let team = me.gateway.team_run().map(|(battle, ..)| battle);
    for &guid in world.social.group_members(group).unwrap_or_default() {
        let in_run = membership.player_location(guid).map(|at| at.instance_id) == Some(run);
        let Some(member) = session_of(world, sessions, guid) else {
            continue;
        };
        // Known at once, not at the next tick (`team_doors`): the Go of a member that arrives together with
        // this one finds the group inside and opens no second dungeon.
        if team.is_some() && guid != me.character_guid && !in_run
            && let Some(game) = member.gateway.gameplay_mut()
        {
            game.set_group_inside(team);
        }
        // A busy or ineligible member gets nothing (R).
        if guid == me.character_guid
            || in_run
            || member.gateway.state().zone_id != zone
            || world.social.ignores_either(me.character_guid, guid)
            || !member.gateway.can_join_group_battle(encounter)
        {
            continue;
        }
        let at = (encounter, run, title_id);
        prompt(member, membership, world.max_sessions, me.character_guid, at, now_ms);
    }
    Ok(())
}

/// Ask `member` into the run (battle, run, title id) `inviter` is in. `false`: a prompt is open.
pub(super) fn prompt(
    member: &mut Session,
    membership: &mut World,
    most: usize,
    inviter: u64,
    (encounter, run, title_id): (u32, i32, i32),
    now_ms: u64,
) -> bool {
    let row = Pending {
        inviter,
        run,
        encounter,
        deadline_ms: now_ms.saturating_add(invite::TTL_MS),
    };
    if !membership.invites_mut().offer(member.character_guid, row, now_ms, most) {
        return false;
    }
    let countdown = invite::COUNTDOWN;
    let packet = InvitePacket { encounter, run, inviter, title_id, countdown };
    // The member's own full queue must not end the starter's session; the row just expires.
    let _ = member.queue_shared_message(&wrap_application(&invite::encode_invite(&packet)));
    true
}

/// The responder is this session, never the packet, and no reply field is a key (a real client's
/// word B is its last battle instance). A reply with no live invite changes nothing; who accepts one
/// that has run out or whose inviter has left is told so, or asked again if the group is still inside.
/// Every refused Accept says why, but for one that was withdrawn because of an ignore. Decline
/// or an ignore consumes the invite. Accept enters the run only after the group, the inviter's
/// live run and this player's Go gates are rechecked. The invite is not consumed here: the join's
/// own membership install removes it (`World::commit_membership`), so it goes with the join or
/// not at all, and a refused Accept leaves it answerable until it expires.
fn answer(
    me: &mut Session,
    sessions: &mut SessionMap,
    world: &mut SharedWorld,
    membership: &mut World,
    now_ms: u64,
    reply: &Reply,
) -> Result<(), Box<dyn std::error::Error>> {
    let guid = me.character_guid;
    let Some(row) = membership.invites_mut().live(guid, now_ms).cloned() else {
        if let Some(row) = membership.invites_mut().take_called_off(guid, now_ms).filter(|_| reply.accept) {
            let inside = me.gateway.gameplay_mut().is_some_and(|game| game.ask_in(row.encounter));
            let line = if now_ms < row.deadline_ms { INVITER_LEFT } else { NOT_ANYMORE };
            tell(me, if inside { osfr_tools::gameplay::Gameplay::GROUP_INSIDE } else { line });
        }
        return Ok(());
    };
    let again = membership.arena(row.run).is_some_and(|arena| arena.missed.contains_key(&guid));
    let no = no_means(row.deadline_ms.saturating_sub(now_ms), again);
    if !reply.accept && no == No::ToTheOneBefore {
        return Ok(());
    }
    if !reply.accept || world.social.ignores_either(guid, row.inviter) {
        membership.invites_mut().answer(guid, now_ms); // The party is not touched.
        if no == No::Meant {
            not_back(membership, row.run, guid);
        }
        return Ok(());
    }
    // Who lost the connection in that run may go back into it, party or not.
    let back = membership.arena(row.run).is_some_and(|arena| arena.back.contains(&guid));
    let group = world
        .social
        .group_of(guid)
        .filter(|group| world.social.group_of(row.inviter) == Some(*group));
    let run_live = membership.instance(row.run).is_some()
        && membership
            .player_location(row.inviter)
            .map(|at| at.instance_id)
            == Some(row.run)
        && session_of(world, sessions, row.inviter).is_some_and(|inviter| {
            inviter.gateway.joinable_run().map(|(e, r, _)| (e, r)) == Some((row.encounter, row.run))
        });
    let in_run = membership.player_location(guid).map(|at| at.instance_id) == Some(row.run);
    // T441: the arena this joiner enters, when it admits; a full, won, lost or faulted arena
    // takes nobody, so the joiner plays their own run (the brief's solo fallback). A team dungeon
    // has no such second run: the player is told, and the invitation is used up.
    let (true, false) = (back || group.is_some() && run_live, in_run) else {
        if !in_run {
            membership.invites_mut().answer(guid, now_ms);
            tell(me, if group.is_some() { NOT_ANYMORE } else { NOT_IN_THE_GROUP });
        }
        return Ok(());
    };
    let arena = match group_arena::prepare(world, sessions, membership, row.inviter, row.run) {
        Ok(arena) => arena,
        Err(line) => {
            membership.invites_mut().answer(guid, now_ms);
            not_back(membership, row.run, guid);
            tell(me, &line);
            return Ok(());
        }
    };
    let mut staged = me.gateway.clone();
    let Ok(outcome) = staged.stage_encounter_join(row.encounter, row.run, now_ms) else {
        // In a team dungeon the next Go asks anew, and a question that is still open would be in its way.
        if me.gateway.group_inside() == Some(row.encounter) {
            membership.invites_mut().answer(guid, now_ms);
        }
        tell(me, NOT_NOW);
        return Ok(());
    };
    let previous = me.gateway.state().clone();
    if me.commit_outcome(
        staged, previous, outcome, world, membership, sessions, now_ms,
    )? {
        if let Some(arena) = arena {
            group_arena::attach(membership, arena, row.run, guid, now_ms);
        }
    }
    Ok(())
}

/// What a no means. The client may say it by itself when its countdown ends, and the reply does
/// not say which question it answers: only the time tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum No {
    Meant,
    /// Nobody answered: a lost member is asked again.
    TimeUp,
    /// The question was asked again only now, and stays open.
    ToTheOneBefore,
}

fn no_means(left_ms: u64, again: bool) -> No {
    if again && left_ms > invite::TTL_MS - FIRST_MOMENT_MS {
        No::ToTheOneBefore
    } else if left_ms > LAST_MOMENT_MS {
        No::Meant
    } else {
        No::TimeUp
    }
}

/// (R) A no this close to the end may be the client's own: from two seconds before its countdown
/// is over until the server forgets the question.
const LAST_MOMENT_MS: u64 = 2_000 + invite::LATE_MS;
/// (R) Nobody reads and answers a question faster than this.
const FIRST_MOMENT_MS: u64 = 1_500;

/// The question whether they come back into this team dungeon is answered.
fn not_back(membership: &mut World, run: i32, guid: u64) {
    if let Some(mut arena) = membership.arena(run).filter(|arena| arena.back.contains(&guid)).cloned() {
        arena.back.remove(&guid);
        membership.install_arena(run, arena);
    }
}

#[cfg(test)]
#[test]
fn only_the_time_tells_what_a_no_means() {
    let all = invite::TTL_MS;
    assert_eq!(no_means(all - 200, false), No::Meant, "the first question has none before it");
    assert_eq!(no_means(all - 200, true), No::ToTheOneBefore);
    assert_eq!(no_means(all - 2_000, true), No::Meant);
    assert_eq!(no_means(invite::LATE_MS + 1_000, true), No::TimeUp, "just before the countdown's end");
    assert_eq!(no_means(1_000, false), No::TimeUp, "the answer was on its way");
}

#[cfg(test)]
impl Server {
    /// The party the character is in, from the live social state (tests only).
    pub fn test_group(&self, guid: u64) -> Option<u32> {
        self.world.social.group_of(guid)
    }

    /// The live field-battle run the character's session holds (tests only).
    pub fn test_joinable_run(&self, guid: u64) -> Option<(u32, i32, i32)> {
        let key = self
            .world
            .session_keys
            .get(self.world.active_sessions.get(&guid)?)?;
        self.sessions.get(key)?.gateway.joinable_run()
    }

    /// Whether the character holds a live encounter invite (tests only).
    pub fn test_has_invite(&mut self, guid: u64) -> bool {
        let now = self.start.elapsed().as_millis() as u64;
        self.membership.invites_mut().live(guid, now).is_some()
    }

    /// How long the character's open question still counts (tests only).
    pub fn test_invite_left(&mut self, guid: u64) -> Option<u64> {
        let now = self.start.elapsed().as_millis() as u64;
        self.membership.invites_mut().live(guid, now).map(|row| row.deadline_ms - now)
    }

    /// Move the server clock forward: every deadline is measured on `start` (tests only).
    pub fn test_advance_clock(&mut self, ms: u64) {
        self.start = self.start.checked_sub(Duration::from_millis(ms)).unwrap();
    }

    /// A fresh child of the open world for the shared-world socket tests (moved out of the hub).
    pub fn test_field_child(&mut self) -> i32 {
        self.membership
            .create_child_instance(
                0,
                0,
                osfr_tools::world::InstanceKind::Encounter { encounter_id: 0 },
                self.start.elapsed().as_millis() as u64,
            )
            .unwrap()
    }
}
