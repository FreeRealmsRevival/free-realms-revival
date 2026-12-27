//! "Remove" beside a mod on the Mods page, and the question before it.
use super::*;
use osfr_launcher::mods::{self, Found};

const REMOVE: &str = "Remove";
const YES: &str = "Remove it";
const KEEP: &str = "Keep it";

fn name(found: &Found) -> &str {
    found.manifest.as_ref().map_or(&found.title, |manifest| &manifest.name)
}

/// What the player should know first. `ours`: a pack that the launcher can get again.
fn words(found: &Found, ours: bool) -> [&'static str; 3] {
    [
        "This deletes the mod's folder and everything in it from this computer.",
        if found.world || found.text + found.things > 0 {
            "In your own worlds it is then as if it were switched off. Its items, rides, house pieces and quests in progress are hidden, but they stay in the save. They come back when you add the same mod again."
        } else {
            "It only changes how the game looks and sounds. Your characters and worlds stay as they are."
        },
        if ours {
            "You can get it again on this page, under Made by this project."
        } else {
            "The launcher cannot bring this one back. Keep its .zip or a copy of its folder if you may want it again."
        },
    ]
}

impl Launcher {
    /// At the end of a mod's row.
    pub(crate) fn remove_button(&self, ui: &mut egui::Ui, found: &Found) -> bool {
        let Some(root) = &self.launcher_dir else { return false };
        if !mods::removable(found, &root.join("mods")) {
            return false;
        }
        let button = ui.add(egui::Button::new(RichText::new(REMOVE).size(14.0)));
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{REMOVE} {}", name(found))));
        theme::focus_outline(ui, &button);
        button.clicked()
    }

    /// Why nothing can be removed now.
    fn mods_in_use(&self) -> Option<&'static str> {
        if self.playing() {
            Some("Close the game first, then remove the mod.")
        } else if self.packs.busy() {
            Some("A pack is being downloaded. Wait until it is done, then remove the mod.")
        } else {
            None
        }
    }

    pub(crate) fn ask_to_remove(&mut self, found: Found) {
        match self.mods_in_use() {
            Some(why) => self.message = why.into(),
            None => self.modding.removing = Some(found),
        }
    }

    pub(crate) fn remove_mod_window(&mut self, ctx: &egui::Context) {
        let Some(found) = self.modding.removing.clone() else { return };
        let buttons = [(KEEP, 150.0, true), (YES, 150.0, true)];
        let ours = self.packs.has(&found);
        let pressed = self.dialog(ctx, "rd-remove-mod", Vec2::new(580.0, 400.0), "Remove this mod?", &buttons, |ui| {
            ui.label(RichText::new(name(&found)).size(18.0).strong().color(Color32::WHITE));
            for text in words(&found, ours) {
                ui.add_space(6.0);
                ui.label(RichText::new(text).color(Color32::WHITE));
            }
        });
        if pressed == Some(YES)
            && let Some(root) = self.launcher_dir.clone()
        {
            let done = self.mods_in_use().map_or_else(|| mods::remove(&found, &root), |why| Err(why.into()));
            self.message = done.map_or_else(|error| error, |()| format!("{} is removed.", name(&found)));
            self.open_mods();
        }
        if pressed.is_some() || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.modding.removing = None;
        }
    }
}

#[cfg(test)]
mod tests;
