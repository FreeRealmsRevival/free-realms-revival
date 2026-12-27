//! The domino pieces of a house. The finale block sends up fireworks for everybody near.
//! Its model has no movement and no effect of its own, so the server names one of the client's
//! composite effects (`finales` in housing_settings.json). (R) Which one the original server
//! used isn't known.
use super::*;
use crate::abilities::effect_packets::encode_play_composite_effect;

/// (R) As long as the effect lasts.
const FINALE_REST_MS: u64 = 4_000;

impl Gameplay {
    /// (R) A click on a finale block sets it off, shown to everyone near; `None` for every other target.
    pub(super) fn finale_click(&mut self, target: u64, resting: bool, now_ms: u64) -> Option<Outcome> {
        let house = self.visiting_house()?;
        let (item, _) = self.lot_fixture(target)?;
        let service = &self.housing.as_ref()?.service;
        let effect = service.finale(item)?;
        let (place, _) = service.place_of(house, target)?;
        let mut out = Outcome::default();
        if !resting {
            self.achievement_session.one_shot_after = now_ms.saturating_add(FINALE_REST_MS);
            let fireworks = encode_play_composite_effect(target, effect, place);
            out.nearby.push(fireworks.clone());
            out.replies.push(fireworks);
        }
        Some(out)
    }
}
