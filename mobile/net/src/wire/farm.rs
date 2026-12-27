//! The farm on the player's own lot (188): the seeds for an empty bed. Water, harvest and clearing the soil are clicks
//! on the bed. Layouts: `osfr_tools::farm`.
use super::{Op, Reader, Writer};

const FAMILY: u16 = 188;
/// A click on an empty bed asks for a seed.
pub const SEEDS: Op = Op::Kind(FAMILY, 24);
/// (R) The server has twenty crops.
const MOST: u32 = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seeds {
    pub bed: u64,
    /// The crop, a row of `FactoryBlueprints.txt`, and how many of its seeds are in the bag.
    pub crops: Vec<(u32, u32)>,
}

pub fn seeds(message: &[u8]) -> Option<Seeds> {
    if !SEEDS.matches(message) {
        return None;
    }
    let mut r = Reader(&message[4..]);
    let bed = r.u64()?;
    let count = r.u32().filter(|count| *count <= MOST)?;
    let crops = (0..count).map(|_| Some((r.u32()?, r.u32()?))).collect::<Option<_>>()?;
    Some(Seeds { bed, crops })
}

/// Plant this seed, an item, in this bed.
pub fn plant(seed: i32, bed: u64) -> Vec<u8> {
    Writer::new(FAMILY, 2).i32(seed).u64(bed).done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use osfr_tools::farm::{FarmContent, Request, decode};

    #[test]
    fn the_seeds_are_read_whole_and_the_server_reads_the_answer() {
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../prototype/osfr-tools/data/content");
        let content = FarmContent::load(content.as_ref()).unwrap().unwrap();
        let sent = content.seed_browser(7, |seed| u32::from(seed == content.crops[1].seed_item) * 3);
        let read = seeds(&sent).unwrap();
        assert_eq!((read.bed, read.crops.len()), (7, content.crops.len()));
        assert_eq!(read.crops[..2], [(content.crops[0].blueprint, 0), (content.crops[1].blueprint, 3)]);
        assert_eq!(seeds(&sent[..30]), None);
        assert_eq!(decode(&plant(38_715, 7)), Some(Request::Plant { seed_item: 38_715, bed: 7 }));
    }
}
