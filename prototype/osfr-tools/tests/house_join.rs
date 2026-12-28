//! The furniture of a house on entry: groups change nothing that arrives, and leaving drops only furniture.

use osfr_tools::housing_service::joined::{Joined, MOST_BYTES};
use osfr_tools::soe::{Ack, CUMULATIVE_ACK, Codec, ReliableReceiver, variable_length};
use osfr_tools::soe_send::{ReliableSender, SendError, SenderConfig};

const QUEUE: usize = 1 << 19;
/// The actor of a wall (`housing_service/surfaces.rs`).
const WALLPAPER: u64 = 0x7e80_0000_4f05_1b52;

fn wrapped(inner: &[u8]) -> Vec<u8> {
    [&[5, 0, 1][..], &(inner.len() as u32).to_le_bytes(), inner].concat()
}

/// As a house of 400 pieces comes: its record, the pieces' records, their objects, and other
/// messages before, between and after. One object is longer than a group may be.
fn house() -> Vec<Vec<u8>> {
    let piece = |head: [u8; 4], n: u32, size: usize| {
        let mut inner = [&head[..], &n.to_le_bytes()].concat();
        inner.resize(size, (n % 100) as u8);
        wrapped(&inner)
    };
    let mut all = vec![wrapped(&[127, 0, 28, 0, 1]), wrapped(&[127, 0, 44, 0])];
    all.extend((0..400).map(|n| piece([127, 0, 40, 0], n, 227)));
    all.push(wrapped(&[127, 0, 43, 0]));
    all.extend((0..400).map(|n| piece([35, 0, 2, 0], n, if n == 7 { MOST_BYTES } else { 346 })));
    // A wallpaper's object and its colour, an open door, and something else.
    let wallpaper = |sub| wrapped(&[&[35, 0, sub, 0][..], &WALLPAPER.to_le_bytes(), &[1; 40]].concat());
    all.extend([wallpaper(2), wallpaper(46), piece([35, 0, 2, 0], 900, 346)]);
    all.extend([piece([35, 0, 8, 0], 900, 21), piece([127, 0, 51, 0], 7, 44), wrapped(&[129, 0, 32])]);
    all
}

struct Line(ReliableSender, ReliableReceiver, Codec, usize);

impl Line {
    fn new() -> Self {
        let codec = Codec::new(7, 3, true, 1 << 20).unwrap();
        let config = SenderConfig {
            datagram_limit: 512,
            window: 32,
            max_message: 1 << 20,
            max_queued_bytes: QUEUE,
            retry_ms: 250,
            max_retries: 2,
        };
        let sender = ReliableSender::new(codec.clone(), config).unwrap();
        Self(sender, ReliableReceiver::new(0, 1024, 1 << 20, 1 << 21).unwrap(), codec, 0)
    }

    /// Everything that is queued, as the client's program gets it, and the packets it took.
    fn arrives(&mut self) -> (Vec<Vec<u8>>, usize) {
        let (mut all, before) = (Vec::new(), self.3);
        while !self.0.is_idle() {
            all.extend(self.window());
        }
        (all, self.3 - before)
    }

    fn window(&mut self) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        for wire in self.0.poll(0).unwrap() {
            assert!(wire.len() <= 512);
            let packet = self.2.decode(&wire).unwrap();
            let sequence = u16::from_be_bytes([packet.payload[0], packet.payload[1]]);
            self.3 += 1;
            for message in self.1.receive(&packet).unwrap().messages {
                if message.starts_with(&[0, 25]) {
                    assert!(message.len() <= MOST_BYTES + 2, "{} bytes", message.len());
                    let mut rest = &message[2..];
                    while !rest.is_empty() {
                        let (size, head) = variable_length(rest).unwrap();
                        all.push(rest[head..head + size].to_vec());
                        rest = &rest[head + size..];
                    }
                } else {
                    all.push(message);
                }
            }
            self.0.acknowledge(&Ack { opcode: CUMULATIVE_ACK, sequence }.packet()).unwrap();
        }
        all
    }

    fn joined(messages: &[Vec<u8>]) -> Self {
        let (mut line, mut joined) = (Self::new(), Joined::default());
        messages.iter().for_each(|message| joined.queue(message, &mut line.0).unwrap());
        joined.finish(&mut line.0).unwrap();
        line
    }
}

#[test]
fn a_joined_house_arrives_as_the_same_messages_in_the_same_order() {
    let house = house();
    let mut plain = Line::new();
    house.iter().for_each(|message| plain.0.queue_message(message).unwrap());
    let ((alone, many), (joined, few)) = (plain.arrives(), Line::joined(&house).arrives());
    assert_eq!(alone, house);
    assert_eq!(joined, house);
    assert!(few * 4 < many * 3, "{few} packets instead of {many}");
}

#[test]
fn leaving_drops_furniture_that_waits_and_what_is_about_it() {
    let house = house();
    let mut line = Line::joined(&house);
    let mut arrived = line.window();
    line.0.forget_place();
    let zone = wrapped(&[31, 0]);
    line.0.queue_message(&zone).unwrap();
    let (rest, packets) = line.arrives();
    arrived.extend(rest);
    assert!(packets < 60, "{packets}");
    assert_eq!(arrived.pop(), Some(zone));
    // What did arrive is in order, and of the rest only furniture is missing.
    let mut left = arrived.iter().peekable();
    for message in &house {
        if left.next_if_eq(&message).is_none() {
            let dropped = matches!(message[7..], [127, 0, 40 | 51, 0, ..] | [35, 0, 2 | 8, 0, ..]);
            assert!(dropped && message.get(11..19) != Some(&WALLPAPER.to_le_bytes()[..]));
        }
    }
    assert!(left.next().is_none());
}

#[test]
fn leaving_gives_the_whole_queue_back() {
    // The longest message an empty queue takes.
    let mut empty = Line::new();
    let most = (1..QUEUE).rev().find(|&size| empty.0.queue_message(&vec![0; size]).is_ok()).unwrap();
    let mut line = Line::joined(&house());
    line.window();
    line.0.forget_place();
    line.arrives();
    assert_eq!(line.0.queue_message(&vec![0; most + 1]), Err(SendError::QueueFull));
    assert_eq!(line.0.queue_message(&vec![0; most]), Ok(()));
}
