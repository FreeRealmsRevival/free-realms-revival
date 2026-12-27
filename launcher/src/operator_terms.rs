//! Whoever opens a world to others accepts the terms for running a server first: here for the Host page, and in
//! `freerealms-server` for a server without a window. Both use `server/operator-terms.txt`, and `savesync` knows its
//! rules. The gateway and the login service do not look at it, so nothing may be hosted without [`Launcher::may_host`].
//! Playing alone never asks.
use super::*;
use savesync::operator_terms as terms;

const ACCEPT: &str = "I accept the server terms";
const WHY: &str = "Accept the server terms first. Then you can host.";

impl Launcher {
    fn read_operator_terms(&self) -> Result<bool, String> {
        let root = self.launcher_dir.as_ref().ok_or("Could not find the launcher's folder.")?;
        terms::accepted(&root.join("server")).map_err(|error| format!("Could not read whether you accepted the server terms: {error}"))
    }

    fn write_operator_terms(&self, accepted: bool) -> Result<bool, String> {
        let folder = self.launcher_dir.as_ref().ok_or("Could not find the launcher's folder.")?.join("server");
        let done = std::fs::create_dir_all(&folder).and_then(|()| terms::write(&folder, accepted));
        done.map(|()| accepted).map_err(|error| format!("Could not save your answer to the server terms: {error}"))
    }

    /// Before every start that others can reach. If the terms are new or were never accepted, the Host page shows them.
    pub(crate) fn may_host(&mut self) -> bool {
        let read = self.read_operator_terms();
        let accepted = read == Ok(true);
        self.operator_terms = Some(read);
        if !accepted {
            self.admin_page = false;
            self.settings_page = false;
            self.servers_page = false;
            self.modding.page = false;
            self.problem.page = false;
            self.host_page = true;
            self.message = "Read the server terms here and accept them to host. To play alone, choose Just me.".into();
        }
        accepted
    }

    /// What the page knows. It looks once; a start looks again.
    pub(crate) fn operator_terms_accepted(&mut self) -> bool {
        if self.operator_terms.is_none() {
            self.operator_terms = Some(self.read_operator_terms());
        }
        self.operator_terms == Some(Ok(true))
    }

    /// Beside the box, which is above HOST & PLAY until it is ticked, and then below the settings.
    pub(crate) fn operator_terms_text(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Before others can join").font(theme::display(18.0)).color(Color32::WHITE));
        for text in terms::SUMMARY {
            ui.label(RichText::new(text).color(Color32::WHITE));
            ui.add_space(4.0);
        }
    }

    /// The box is ticked by a person and nobody else. While a realm runs it stays as it was at the start.
    pub(crate) fn operator_terms_box(&mut self, ui: &mut egui::Ui) {
        let before = self.operator_terms_accepted();
        let mut accepted = before;
        ui.add_enabled(self.local.is_none(), egui::Checkbox::new(&mut accepted, RichText::new(ACCEPT).strong().color(Color32::WHITE)));
        ui.hyperlink_to("Read all of the terms", terms::ADDRESS);
        if accepted != before {
            self.operator_terms = Some(self.write_operator_terms(accepted));
        }
        let news = match &self.operator_terms {
            Some(Err(error)) => error.as_str(),
            Some(Ok(true)) => return,
            _ => WHY,
        };
        ui.label(RichText::new(news).color(Color32::from_rgb(255, 236, 160)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use redesign::update_popup_tests::{caption, frame_at};

    #[test]
    fn a_world_opens_to_others_only_after_the_terms_were_ticked() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = Launcher::new(&cc, None, false, Rc::new(Cell::new(false)), false, Some(1.0)).unwrap();
        let root = std::env::temp_dir().join(format!("osfr-operator-terms-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        app.launcher_update = None;
        app.launcher_dir = Some(root.clone());
        app.age.answer = Some(osfr_launcher::age::Answer { allowed: true, day: (2026, 12, 23) });
        app.host_address = Some(std::net::IpAddr::from([192, 0, 2, 7]));
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        app.release = ReleaseSource { api_url: format!("http://{closed}/latest"), download_base: format!("http://{closed}/download"), ..Default::default() };
        let look = |app: &mut Launcher| (0..3).map(|_| frame_at(&ctx, app, vec![], Vec2::new(940.0, 790.0))).last().unwrap();
        let file = root.join("server/operator-terms.txt");
        // Hosting saved from before the update: the page and its empty box, and nothing starts.
        app.host = true;
        app.play_locally();
        assert!(app.host_page && app.server_job.is_none() && app.pending_local.is_none());
        let small = (0..3).map(|_| frame_at(&ctx, &mut app, vec![], Vec2::new(800.0, 600.0))).last().unwrap();
        assert!(caption(&small, ACCEPT).is_some(), "also in the smallest window");
        let view = look(&mut app);
        assert!(!file.exists(), "nobody ticked it");
        assert!(caption(&view, ACCEPT).is_some() && caption(&view, WHY).is_some(), "the box and why nothing starts");
        for accepted in [true, false] {
            let pos = caption(&look(&mut app), ACCEPT).unwrap().center();
            for pressed in [true, false] {
                let button = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                frame_at(&ctx, &mut app, vec![egui::Event::PointerMoved(pos), button], Vec2::new(940.0, 790.0));
            }
            assert_eq!(terms::accepted(&root.join("server")).unwrap(), accepted);
            assert_eq!(app.may_host(), accepted);
        }
        // Alone it never asks.
        (app.host, app.host_page) = (false, false);
        app.play_locally();
        assert!(!app.host_page && app.server_job.is_some());
        if let Some(job) = &app.server_job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        while app.server_job.is_some() {
            std::thread::sleep(Duration::from_millis(10));
            app.poll_server();
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
