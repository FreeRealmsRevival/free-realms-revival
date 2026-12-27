//! The spoken lines of quest windows (`tables/voices.json` of a mod). A window that opens with a
//! text that has a voice plays it, for the player who talks and nobody else, and a window that
//! closes ends it. Every message to a player goes through `Session::queue`, so the windows are seen
//! there, whoever opened them.
//!
//! A line is a composite effect on the person who speaks: 35/41 plays it and 35/42 cuts it off. A
//! second one with the same tag would not be heard, so the first is always taken off before.
use super::*;
use osfr_tools::{abilities::effect_packets, le};
use std::time::Duration;

/// The one tag of spoken lines. Buffs and world effects have 1.0e9 to 2.0e9
/// (`consumable_effects`), pets 2.1e9 and up (`pets.json`), and all others small numbers.
const TAG: i32 = 2_050_000_000;
/// (R) How far a player walks from where the talk began before it stops: the reach of a talk.
const WALK_AWAY_M: f32 = 12.0;
/// (R) After its length, for a line that started late.
const SPARE: Duration = Duration::from_secs(2);
/// (R) How soon the client answers our 26/4 with its own (`00aa0870`, `009f6890`). That one is no
/// player who closes the window, which may show the next page by now.
const ECHO: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct VoiceLine {
    playing: Option<Playing>,
    /// A page of a talk (26/3) is open. A quest window over it does not close it.
    page: bool,
    /// When we closed such a page. The client's answer to that matters only if a next window follows.
    replaced: Option<Instant>,
    /// The same, and the next page or offer is there: the client's answer is still to come.
    closed: Option<Instant>,
}

struct Playing {
    actor: u64,
    text: u32,
    until: Instant,
    from: Place,
}

/// Where the player is, as far as a talk depends on it.
#[derive(Clone, Copy)]
struct Place {
    zone: u32,
    position: [f32; 3],
    battle: bool,
}

impl Place {
    fn of(gateway: &Gateway) -> Self {
        let state = gateway.state();
        Self { zone: state.zone_id, position: state.position, battle: gateway.in_encounter() }
    }

    fn left_for(self, now: Self) -> bool {
        let moved: f32 = self.position.iter().zip(now.position).map(|(a, b)| (a - b).powi(2)).sum();
        self.zone != now.zone || (now.battle && !self.battle) || moved > WALK_AWAY_M.powi(2)
    }
}

/// What a message to the player does to the window of a talk.
enum Window {
    Opens { actor: u64, text: u32 },
    Closes,
}

fn window(inner: &[u8]) -> Option<Window> {
    let opens = |actor: usize, text: usize| Some(Window::Opens { actor: le::u64(inner, actor)?, text: le::u32(inner, text)? });
    match inner.get(..4)? {
        [26, 0, 3, 0] => opens(12, 4),
        // An offer has its actor behind the reward (`npc::patch_npc_actor`) and speaks its first text.
        [49, 0, 1, 0] => opens(inner.len().checked_sub(14)?, 10),
        [49, 0, 13, 0] => opens(6, 18),
        [26, 0, 4 | 29, 0] => Some(Window::Closes),
        _ => None,
    }
}

impl VoiceLine {
    fn stop(&mut self) -> Option<Vec<u8>> {
        let line = self.playing.take()?;
        Some(effect_packets::encode_remove_composite_effect(line.actor, TAG))
    }

    /// The end of a line that is over, or whose player went away.
    fn check(&mut self, here: Place, now: Instant) -> Option<Vec<u8>> {
        self.playing.as_ref().filter(|line| now >= line.until || line.from.left_for(here))?;
        self.stop()
    }

    /// A message goes to the player: what goes out before it, and after it.
    fn sent(&mut self, inner: &[u8], voice: impl Fn(u32) -> Option<u32>, here: Place, me: u64, now: Instant) -> [Option<Vec<u8>>; 2] {
        match window(inner) {
            None => [self.check(here, now), None],
            Some(Window::Closes) => {
                self.replaced = (inner[2] == 4 && self.page).then_some(now);
                self.page = false;
                self.closed = None;
                [self.stop(), None]
            }
            Some(Window::Opens { actor, text }) => {
                self.page |= inner[0] == 26;
                self.closed = self.replaced.take();
                let actor = if actor == 0 { me } else { actor };
                if self.playing.as_ref().is_some_and(|line| (line.actor, line.text) == (actor, text)) {
                    return [None, None]; // The same window, sent again.
                }
                let stop = self.stop();
                let start = voice(text).map(|ms| {
                    let until = now + Duration::from_millis(ms.into()) + SPARE;
                    self.playing = Some(Playing { actor, text, until, from: here });
                    effect_packets::encode_add_composite_effect(actor, TAG, text as i32, actor)
                });
                [stop, start]
            }
        }
    }

    /// A message of the player: an answer, an accept, a "Thanks!" or a closed window ends the line.
    fn heard(&mut self, inner: &[u8], now: Instant) -> Option<Vec<u8>> {
        match inner.get(..4)? {
            [26, 0, 6, 0] | [49, 0, 2 | 14, 0] => self.stop(),
            // A new talk is no next page.
            [26, 0, 8 | 10, 0] => {
                self.replaced = None;
                None
            }
            [26, 0, 4, 0] => {
                self.replaced = None;
                if self.closed.take().is_some_and(|closed| now.duration_since(closed) < ECHO) {
                    return None;
                }
                self.page = false;
                self.stop()
            }
            _ => None,
        }
    }
}

impl Session {
    /// See [`VoiceLine::sent`]. `inner` is a message that is about to be queued.
    pub(super) fn voice_around(&mut self, inner: Option<&[u8]>) -> [Option<Vec<u8>>; 2] {
        let Some(inner) = inner.filter(|inner| self.voice.playing.is_some() || window(inner).is_some()) else {
            return [None, None];
        };
        let gateway = &self.gateway;
        let voice = |text| gateway.gameplay()?.voice_ms(text);
        self.voice.sent(inner, voice, Place::of(gateway), gateway.state().guid, Instant::now())
    }

    pub(super) fn voice_heard(&mut self, messages: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
        for inner in messages.iter().filter_map(|message| message.get(7..)) {
            if let Some(stop) = self.voice.heard(inner, Instant::now()) {
                self.queue_shared_message(&wrap_application(&stop))?;
            }
        }
        Ok(())
    }

    pub(super) fn voice_tick(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.voice.playing.is_none() {
            return Ok(());
        }
        match self.voice.check(Place::of(&self.gateway), Instant::now()) {
            Some(stop) => self.queue_shared_message(&wrap_application(&stop)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Place = Place { zone: 0, position: [0.0; 3], battle: false };
    const NPC: u64 = 77;

    fn talk(text: u32) -> Vec<u8> {
        [&[26, 0, 3, 0][..], &text.to_le_bytes(), &[0; 4], &NPC.to_le_bytes(), &[0; 40]].concat()
    }

    fn send(line: &mut VoiceLine, inner: &[u8], here: Place, now: Instant) -> [Option<Vec<u8>>; 2] {
        line.sent(inner, |text| (text >= 7_000_000).then_some(20_000), here, 5, now)
    }

    fn offer(text: u32) -> Vec<u8> {
        let mut offer = [&[49, 0, 1, 0, 0, 0][..], &9_u32.to_le_bytes(), &text.to_le_bytes(), &[0; 100]].concat();
        let at = offer.len() - 14;
        offer[at..at + 8].copy_from_slice(&NPC.to_le_bytes());
        offer
    }

    fn off() -> Option<Vec<u8>> {
        Some(effect_packets::encode_remove_composite_effect(NPC, TAG))
    }

    fn on(text: i32) -> Option<Vec<u8>> {
        Some(effect_packets::encode_add_composite_effect(NPC, TAG, text, NPC))
    }

    #[test]
    fn each_window_plays_its_own_line_and_takes_the_last_one_off_first() {
        let (mut line, now) = (VoiceLine::default(), Instant::now());
        assert_eq!(send(&mut line, &talk(7_000_001), HERE, now), [None, on(7_000_001)]);
        assert_eq!(send(&mut line, &talk(7_000_001), HERE, now), [None, None], "sent again");
        assert_eq!(send(&mut line, &talk(7_000_002), HERE, now), [off(), on(7_000_002)]);
        assert_eq!(send(&mut line, &talk(500), HERE, now), [off(), None], "a text without a voice");
        // An offer and the thanks at the end.
        assert_eq!(send(&mut line, &offer(7_000_003), HERE, now), [None, on(7_000_003)]);
        let end = [&[49, 0, 13, 0, 0, 0][..], &NPC.to_le_bytes(), &9_u32.to_le_bytes(), &7_000_004_u32.to_le_bytes(), &[0; 77]].concat();
        assert_eq!(send(&mut line, &end, HERE, now), [off(), on(7_000_004)]);
        assert_eq!(send(&mut line, &[26, 0, 4, 0], HERE, now), [off(), None]);
        assert_eq!(send(&mut line, &[26, 0, 4, 0], HERE, now), [None, None]);
    }

    #[test]
    fn a_line_stops_when_the_player_answers_closes_or_leaves() {
        let now = Instant::now();
        let playing = || {
            let mut line = VoiceLine::default();
            send(&mut line, &talk(7_000_001), HERE, now);
            line
        };
        for answer in [[26, 0, 6, 0], [26, 0, 4, 0], [49, 0, 2, 0], [49, 0, 14, 0]] {
            assert_eq!(playing().heard(&answer, now), off(), "{answer:?}");
        }
        assert_eq!(playing().heard(&[26, 0, 8, 0], now), None);
        let near = Place { position: [3.0, 0.0, 4.0], ..HERE };
        assert_eq!(playing().check(near, now), None);
        for gone in [Place { zone: 9, ..HERE }, Place { battle: true, ..HERE }, Place { position: [0.0, 0.0, 12.5], ..HERE }] {
            assert_eq!(playing().check(gone, now), off());
            // Before the message that takes the player away.
            assert_eq!(send(&mut playing(), &[1, 2, 3, 4], gone, now), [off(), None]);
        }
        assert_eq!(playing().check(HERE, now + Duration::from_secs(21)), None);
        assert_eq!(playing().check(HERE, now + Duration::from_secs(23)), off());
    }

    #[test]
    fn the_clients_answer_to_our_own_close_does_not_stop_the_next_page() {
        let (mut line, now) = (VoiceLine::default(), Instant::now());
        let next = |line: &mut VoiceLine| {
            send(line, &talk(500), HERE, now);
            line.heard(&[26, 0, 6, 0], now);
            send(line, &[26, 0, 4, 0], HERE, now);
            send(line, &talk(7_000_001), HERE, now);
        };
        next(&mut line);
        assert_eq!(line.heard(&[26, 0, 4, 0], now), None);
        assert_eq!(line.heard(&[26, 0, 4, 0], now), off(), "the player closes it");
        // After a hand-in our close has no page to hide, and a new talk is no next page.
        let end = [&[49, 0, 13, 0, 0, 0][..], &NPC.to_le_bytes(), &[0; 80]].concat();
        for before in [end, talk(500)] {
            send(&mut line, &before, HERE, now);
            send(&mut line, &[26, 0, 4, 0], HERE, now);
            line.heard(&[26, 0, 8, 0], now);
            send(&mut line, &talk(7_000_001), HERE, now);
            assert_eq!(line.heard(&[26, 0, 4, 0], now), off());
        }
        next(&mut line);
        assert_eq!(line.heard(&[26, 0, 4, 0], now + ECHO), off(), "too late for an answer to ours");
    }

    #[test]
    fn the_next_offer_after_thanks_over_an_open_talk_keeps_its_voice() {
        let now = Instant::now();
        for text in [500, 7_000_001] {
            let mut line = VoiceLine::default();
            send(&mut line, &talk(text), HERE, now);
            line.heard(&[26, 0, 6, 0], now);
            let end = [&[49, 0, 13, 0, 0, 0][..], &NPC.to_le_bytes(), &[0; 80]].concat();
            send(&mut line, &end, HERE, now);
            line.heard(&[49, 0, 14, 0], now);
            send(&mut line, &[26, 0, 4, 0], HERE, now);
            assert_eq!(send(&mut line, &offer(7_000_003), HERE, now), [None, on(7_000_003)]);
            assert_eq!(line.heard(&[26, 0, 4, 0], now), None, "the client's answer to our close");
            assert_eq!(line.heard(&[49, 0, 2, 0], now), off());
        }
    }

    #[test]
    fn short_messages_open_nothing() {
        let (mut line, now) = (VoiceLine::default(), Instant::now());
        for short in [&[49, 0, 1, 0][..], &[49, 0, 13, 0, 0], &[26, 0, 3, 0, 1], &[26], &[]] {
            assert_eq!(send(&mut line, short, HERE, now), [None, None]);
            assert_eq!(line.heard(short, now), None);
        }
    }
}
