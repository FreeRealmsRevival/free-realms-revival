//! The spoken lines of mods, as one player may hear them (`mods::SPOKEN`). When one is played and
//! when it stops is in the gateway's `voice_lines`.
use super::Gameplay;
use crate::mods::{SPOKEN, Spoken};
use std::{collections::BTreeMap, fs, io, path::Path, sync::Arc};

/// By the number of the text.
pub(super) type Voices = Arc<BTreeMap<i32, Spoken>>;

pub(super) fn load(directory: &Path) -> io::Result<Voices> {
    match fs::read(directory.join(SPOKEN)) {
        Ok(bytes) => Ok(Arc::new(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Voices::default()),
        Err(error) => Err(error),
    }
}

impl Gameplay {
    /// How long the spoken line of a text is, if there is one and this player's game has its pack.
    pub fn voice_ms(&self, text: u32) -> Option<u32> {
        let voice = self.voices.get(&i32::try_from(text).ok()?)?;
        self.has_pack(&voice.pack).then_some(voice.ms)
    }
}
