//! The furniture of a house that a player enters, many messages in one application Group.
//!
//! Each reliable message takes a packet of its own, and 32 packets are under way at most: two small
//! messages a piece make 2,000 pieces 125 round trips. The client's group reader (`0x010e46d9`)
//! hands each child on as if it had come alone and limits only their lengths; a group longer than a
//! packet travels in fragments like any long message (`0x010e6460`). `osfr-bot` and the phones since
//! 0.8.0 read up to 4,096 messages in one group.

use super::surfaces;
use crate::{le, soe};
use crate::soe_send::{ReliableSender, SendError};

/// (R) The longest group, about 17 packets: the pieces still show up little by little.
pub const MOST_BYTES: usize = 8 * 1024;
/// Before the inner message: family 5, a flag and the length.
const WRAPPER: usize = 7;

/// The record of the house, which comes before all of its furniture.
pub fn is_house(message: &[u8]) -> bool {
    message.get(WRAPPER..).is_some_and(|inner| inner.starts_with(&[127, 0, 28, 0]))
}

/// The record of a piece (127/40) or its object (35/2). Only meant for what follows a house's record.
/// The objects of a wallpaper or floor travel alone and are never dropped: leaving takes the colour off
/// them again (`surfaces::update`).
fn is_furniture(message: &[u8]) -> bool {
    match message.get(WRAPPER..) {
        Some([127, 0, 40, 0, ..]) => true,
        Some([35, 0, 2, 0, guid @ ..]) => !le::u64(guid, 0).is_some_and(surfaces::is_surface),
        _ => false,
    }
}

/// What an object of the house does (35/8: a song, an open door, a fallen domino) or where it is
/// (127/51): of no use without the object.
fn is_about_furniture(message: &[u8]) -> bool {
    matches!(message.get(WRAPPER..), Some([35, 0, 8, 0, ..] | [127, 0, 51, 0, ..]))
}

/// The furniture that waits for its group to be full.
#[derive(Default)]
pub struct Joined {
    waiting: Vec<Vec<u8>>,
    bytes: usize,
}

impl Joined {
    /// Queues `message` in its turn: furniture in a group, anything else by itself.
    pub fn queue(&mut self, message: &[u8], sender: &mut ReliableSender) -> Result<(), SendError> {
        // At most seven bytes of length before each child.
        let size = message.len() + 7;
        let joins = is_furniture(message) && size <= MOST_BYTES;
        if !joins || self.bytes + size > MOST_BYTES {
            self.finish(sender)?;
        }
        if is_about_furniture(message) {
            return sender.queue_for_place(message);
        }
        if !joins {
            return sender.queue_message(message);
        }
        self.waiting.push(message.to_vec());
        self.bytes += size;
        Ok(())
    }

    /// Queues what still waits: a group, or the message as it was if it is the only one.
    pub fn finish(&mut self, sender: &mut ReliableSender) -> Result<(), SendError> {
        self.bytes = 0;
        match std::mem::take(&mut self.waiting).as_slice() {
            [] => Ok(()),
            [only] => sender.queue_for_place(only),
            several => sender.queue_for_place(&soe::group(several)),
        }
    }
}
