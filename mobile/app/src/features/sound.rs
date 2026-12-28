//! What is heard: the place, everyone in it, and the two volumes the player sets.
use crate::{
    cheats,
    classic::{Socket, window::Frame},
    feature::{Entry, Feature, Game},
    hud::WHITE,
    icons::Icon,
    input::Mode,
    ui::{GAP, ROW, Spot, Ui},
};
use fr_sound::TALKING;
use freerealms_net::Event;
use glam::Vec2;

const GEAR: &str = "img6220800788711159595.dds";
const SCREEN: &str = "volumes";
/// (R) What always sounds, such as a fire, is asked about up to here. Few carry farther.
const EARSHOT: f32 = 60.0;

#[derive(Default)]
pub struct Sound {
    /// What was heard last, for the log.
    said: String,
    wait: f32,
}

impl Feature for Sound {
    fn name(&self) -> &'static str {
        "sound"
    }

    fn event(&mut self, game: &mut Game, event: &Event) {
        if matches!(event, Event::Zone(_)) {
            game.hear("UI_Area_Symbol");
        }
    }

    /// Last of all features: what they played in this frame begins with it.
    fn update(&mut self, game: &mut Game) {
        let (me, ears) = (game.me(), game.player.feet);
        let regions = game.world.into_iter().flat_map(|world| world.regions());
        for (key, place, sounds) in regions.flat_map(|region| &region.sounds) {
            if place.distance(ears) < EARSHOT {
                game.cast.sound.thing(*key, *place, sounds);
            }
        }
        game.cast.make_sounds(me, ears, game.desk.show_me);
        let fight = game.desk.modes.now().1 == Mode::Fight;
        game.cast.sound.update(game.dt, ears, game.desk.follow.yaw, fight);
        self.wait -= game.dt;
        if self.wait <= 0.0 {
            self.wait = 1.0;
            let now = game.cast.sound.summary();
            if now != self.said {
                log::debug!("{now}");
                self.said = now;
            }
        }
    }

    fn menu(&self) -> Option<Entry> {
        Some(Entry { label: "Settings", icon: Icon::file("icon_minigame_music_conducting_128.dds"), screen: SCREEN })
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        let gear = Icon::file(GEAR);
        if game.desk.calm() && ui.dock(Spot::Settings, "Settings", (Socket::Bare, Some(&gear)), (0, 0.0)) {
            game.open(SCREEN);
        }
    }

    fn screen(&mut self, game: &mut Game, _: &'static str, ui: &mut Ui) {
        let mut body = ui.window_in(&Frame::Crest(Icon::file(GEAR)), "Settings", Vec2::new(480.0, 370.0));
        let mut row = body.bottom(ROW);
        let always = game.input.guide.always();
        if ui.button(row.right(76.0), if always { "On" } else { "Off" }) {
            game.input.guide.set_always(!always);
        }
        ui.text(row, WHITE, "Always show the stick");
        let Some(mut volumes) = game.cast.sound.volumes() else {
            let mut row = body.top(ROW);
            row.right(row.size().x * 0.5);
            super::cheats::switch(game, ui, row);
            body.top(GAP);
            ui.paragraph(body, crate::ui::FAINT, "Sound isn't available here.");
            return;
        };
        if game.cast.sound.is_pulled() {
            let mut row = body.top(ROW);
            body.top(GAP);
            if ui.button(row.right(130.0), "Turn on") {
                game.cast.sound.aloud();
            }
            ui.text(row, WHITE, "Muted because your headphones were unplugged.");
        }
        let before = volumes;
        for (label, volume) in [("Music", &mut volumes.music), ("Sounds", &mut volumes.effects)] {
            let mut row = body.top(ROW);
            body.top(GAP);
            ui.text(row.left(80.0), WHITE, label);
            for (place, sign, step) in [(row.left(ROW), "-", -0.1), (row.right(ROW), "+", 0.1)] {
                if ui.button(place, sign) {
                    *volume += step;
                }
            }
            let bar = row.shrink(GAP);
            if let Some(drag) = ui.drag(bar) {
                *volume = (drag.at.x - bar.min.x) / bar.size().x.max(1.0);
            }
            // Whole steps of five, so that 0 and 100 are easy to hit.
            *volume = ((*volume * 20.0).round() / 20.0).clamp(0.0, 1.0);
            ui.bar(bar, *volume, [0.25, 0.6, 0.9, 1.0], &format!("{:.0}%", *volume * 100.0));
        }
        let mut row = body.top(ROW);
        if cheats::standing().is_some() {
            // A small phone has no room for one more row.
            let half = (row.size().x - 2.0 * GAP) * 0.42;
            super::cheats::switch(game, ui, row.right(half));
            row.right(2.0 * GAP);
        }
        if ui.button(row.right(76.0), if volumes.talking > 0.0 { "On" } else { "Off" }) {
            volumes.talking = if volumes.talking > 0.0 { 0.0 } else { TALKING };
        }
        ui.text(row, WHITE, "Talking sounds");
        if volumes != before {
            game.cast.sound.set_volumes(volumes);
            game.cast.sound.aloud();
        }
    }

    fn closed(&mut self, game: &mut Game, _: &'static str) {
        game.cast.sound.save_volumes();
    }
}
