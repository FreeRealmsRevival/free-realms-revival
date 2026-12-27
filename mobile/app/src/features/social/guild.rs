//! The player's guild: its motto, its members, and what the player may do there.
use super::{Sure, Tell};
use crate::{
    classic::window::Frame,
    feature::Game,
    fonts::Face,
    hud::GOLD,
    icons::Icon,
    ui::{Entry, FAINT, GAP, ROW, TEXT, Ui},
};
use freerealms_net::wire::social::{self, Guild, GuildMember, GuildNews, MemberNews, Name, Rank};

#[derive(Default)]
pub struct Hall {
    pub guild: Option<Guild>,
    /// Whether the server lets the player start one; `None` before it said.
    may_create: Option<bool>,
    name: String,
    motto: Option<String>,
}

fn title(rank: Rank) -> &'static str {
    match rank {
        Rank::Leader => "Leader",
        Rank::Officer => "Officer",
        Rank::Member => "Member",
        Rank::Recruit => "Recruit",
    }
}

/// The server's word for a problem, for the player.
fn problem(key: &str) -> String {
    match key {
        "GuildNameNotValid" => "A guild name needs 3 to 32 letters, numbers, spaces, - or '.",
        "GuildNameAlreadyExists" => "A guild already has this name.",
        "GuildMotdTooLong" => "This motto is too long.",
        "GuildMemberCountExceeded" => "The guild is full.",
        "GuildInMaxGuilds" => "You're already in a guild.",
        "GuildInviteeInMaxGuilds" => "This player is already in a guild.",
        "GuildInvitePlayerNotFound" => "No one by that name is online.",
        "GuildCreateRequirementsNotMet" => "You need a level 15 job to start a guild.",
        "GuildPromoteAtMaxRank" => "This member already has the highest rank.",
        "GuildPromoteAtMinRank" => "This member already has the lowest rank.",
        key if key.contains("NotHighRank") || key.contains("Cant") => "Your guild rank can't do this.",
        _ => "That didn't work.",
    }
    .into()
}

impl Hall {
    pub fn guid(&self) -> u64 {
        self.guild.as_ref().map_or(0, |guild| guild.guid)
    }

    fn rank(&self, guid: u64) -> Option<Rank> {
        self.member(guid).map(|member| member.rank)
    }

    pub fn member(&self, guid: u64) -> Option<&GuildMember> {
        self.guild.as_ref()?.members.iter().find(|member| member.guid == guid)
    }

    pub fn may_invite(&self, me: u64) -> bool {
        self.rank(me).is_some_and(|rank| rank <= Rank::Officer)
    }

    /// Take in what the server said. Gives words for the player.
    pub fn hear(&mut self, news: &GuildNews, me: u64) -> Option<String> {
        let own = self.guid();
        match news {
            GuildNews::MayCreate(may) => self.may_create = Some(*may),
            GuildNews::Full(guild) => {
                let new = own != guild.guid;
                if self.guild.is_none() {
                    self.name.clear(); // it named the guild; from now on the field is for whom to invite
                }
                self.guild = Some(guild.clone());
                return new.then(|| format!("Your guild is {}.", guild.name));
            }
            GuildNews::Member { guild, member, news } if *guild == own => {
                let name = member.name.shown();
                let gone = matches!(news, MemberNews::Removed | MemberNews::Left);
                if gone && member.guid == me {
                    self.guild = None;
                    return Some("You're no longer in the guild.".into());
                }
                let members = &mut self.guild.as_mut()?.members;
                let before = members.iter().position(|one| one.guid == member.guid);
                match before {
                    Some(at) if gone => drop(members.remove(at)),
                    Some(at) => members[at] = member.clone(),
                    None if !gone => members.push(member.clone()),
                    None => {}
                }
                let rank = title(member.rank).to_lowercase();
                return Some(match news {
                    MemberNews::Joined => format!("{name} joined the guild."),
                    MemberNews::Removed => format!("{name} was removed from the guild."),
                    MemberNews::Left => format!("{name} left the guild."),
                    MemberNews::Promoted | MemberNews::Demoted => format!("{name} is now {rank} in the guild."),
                    MemberNews::Presence => return None,
                });
            }
            GuildNews::Accepted(name) => return Some(format!("{} joined your guild!", name.shown())),
            GuildNews::Declined(name) => return Some(format!("{} didn't join your guild.", name.shown())),
            GuildNews::Motto { guild, text } if *guild == own => self.guild.as_mut()?.motto.clone_from(text),
            GuildNews::Renamed { guild, name } if *guild == own => self.guild.as_mut()?.name.clone_from(name),
            GuildNews::Disbanded { guild, name } if *guild == own => {
                self.guild = None;
                return Some(format!("The guild {name} has ended."));
            }
            GuildNews::Belongs { player, guild: None } if *player == me => self.guild = None,
            GuildNews::Refused(key) => return Some(problem(key)),
            _ => {}
        }
        None
    }

    pub fn screen(&mut self, game: &mut Game, ui: &mut Ui, tell: &mut Tell) {
        let me = game.me();
        let Some(guild) = &self.guild else {
            let (mut body, _) = ui.form_in(&Frame::Social(Icon::file(super::PEOPLE)), "Guild", super::GRID);
            let mut foot = body.bottom(ROW);
            let words = if self.may_create == Some(false) {
                "You're not in a guild. You need a level 15 job to start one, or you can wait for an invitation."
            } else {
                "You're not in a guild. Start one with a name of 3 to 32 letters, or wait for an invitation."
            };
            body.bottom(GAP);
            ui.empty(body, &Icon::file(super::PEOPLE), words);
            // The server says who may only on entering a world, so whoever got to level 15 since then may
            // try; it refuses the others in words.
            let create = foot.right(150.0);
            foot.right(GAP);
            let done = ui.entry("social.guild", foot, &mut self.name, "Guild name", 32, (Entry::Word, TEXT));
            let ready = self.name.trim().chars().count() >= 3;
            if ui.main_if(ready, create, "Start a guild") || done && ready {
                ui.stop_writing();
                game.send(&social::create_guild(self.name.trim()));
            }
            return;
        };
        let (mut body, writing) = ui.form_in(&Frame::Social(Icon::file(super::PEOPLE)), &guild.name, super::GRID);
        let mut foot = body.bottom(ROW);
        body.bottom(GAP);
        let invites = self.may_invite(me);
        if let Some(motto) = &mut self.motto {
            // While the keyboard is up there is room for one line.
            let mut line = if writing { foot } else { body.top(ROW) };
            let save = line.right(100.0);
            line.right(GAP);
            let done = ui.field("social.motto", line, motto, "Guild motto", 200);
            if ui.main(save, "Save") || done {
                game.send(&social::set_motto(guild.guid, motto.trim()));
                self.motto = None;
                ui.stop_writing();
            }
            if writing {
                return;
            }
        } else if !writing {
            let mut line = body.top(ROW);
            if invites && ui.button(line.right(100.0), "Motto") {
                self.motto = Some(guild.motto.clone());
            }
            line.right(GAP);
            let motto = if guild.motto.is_empty() { "No motto yet." } else { &guild.motto };
            ui.line(line, Face::Body, TEXT, GOLD, motto, 0.0);
        }
        body.top(GAP);
        let mut members: Vec<&GuildMember> = guild.members.iter().collect();
        members.sort_by_key(|one| (!one.online, one.rank, one.name.shown()));
        ui.list("social.members", body, members.len(), ROW + 2.0, |ui, i, row| {
            let one = members[i];
            let here = if one.online { "here" } else { "away" };
            if ui.item(row, None, &one.name.shown(), &format!("{}, {here}", title(one.rank))) && one.guid != me {
                *tell = Tell::About(one.guid, one.name.whole());
            }
        });
        let leads = self.rank(me) == Some(Rank::Leader);
        let alone = guild.members.len() == 1;
        if ui.button(foot.left(90.0), "Leave") {
            let detail = match (leads, alone) {
                (true, true) => "The guild will end without you.",
                (true, false) => "The next in rank will become the leader. You'll need an invitation to come back.",
                _ => "You'll need an invitation to come back.",
            };
            *tell = Tell::Sure(Sure::new("Leave the guild?", detail, "Leave", social::leave_guild(guild.guid)));
        }
        if leads && !alone {
            foot.left(GAP);
            if ui.button(foot.left(130.0), "End the guild") {
                let request = social::disband_guild(guild.guid);
                *tell = Tell::Sure(Sure::new("End the guild for everyone?", "This can't be undone.", "End it", request));
            }
        }
        foot.left(GAP);
        if !invites {
            ui.text(foot, FAINT, "Leaders and officers can invite players.");
            return;
        }
        let ask = foot.right(110.0);
        foot.right(GAP);
        let hint = if alone { "Invite: first and last name" } else { "First and last name" };
        let done = ui.entry("social.guildname", foot, &mut self.name, hint, 70, (Entry::Word, TEXT));
        let ready = !self.name.trim().is_empty();
        if ui.main_if(ready, ask, "Invite") || done && ready {
            game.send(&social::invite_to_guild(guild.guid, 0, &Name::split(&std::mem::take(&mut self.name)).whole()));
        }
    }

    /// What the player may do with this member: a label, the final question and the request.
    pub fn actions(&self, me: u64, guid: u64) -> Vec<(&'static str, Sure)> {
        let (Some(guild), Some(own), Some(member)) = (&self.guild, self.rank(me), self.member(guid)) else {
            return Vec::new();
        };
        if own > Rank::Officer || own >= member.rank {
            return Vec::new();
        }
        let name = member.name.shown();
        let mut out = Vec::new();
        // The server makes nobody a second leader.
        if member.rank > Rank::Officer {
            out.push(("Promote", Sure::new(&format!("Promote {name}?"), "", "Promote", social::promote(guild.guid, guid, true))));
        }
        if member.rank < Rank::Recruit {
            out.push(("Demote", Sure::new(&format!("Demote {name}?"), "", "Demote", social::promote(guild.guid, guid, false))));
        }
        let remove = social::remove_from_guild(guild.guid, guid);
        out.push(("Remove from guild", Sure::new(&format!("Remove {name} from the guild?"), "They'll need an invitation to come back.", "Remove", remove)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guild_follows_the_server_and_ranks_limit_what_is_offered() {
        let member = |guid, rank| GuildMember { guid, name: Name::split("Rowan Fern"), rank, online: true };
        let members = vec![member(1, Rank::Officer), member(2, Rank::Leader), member(3, Rank::Recruit)];
        let guild = Guild { guid: 5, name: "Ferns".into(), motto: String::new(), members };
        let mut hall = Hall::default();
        assert!(hall.hear(&GuildNews::Full(guild), 1).is_some());
        assert!(hall.actions(1, 2).is_empty(), "nobody rules their leader");
        assert_eq!(hall.actions(1, 3).len(), 2);
        let news = |guild, guid, news| GuildNews::Member { guild, member: member(guid, Rank::Recruit), news };
        assert_eq!(hall.hear(&news(6, 1, MemberNews::Left), 1), None, "another guild");
        hall.hear(&news(5, 3, MemberNews::Left), 1);
        assert_eq!(hall.guild.as_ref().unwrap().members.len(), 2);
        hall.hear(&news(5, 1, MemberNews::Removed), 1);
        assert_eq!(hall.guid(), 0);
    }
}
