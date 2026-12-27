//! The player's own head for the upper left corner, painted once for every change of clothes.
use crate::{
    cast::Cast,
    creator::{self, faces::Faces},
    gpu::Gpu,
    icons::Picture,
    scene::{Environment, Scene},
};
use freerealms_net::Actor;
use std::sync::Arc;

#[derive(Default)]
pub struct Portrait {
    look: Option<Box<Actor>>,
    /// It still waits for its body or its painter.
    due: bool,
    faces: Faces,
    light: Option<Environment>,
    /// The old one stays until the new one is painted.
    pub picture: Option<Arc<Picture>>,
}

impl Portrait {
    pub fn hear(&mut self, own: &Actor) {
        // Where they stand is no part of the look.
        let same = |old: &Actor| Actor { position: own.position, heading: own.heading, ..old.clone() } == *own;
        if !self.look.as_deref().is_some_and(same) {
            (self.look, self.due, self.faces) = (Some(Box::new(own.clone())), true, Faces::default());
        }
    }

    /// Once a frame in the world.
    pub fn update(&mut self, cast: &mut Cast, scene: &mut Scene, gpu: &Gpu, letters: &wgpu::BindGroup) {
        let Some(look) = self.look.as_deref().filter(|_| self.due) else { return drop(cast.posed()) };
        let painted = self.faces.get(look, false);
        if painted.is_some() {
            (self.picture, self.due, self.faces, self.light) = (painted, false, Faces::default(), None);
            return scene.put_easel_away();
        }
        self.faces.update(cast);
        if self.light.is_none() {
            self.light = creator::light(&cast.library);
        }
        self.faces.paint(scene, gpu, letters, self.light.as_ref());
    }
}
