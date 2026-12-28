//! The spoken lines of quest windows and battles (`tables/voices.json` of a mod). A window that opens
//! with a text that has a voice plays it, for the player who talks and nobody else, and a window that
//! closes ends it. In a battle, the line in a bubble is heard by everyone there. Every message to a
//! player goes through `Session::queue`, so windows and bubbles are seen there, whoever sent them.
//!
//! A line is a composite effect on the person who speaks: 35/41 plays it and 35/42 cuts it off. A
//! second one with the same tag would not be heard, so the first is always taken off before. So a player
//! hears one voice at a time, and it belongs to the newest text; only a warning in red is not cut off by
//! an ordinary bubble, which waits a moment for its turn.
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
/// (R) After its length, until a line that may not be cut off makes room for a bubble.
const PAUSE: Duration = Duration::from_millis(300);
/// (R) How much of the sound may be left when a bubble waits for its end. Its text is there at once, so not more.
const PATIENCE: Duration = Duration::from_secs(2);
/// (R) A bubble that has not had its turn this long after the line made room is not heard any more.
const LATE: Duration = Duration::from_millis(500);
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
    /// When the bodies go of those who were taken away in the last minute.
    going: BTreeMap<u64, Instant>,
    /// The last bubble that came before a warning was over.
    waiting: Option<Waiting>,
}

struct Waiting {
    actor: u64,
    text: u32,
    until: Instant,
}

struct Playing {
    actor: u64,
    text: u32,
    until: Instant,
    /// When the sound is over, and a bubble may follow a line it does not cut off.
    free: Instant,
    from: Place,
    said: Said,
}

/// Where a line was said, and what may cut it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    Window,
    Bubble,
    /// In red, as the battles show their warnings. (R) Only another one cuts it off, or a window.
    Warning,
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
        // Nobody walks away from a battle: its lines go on while the player runs about.
        self.zone != now.zone || !self.battle && (now.battle || moved > WALK_AWAY_M.powi(2))
    }
}

/// What a message to the player does to the window of a talk, or to somebody who speaks.
enum Window {
    Opens { actor: u64, text: u32 },
    Closes,
    /// A bubble over somebody's head (`chat::actor_say`).
    Speaks { actor: u64, text: u32, said: Said },
    /// An actor is drawn, perhaps once more, and a voice does not go over to the new one.
    Draws { actor: u64 },
    /// An actor goes, after this time. The client ends its voice with the body, so nothing is sent.
    Goes { actor: u64, after: Duration },
}

fn window(inner: &[u8]) -> Option<Window> {
    let opens = |actor: usize, text: usize| Some(Window::Opens { actor: le::u64(inner, actor)?, text: le::u32(inner, text)? });
    match inner.get(..4)? {
        [26, 0, 3, 0] => opens(12, 4),
        // An offer has its actor behind the reward (`npc::patch_npc_actor`) and speaks its first text.
        [49, 0, 1, 0] => opens(inner.len().checked_sub(14)?, 10),
        [49, 0, 13, 0] => opens(6, 18),
        [26, 0, 4 | 29, 0] => Some(Window::Closes),
        [15, 0, 4, 0] => {
            let red = inner.get(18..23)? == [1, 1, 0, 0, 0];
            let said = if red { Said::Warning } else { Said::Bubble };
            Some(Window::Speaks { actor: le::u64(inner, 4)?, text: le::u32(inner, 12)?, said })
        }
        [35, 0, 2, 0] => Some(Window::Draws { actor: le::u64(inner, 4)? }),
        [35, 0, 3, 0] => {
            let after = Duration::from_millis(le::u32(inner, 15).unwrap_or(0).into()); // only the graceful one has it
            Some(Window::Goes { actor: le::u64(inner, 6)?, after })
        }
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
                [self.close(), None]
            }
            Some(Window::Opens { actor, text }) => {
                self.page |= inner[0] == 26;
                self.closed = self.replaced.take();
                let actor = if actor == 0 { me } else { actor };
                if let Some(line) = self.playing.as_mut().filter(|line| (line.actor, line.text) == (actor, text)) {
                    line.said = Said::Window; // The same window, sent again, or a bubble that said it before.
                    return [None, None];
                }
                self.next(actor, text, Said::Window, voice, here, now)
            }
            Some(Window::Draws { actor }) => {
                self.going.remove(&actor);
                let again = self.playing.as_ref().is_some_and(|line| line.actor == actor);
                [if again { self.stop() } else { self.check(here, now) }, None]
            }
            Some(Window::Goes { actor, after }) => {
                // So that a warning nobody hears any more does not keep the others silent.
                self.going.retain(|_, gone| now < *gone + Duration::from_secs(60));
                self.going.insert(actor, now + after);
                if let Some(line) = self.playing.as_mut().filter(|line| line.actor == actor) {
                    line.until = line.until.min(now + after + SPARE);
                }
                [self.check(here, now), None]
            }
            Some(Window::Speaks { actor, text, said }) => {
                let over = self.check(here, now);
                if !here.battle || self.gone(actor).is_some_and(|gone| now >= gone) {
                    return [over, None];
                }
                if let Some(line) = self.playing.as_mut().filter(|line| (line.actor, line.text) == (actor, text)) {
                    // Many fights say a line in a bubble and then at once in red.
                    if line.said == Said::Bubble {
                        line.said = said;
                    }
                    return [over, None];
                }
                let free = self.playing.as_ref().and_then(|line| match line.said {
                    Said::Window => Some(line.free),
                    Said::Warning if said != Said::Warning => Some(line.free),
                    _ => None,
                });
                let busy = free.filter(|free| now < *free);
                // Another one's bubble without a voice, such as a chest's, leaves this line as it is.
                let silent = voice(text).is_none() && self.playing.as_ref().is_some_and(|line| line.actor != actor);
                if silent {
                    return [over, None];
                }
                if let Some(free) = busy {
                    if said == Said::Bubble && voice(text).is_some() && free <= now + PATIENCE + PAUSE {
                        self.waiting = Some(Waiting { actor, text, until: free + LATE });
                    }
                    return [over, None];
                }
                let [stop, start] = self.next(actor, text, said, voice, here, now);
                [over.or(stop), start]
            }
        }
    }

    /// When nobody hears this actor any more, if its body goes.
    fn gone(&self, actor: u64) -> Option<Instant> {
        self.going.get(&actor).map(|gone| *gone + SPARE)
    }

    /// The bubble that waited has its turn, if it did not wait too long.
    fn turn(&mut self, voice: impl Fn(u32) -> Option<u32>, here: Place, now: Instant) -> [Option<Vec<u8>>; 2] {
        let Some(waiting) = &self.waiting else { return [None, None] };
        let &Waiting { actor, text, until } = waiting;
        if now > until || !here.battle || self.going.get(&actor).is_some_and(|gone| now >= *gone) {
            self.waiting = None;
        } else if self.playing.as_ref().is_none_or(|line| now >= line.free) {
            return self.next(actor, text, Said::Bubble, voice, here, now);
        }
        [None, None]
    }

    /// The window is closed, and its line ends. Nobody closes a bubble.
    fn close(&mut self) -> Option<Vec<u8>> {
        self.playing.as_ref().filter(|line| line.said == Said::Window)?;
        self.stop()
    }

    /// The line that is heard ends, and the one of `text` begins if it has a voice.
    fn next(&mut self, actor: u64, text: u32, said: Said, voice: impl Fn(u32) -> Option<u32>, here: Place, now: Instant) -> [Option<Vec<u8>>; 2] {
        self.waiting = None;
        let stop = self.stop();
        let start = voice(text).map(|ms| {
            let over = now + Duration::from_millis(ms.into());
            let gone = self.gone(actor).filter(|_| said != Said::Window);
            let until = gone.map_or(over + SPARE, |gone| gone.min(over + SPARE));
            self.playing = Some(Playing { actor, text, until, free: over + PAUSE, from: here, said });
            effect_packets::encode_add_composite_effect(actor, TAG, text as i32, actor)
        });
        [stop, start]
    }

    /// A message of the player: an answer, an accept, a "Thanks!" or a closed window ends the line.
    fn heard(&mut self, inner: &[u8], now: Instant) -> Option<Vec<u8>> {
        match inner.get(..4)? {
            [26, 0, 6, 0] | [49, 0, 2 | 14, 0] => self.close(),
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
                self.close()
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
        if self.voice.playing.is_none() && self.voice.waiting.is_none() {
            return Ok(());
        }
        let (gateway, here, now) = (&self.gateway, Place::of(&self.gateway), Instant::now());
        let over = self.voice.check(here, now);
        let voice = |text| gateway.gameplay()?.voice_ms(text);
        let [stop, start] = self.voice.turn(voice, here, now);
        for message in [over, stop, start].into_iter().flatten() {
            self.queue_shared_message(&wrap_application(&message))?;
        }
        Ok(())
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
    fn in_a_battle_the_newest_bubble_is_heard_and_a_warning_is_not_cut_off() {
        let now = Instant::now();
        let battle = Place { battle: true, ..HERE };
        let bubble = |actor: u64, text: u32, red: bool| {
            let colour: [u8; 7] = if red { [0, 1, 1, 1, 0, 0, 0] } else { [0, 1, 0, 0, 0, 0, 0] };
            [&[15, 0, 4, 0][..], &actor.to_le_bytes(), &text.to_le_bytes(), &colour, &[0; 20]].concat()
        };
        let mut line = VoiceLine::default();
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_001, false), HERE, now), [None, None], "only in a battle");
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_001, false), battle, now), [None, on(7_000_001)]);
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_001, false), battle, now), [None, None], "said again");
        assert_eq!(send(&mut line, &[26, 0, 4, 0], battle, now), [None, None], "a window closes");
        assert_eq!(line.heard(&[26, 0, 4, 0], now), None);
        // The same words in red right after the bubble, and in a window after that.
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_001, true), battle, now), [None, None]);
        assert_eq!(send(&mut line, &bubble(5, 7_000_003, false), battle, now), [None, None], "it is a warning now");
        assert_eq!(send(&mut line, &talk(7_000_001), battle, now), [None, None]);
        assert_eq!(send(&mut line, &[26, 0, 4, 0], battle, now), [off(), None], "a window's line ends with it");
        send(&mut line, &bubble(NPC, 7_000_001, false), battle, now);
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_002, true), battle, now), [off(), on(7_000_002)]);
        assert_eq!(send(&mut line, &bubble(5, 7_000_003, false), battle, now), [None, None], "a warning goes on");
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_004, true), battle, now), [off(), on(7_000_004)], "the next warning");
        assert_eq!(send(&mut line, &bubble(5, 500, true), battle, now), [None, None], "another one, without a voice");
        assert_eq!(send(&mut line, &bubble(NPC, 500, true), battle, now), [off(), None], "one without a voice");
        // Over by now, so the bubble is heard.
        send(&mut line, &bubble(NPC, 7_000_002, true), battle, now);
        let later = now + Duration::from_secs(23);
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_001, false), battle, later), [off(), on(7_000_001)]);
        // The player runs about, the actor is drawn again, the battle is left.
        let far = Place { position: [90.0, 0.0, 0.0], ..battle };
        assert_eq!(line.check(far, later), None);
        let drawn = |actor: u64| [&[35, 0, 2, 0][..], &actor.to_le_bytes(), &[0; 60]].concat();
        assert_eq!(send(&mut line, &drawn(5), battle, later), [None, None]);
        assert_eq!(send(&mut line, &drawn(NPC), battle, later), [off(), None]);
        // A warning goes on while the body is there, and holds nobody up after that.
        send(&mut line, &bubble(NPC, 7_000_002, true), battle, later);
        let gone = [&[35, 0, 3, 0, 1, 0][..], &NPC.to_le_bytes(), &[1], &3_000_u32.to_le_bytes(), &[0; 12]].concat();
        assert_eq!(send(&mut line, &gone, battle, later), [None, None]);
        assert_eq!(send(&mut line, &bubble(5, 7_000_003, false), battle, later + Duration::from_secs(4)), [None, None]);
        assert_eq!(send(&mut line, &bubble(5, 7_000_003, false), battle, later + Duration::from_secs(6)), [off(), Some(effect_packets::encode_add_composite_effect(5, TAG, 7_000_003, 5))]);
        // The same for a warning after that. Nobody hears one whose speaker is gone, until it is drawn again.
        let later = later + Duration::from_secs(20);
        send(&mut line, &gone, battle, later);
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_002, true), battle, later), [Some(effect_packets::encode_remove_composite_effect(5, TAG)), on(7_000_002)]);
        assert_eq!(line.check(battle, later + Duration::from_secs(4)), None);
        assert_eq!(line.check(battle, later + Duration::from_secs(5)), off());
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_002, true), battle, later + Duration::from_secs(5)), [None, None]);
        send(&mut line, &drawn(NPC), battle, later + Duration::from_secs(6));
        assert_eq!(send(&mut line, &bubble(NPC, 7_000_002, true), battle, later + Duration::from_secs(6)), [None, on(7_000_002)]);
        let later = later + Duration::from_secs(60);
        send(&mut line, &bubble(NPC, 7_000_001, false), battle, later);
        assert_eq!(line.check(Place { zone: 9, ..HERE }, later), off());
    }

    #[test]
    fn a_bubble_waits_a_moment_until_a_warning_is_over() {
        let now = Instant::now();
        let at = |ms: u64| now + Duration::from_millis(ms);
        let battle = Place { battle: true, ..HERE };
        let say = |line: &mut VoiceLine, text: u32, red: u8, ms: u64| {
            let bubble = [&[15, 0, 4, 0][..], &NPC.to_le_bytes(), &text.to_le_bytes(), &[0, 1, red, red, 0, 0, 0], &[0; 20]].concat();
            send(line, &bubble, battle, at(ms))
        };
        let turn = |line: &mut VoiceLine, here: Place, ms: u64| line.turn(|_| Some(20_000), here, at(ms));
        let warned = || {
            let mut line = VoiceLine::default();
            assert_eq!(say(&mut line, 7_000_001, 1, 0), [None, on(7_000_001)]);
            line
        };
        let mut line = warned();
        say(&mut line, 7_000_002, 0, 10_000);
        assert_eq!(turn(&mut line, battle, 20_300), [None, None], "it came too early to wait");
        say(&mut line, 7_000_002, 0, 17_999);
        assert!(line.waiting.is_none());
        say(&mut line, 7_000_002, 0, 18_000);
        assert!(line.waiting.is_some(), "two seconds of the sound are left");
        for text in [7_000_002, 7_000_003] {
            assert_eq!(say(&mut line, text, 0, 18_500), [None, None]);
        }
        assert_eq!(turn(&mut line, battle, 20_200), [None, None]);
        assert_eq!(turn(&mut line, battle, 20_300), [off(), on(7_000_003)], "the last one that waits");
        assert_eq!(turn(&mut line, battle, 20_400), [None, None], "only once");
        // The sound is over, so nobody has to wait, and the next warning is the newest.
        assert_eq!(say(&mut warned(), 7_000_002, 0, 20_300), [off(), on(7_000_002)]);
        let mut line = warned();
        say(&mut line, 7_000_002, 0, 19_000);
        assert_eq!(say(&mut line, 7_000_004, 1, 19_500), [off(), on(7_000_004)]);
        assert_eq!(turn(&mut line, battle, 20_300), [None, None]);
        // The battle is left, the tick comes late, the speaker is gone.
        let gone = [&[35, 0, 3, 0, 1, 0][..], &NPC.to_le_bytes(), &[0; 17]].concat();
        for (here, ms, leaves) in [(HERE, 20_300, false), (battle, 21_100, false), (battle, 20_500, true)] {
            let mut line = warned();
            say(&mut line, 7_000_002, 0, 19_000);
            if leaves {
                send(&mut line, &gone, battle, at(19_100));
            }
            assert_eq!(turn(&mut line, here, ms), [None, None]);
            assert!(line.waiting.is_none());
        }
    }

    #[test]
    fn short_messages_open_nothing() {
        let (mut line, now) = (VoiceLine::default(), Instant::now());
        for short in [&[49, 0, 1, 0][..], &[49, 0, 13, 0, 0], &[26, 0, 3, 0, 1], &[15, 0, 4, 0, 9], &[35, 0, 2, 0], &[35, 0, 3, 0, 1, 0, 7], &[26], &[]] {
            assert_eq!(send(&mut line, short, HERE, now), [None, None]);
            assert_eq!(line.heard(short, now), None);
        }
    }
}
