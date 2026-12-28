//! Farming in the world session: binds `housing_service/farming.rs` to the bag, the clock and the
//! client's packets (a click on a bed, and family 188).
use super::housing::{encode_replies, house_broadcast};
use super::*;
use crate::farm::{self, Request};
use crate::housing_service::FarmDone;
use crate::quest_engine::QuestEvent;

impl Gameplay {
    /// A click on a bed (26/8) or a farm packet, while the player is in a house. Staged on a copy of
    /// the session and the bag, so a refusal changes nothing.
    pub(super) fn handle_farm(
        &mut self,
        inner: &[u8],
        character: &CharacterState,
    ) -> io::Result<Option<Outcome>> {
        let Some(session) = self.housing.as_ref().filter(|s| s.in_house() && s.pending.is_empty())
        else {
            return Ok(None);
        };
        let click = inner
            .starts_with(&[26, 0, 8, 0])
            .then(|| crate::npc_interaction::decode_npc_interact_26_8(inner).ok())
            .flatten();
        let request = farm::decode(inner);
        if click.is_none() && request.is_none() {
            return Ok(None);
        }
        let (mut session, mut inventory) = (session.clone(), self.inventory.clone());
        let now = current_unix_seconds();
        let result = match (click, request) {
            (Some(click), _) => {
                let (actor, target) = (character.guid, click.target);
                let done = (session.service.click_shed(actor, target))
                    .or_else(|| session.service.click_plant(actor, target, now, &mut inventory))
                    .or_else(|| session.service.click_bed(actor, target, now, &mut inventory));
                let Some(result) = done else { return Ok(None) };
                result
            }
            (_, Some(Request::Plant { seed_item, bed })) => {
                session.service.plant(character.guid, seed_item, bed, now, &mut inventory)
            }
            (_, Some(Request::Tools)) => session.service.list_tools(character.guid),
            (_, Some(Request::Hold { tool })) => session.service.hold_tool(character.guid, tool),
            _ => return Ok(Some(Outcome::default())),
        };
        let FarmDone { outcome: done, text, deed, coins, window } = match result {
            Ok(done) => done,
            Err(error) => {
                return Ok(Some(Outcome {
                    replies: vec![chat::broadcast(&error.denial_message())],
                    ..Outcome::default()
                }));
            }
        };
        let mut out = Outcome {
            replies: encode_replies(&done)?,
            house_broadcast: house_broadcast(&session, &done)?,
            changed: done.changed,
            ..Outcome::default()
        };
        if let Some(window) = window {
            out.replies.extend(self.inventory.definitions_of(&window.seeds));
            out.replies.push(window.packet);
        }
        if !text.is_empty() {
            out.replies.push(chat::system(&text));
        }
        if coins > 0 {
            if !inventory.can_grant_coins(coins) {
                out = Outcome::default();
                out.replies.push(chat::system("You can't carry any more coins."));
                return Ok(Some(out));
            }
            inventory.grant_coins(coins)?;
        }
        if inventory.state() != self.inventory.state() {
            out.replies.extend(self.inventory.adopt_state(inventory.state().clone())?);
        }
        self.inventory.note_earned_coins(coins);
        self.housing = Some(session);
        if let Some(deed) = deed {
            self.npc_quest_event(QuestEvent::FarmWork(deed), &mut out)?;
        }
        Ok(Some(out))
    }

    /// A piece of topsoil was put down on the player's farm.
    pub(super) fn placed_soil(&mut self, out: &mut Outcome) -> io::Result<()> {
        let deed = farm::Deed { work: farm::Work::PlaceSoil, seed_item: 0 };
        self.npc_quest_event(QuestEvent::FarmWork(deed), out)
    }

    /// Crops grow while the player looks at them. Only a new stage is worth a save: the time since
    /// the last one is counted again on the next entry.
    pub(super) fn tick_farm(&mut self, guid: u64, out: &mut Outcome) -> io::Result<()> {
        let Some(session) = self.housing.as_mut().filter(|s| s.in_house() && s.pending.is_empty())
        else {
            return Ok(());
        };
        out.replies.extend(session.service.due_tool(guid));
        if let Some(grown) = session.service.grow_farm(guid, current_unix_seconds()) {
            out.replies.extend(encode_replies(&grown)?);
            out.house_broadcast = house_broadcast(session, &grown)?;
            out.changed = true;
        }
        Ok(())
    }
}
