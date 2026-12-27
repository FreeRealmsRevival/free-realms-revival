//! What of the original's two bars and of its chat corner belongs to the app itself: the menu, the way out, and
//! the corner's triangle and masks.
use super::*;
use crate::{classic::Socket, ui::Spot};

const TREE: &str = "img7070878317473001703.dds";
const CLOSE: &str = "img16890412702605202278.dds";
const CROSS: &str = "img6059153550170124511.dds";
pub(super) const MASKS: &str = "img895020700399450698.dds";
const FOLD: [&str; 2] = ["img18000254582208453007.dds", "img12364214902522344112.dds"];

impl App {
    /// Who drives or plays has no bar, but still a way to the menu.
    pub(super) fn corner_menu(&mut self, ui: &mut Ui) {
        if self.entries().is_empty() || self.desk.bars() || self.desk.screens.beside() {
            return;
        }
        let place = ui.slot(Edge::TopRight, Vec2::splat(ROW));
        if ui.touch(place, "Menu", |ui, _| ui.icon(place.shrink(2.0), &Icon::file(TREE))) {
            self.desk.screens.open(MENU);
        }
    }

    pub(super) fn bars(&mut self, ui: &mut Ui) {
        if self.entries().is_empty() || !self.desk.bars() {
            return;
        }
        if ui.dock(Spot::Menu, "Menu", (Socket::Bare, Some(&Icon::file(TREE))), (0, 0.0)) {
            self.desk.screens.open(MENU);
        }
        if self.desk.calm() && self.config.asks {
            if ui.dock(Spot::Leave, "World", (Socket::Bare, Some(&Icon::file(CLOSE))), (0, 0.0)) {
                self.world_wanted = true;
            }
            let place = ui.last_spot();
            ui.icon(Rect::around(place.center(), Vec2::splat(17.0)), &Icon::file(CROSS));
        }
        if !self.desk.calm() {
            return;
        }
        let (fold, masks) = (ui.corner(0), ui.corner(2));
        ui.hold(Rect { min: fold.min, max: masks.max });
        let file = FOLD[usize::from(self.quiet)];
        if ui.touch(fold, if self.quiet { "Show chat bubbles" } else { "Hide chat bubbles" }, |ui, _| ui.icon(fold.shrink(4.0), &Icon::file(file))) {
            self.quiet = !self.quiet;
        }
        if ui.touch(masks, "Dance", |ui, _| ui.icon(masks.shrink(2.0), &Icon::file(MASKS))) {
            self.dance = true;
        }
    }
}
