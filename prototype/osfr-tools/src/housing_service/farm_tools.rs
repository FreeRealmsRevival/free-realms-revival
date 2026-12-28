//! The tool shed beside a farm's field, and what the tool in the owner's hand does to a bed
//! (`farm_tool.rs` has the table and the packets).
use super::farming::{FarmWindow, name_of};
use super::*;
use crate::farm::{Deed, FarmContent, TOPSOIL, Work};
use crate::farm_tool::{self, Task, Tool};

/// The shed is no piece of furniture, so it has the actor guid of the fixture 0, which can't exist.
pub(super) const SHED: u64 = FIXTURE_ACTOR_BIT;

fn window(packet: Vec<u8>) -> FarmDone {
    FarmDone { window: Some(FarmWindow { seeds: Vec::new(), packet }), ..FarmDone::default() }
}

fn told(text: impl Into<String>) -> Result<FarmDone, ServiceError> {
    Ok(FarmDone { text: text.into(), ..FarmDone::default() })
}

impl HousingService {
    /// The shed of a lot with a field, for the player who enters.
    pub(super) fn tool_shed(&self, lot: &LotSnapshot) -> Option<FixtureActor> {
        let content = self.field(lot)?;
        let shed = content.tool_shed.as_ref()?;
        let [x, y, z] = shed.position;
        Some(FixtureActor::Spawn(Box::new(NpcSpawn {
            actor_id: SHED,
            model_id: *shed.models.get(&lot.property_id)?,
            name_string_id: shed.name_id,
            position: [x, y, z, 1.0],
            rotation: world::facing(shed.heading),
            sub_text_name_string_id: 0,
            movement_type: 0,
            unknown_flag_33: 1,
            unknown_flag_34: 1,
            active_profile: 144,
            unknown_field_68: 0,
            ..world::content_spawn_template()
        })))
    }

    /// The farm the actor stands on, when it is theirs.
    fn own_farm(&self, actor: u64) -> Result<(Arc<FarmContent>, u32), ServiceError> {
        let lot = self.lot(self.house_of(actor)?)?;
        let content = self.field(&lot).ok_or(ServiceError::Refused("You need a farm for that."))?;
        if lot.owner_guid != actor {
            return Err(ServiceError::Refused("Only the owner of this farm can use its tools."));
        }
        let level = content.level(lot.farm.map_or(0, |farm| farm.farm_points));
        Ok((content, level))
    }

    /// A click on the shed opens its window; `None` when the click meant something else.
    pub fn click_shed(&self, actor: u64, target: u64) -> Option<Result<FarmDone, ServiceError>> {
        let clicked = target == SHED && !self.edit_mode.contains_key(&actor);
        clicked.then(|| self.own_farm(actor).map(|_| window(farm_tool::open())))
    }

    /// 188/6: what is in the shed.
    pub fn list_tools(&self, actor: u64) -> Result<FarmDone, ServiceError> {
        let (content, level) = self.own_farm(actor)?;
        let shed = content.tool_shed.as_ref().ok_or(ServiceError::Refused("This farm has no tools."))?;
        Ok(window(shed.list(level)))
    }

    /// 188/7: take a tool in hand, or put it away with 0, which the client's decorate button asks for
    /// while it shows the tool. That works everywhere. Leaving the farm and decorating put it away too.
    pub fn hold_tool(&mut self, actor: u64, id: u32) -> Result<FarmDone, ServiceError> {
        if id == 0 {
            self.tools.remove(&actor);
            return Ok(window(farm_tool::hold(0)));
        }
        let (content, level) = self.own_farm(actor)?;
        let tool = (content.tool_shed.as_ref().and_then(|shed| shed.tool(id)))
            .ok_or(ServiceError::Refused("You can't use that tool here."))?;
        if level < tool.farm_level {
            return Err(ServiceError::Refused("Your farm level is too low for this tool."));
        }
        self.tools.insert(actor, (id, false));
        Ok(window(farm_tool::hold(id)))
    }

    pub(super) fn tool_in_hand<'a>(&self, actor: u64, content: &'a FarmContent) -> Option<&'a Tool> {
        content.tool_shed.as_ref()?.tool(self.tools.get(&actor)?.0)
    }

    /// The client's button turns back into the one for decorating with every farm record (188/1), as
    /// our farms aren't a "factory" to it (`Housing:UpdateEditButton`; 127/45 names no factory plot).
    /// So the tool in hand is shown again, a tick later: the record's own event would come after it.
    pub(super) fn show_tool_again(&mut self, actor: u64) {
        if let Some((_, due)) = self.tools.get_mut(&actor) {
            *due = true;
        }
    }

    pub fn due_tool(&mut self, actor: u64) -> Option<Vec<u8>> {
        let (id, due) = self.tools.get_mut(&actor)?;
        std::mem::take(due).then(|| farm_tool::hold(*id))
    }

    /// A tool that has nothing to do on this bed. Where the empty hand has, the tool is put away and
    /// the hand does it, so no tool ever keeps the player from sowing or harvesting.
    fn put_away(
        &mut self,
        actor: u64,
        content: &FarmContent,
        lot: &LotSnapshot,
        tool: &Tool,
        bed: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let farm = self.housing.owner_farm(actor, lot.lot_guid)?;
        let growing = farm.beds.get(&bed).is_some_and(|bed| bed.crop != 0) && farm.time_left(content, bed) > 0;
        if growing {
            return told(match tool.task {
                Task::Water => "There's nothing to water here.",
                _ => "This topsoil isn't used up.",
            });
        }
        let mut done = self.use_bed(actor, content, lot, bed, stock)?;
        self.tools.remove(&actor);
        done.text = format!("You put your {} away. {}", tool.name, done.text).trim_end().to_owned();
        let info = self.house_info(actor, &self.lot(lot.lot_guid)?);
        done.outcome.actors.push(FixtureActor::Packet(farm_tool::hold(0)));
        // With it the client draws its button anew.
        done.outcome.replies.push(HousingReply::HouseInfo(info));
        Ok(done)
    }

    /// A click on a bed with a tool in hand.
    pub(super) fn use_tool(
        &mut self,
        actor: u64,
        content: &FarmContent,
        lot: &LotSnapshot,
        tool: &Tool,
        bed: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let farm = self.housing.owner_farm(actor, lot.lot_guid)?;
        let state = farm.beds.get(&bed).copied().unwrap_or_default();
        let name = name_of(content, state.crop);
        let (text, seed_item) = match tool.task {
            Task::Water => {
                let watered: Vec<u64> = (nearest(lot, content.soil_fixture, bed).into_iter())
                    .take(if tool.beds > 1 { usize::MAX } else { 1 })
                    .filter(|&bed| farm.water(bed))
                    .take(tool.beds)
                    .collect();
                let Some(first) = watered.first().and_then(|bed| farm.beds.get(bed)) else {
                    return self.put_away(actor, content, lot, tool, bed, stock);
                };
                let text = match watered.len() {
                    1 => format!("You water the {}.", name_of(content, first.crop)),
                    count => format!("You water {count} crops."),
                };
                (text, content.crop(first.crop).map_or(0, |crop| crop.seed_item))
            }
            Task::Cut if state.crop == 0 || farm.time_left(content, bed) == 0 => {
                return self.put_away(actor, content, lot, tool, bed, stock);
            }
            Task::Cut => {
                farm.beds.remove(&bed);
                let text = format!("You remove the {name}.");
                return self.bare(lot, bed, FarmDone { text, ..FarmDone::default() });
            }
            Task::Till if !state.fallow => return self.put_away(actor, content, lot, tool, bed, stock),
            Task::Till => {
                let soil = (stock.instances().into_iter())
                    .find(|instance| instance.definition_id == TOPSOIL)
                    .ok_or(ServiceError::Refused("You need Basic Topsoil in your bag to use the Tiller."))?;
                stock.consume(soil.instance_id, 1)?;
                farm.beds.remove(&bed);
                let text = "You replace the used-up topsoil with fresh topsoil.".to_owned();
                let deed = Some(Deed { work: Work::ClearSoil, seed_item: 0 });
                return self.bare(lot, bed, FarmDone { text, deed, ..FarmDone::default() });
            }
        };
        // Water does not change the look.
        let actors = self.show(&self.lot(lot.lot_guid)?, &[]);
        let outcome = ServiceOutcome { actors, changed: true, ..ServiceOutcome::default() };
        Ok(FarmDone { outcome, text, deed: Some(Deed { work: Work::Water, seed_item }), ..FarmDone::default() })
    }

    /// The bed is fresh soil again, with the soil's own model in the place of the last one.
    fn bare(&self, lot: &LotSnapshot, bed: u64, done: FarmDone) -> Result<FarmDone, ServiceError> {
        let lot = self.lot(lot.lot_guid)?;
        let soil = (lot.fixtures.iter().find(|fixture| fixture.fixture_guid == bed))
            .ok_or(HousingError::UnknownFixture)?;
        let model = self.config.row_for_fixture_definition(soil.fixture_definition_id)?.model_id;
        let mut actors = vec![FixtureActor::Model(fixture_actor_guid(bed), model)];
        actors.extend(self.farm_info(&lot));
        let outcome = ServiceOutcome { actors, changed: true, ..ServiceOutcome::default() };
        Ok(FarmDone { outcome, ..done })
    }
}

/// Every bed of the lot, the clicked one first and then by distance from it.
fn nearest(lot: &LotSnapshot, soil: i32, clicked: u64) -> Vec<u64> {
    let beds = || lot.fixtures.iter().filter(move |fixture| fixture.fixture_definition_id == soil);
    let at = beds().find(|fixture| fixture.fixture_guid == clicked).map(|fixture| fixture.transform.position);
    let mut near: Vec<(bool, f32, u64)> = beds()
        .map(|fixture| {
            let [x, _, z] = fixture.transform.position;
            let far = at.map_or(0.0, |[at_x, _, at_z]| (x - at_x).powi(2) + (z - at_z).powi(2));
            (fixture.fixture_guid != clicked, far, fixture.fixture_guid)
        })
        .collect();
    near.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    near.into_iter().map(|(_, _, bed)| bed).collect()
}
