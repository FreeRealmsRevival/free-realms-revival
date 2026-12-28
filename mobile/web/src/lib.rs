//! The demo in a web page: the native client's own drawing, bodies and walking (its files, taken by
//! path), the server's own rules for quests, fights and rewards (`world.rs`), and nothing of the
//! original game. See README.md.
pub mod island;
pub mod world;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod paint;

// The client's files, as they are.
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/actor.rs"]
mod actor;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/gpu.rs"]
mod gpu;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/ground.rs"]
mod ground;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/library.rs"]
mod library;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/pace.rs"]
mod pace;
#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
#[path = "../../app/src/scene.rs"]
mod scene;

/// What those files name of the parts that the demo leaves out: only the shapes of the data.
#[cfg(target_arch = "wasm32")]
mod cast {
    #[derive(Default)]
    pub struct Motion {
        pub base: Option<String>,
        pub once: Option<String>,
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
mod effects {
    use crate::scene::EffectQuad;
    use std::{ops::Range, sync::Arc};

    pub struct Standing {
        pub key: u64,
        pub place: glam::Mat4,
        pub rows: Vec<fr_assets::effects::Row>,
        /// The demo has no furniture.
        pub on: Option<()>,
    }

    #[derive(Default)]
    pub struct Drawn {
        pub quads: Vec<EffectQuad>,
        pub runs: Vec<(Range<u32>, Arc<wgpu::BindGroup>, fr_assets::effects::Blend)>,
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
mod hud {
    use crate::{icons::Picture, scene::HudVertex};
    use glam::Vec2;
    use std::{ops::Range, sync::Arc};

    #[derive(Clone, Copy)]
    pub struct Rect {
        pub min: Vec2,
        pub max: Vec2,
    }

    #[derive(Clone)]
    pub struct Run {
        pub vertices: Range<u32>,
        pub picture: Option<Arc<Picture>>,
        pub clip: Option<Rect>,
    }

    /// The page's own elements are the demo's interface, so this stays empty.
    #[derive(Default, Clone)]
    pub struct Layer {
        pub vertices: Vec<HudVertex>,
        pub runs: Vec<Run>,
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
mod icons {
    pub struct Picture {
        pub group: wgpu::BindGroup,
        pub aspect: f32,
    }
}

#[cfg(target_arch = "wasm32")]
mod stage {
    use crate::{icons::Picture, scene::PaintVertex};
    use std::{ops::Range, sync::Arc};

    #[derive(Default)]
    pub struct Paint {
        pub vertices: Vec<PaintVertex>,
        pub runs: Vec<(Range<u32>, Option<Arc<Picture>>)>,
    }
}
