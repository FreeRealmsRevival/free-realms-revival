//! The demo as the page sees it: a picture for each frame, and in return what the page writes over it.
use crate::{
    actor::{self, Character, Player, Wish},
    cast::Motion,
    effects::Drawn,
    gpu::{Gpu, Options},
    ground::{self, Ground},
    hud::Layer,
    island,
    library::{Library, Look},
    paint,
    pace::Pace,
    scene::{self, Camera, Environment, Frame, Instance, PaintVertex, Scene, Sphere, Terrain},
    stage::Paint,
    world::{self, Told, World},
};
use fr_assets::{Packs, terrain::Lamp};
use freerealms_net::{Event, wire::combat};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use serde::Serialize;
use std::{
    collections::VecDeque,
    f32::consts::PI,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};
use wasm_bindgen::prelude::*;

const SWEEP: [&str; 2] = ["com_h2h_attack_01", "com_h2h_attack_02"];
const WHIRL: &str = "com_h2h_attack_03";
const BREATH: &str = "com_h2h_special_01";
const RECOIL: &str = "com_recoil_01";
const DOWN: &str = "com_death_01";
const READY: &str = "com_stand";
const TALK: &str = "emo_talk_basic";
const CHEER: &str = "emo_salute";
const HERO: &[&str] = &[
    actor::STAND, actor::WALK, actor::RUN, "loc_jump", "loc_fall", "loc_land", "emo_dance_freestyle_01", SWEEP[0], SWEEP[1], WHIRL, BREATH,
    RECOIL, DOWN, READY, TALK, CHEER,
];
const GUIDE: &[&str] = &[actor::STAND, TALK, "loc_fidget_01", "loc_fidget_02", "emo_bow"];
const BUNNY: &[&str] = &[actor::STAND, actor::RUN, READY, SWEEP[0], RECOIL, DOWN, "com_spawn"];

/// Seconds from the start of a clip until it touches: the broom, and the bunny.
const BROOM_S: f32 = 0.22;
const BUMP_S: f32 = 0.34;
/// Seconds from the last blow until a bunny is a cloud of dust.
const POOF_S: f32 = 0.75;
/// How far one looks for somebody to strike.
const NOTICED_M: f32 = 9.0;
/// How much the camera sees from top to bottom, in radians.
const VIEW: f32 = 0.95;
/// The world's own steps.
const TICK_S: f32 = 0.05;

/// Somebody who is not the player.
struct Body {
    guid: u64,
    character: Character,
    once: Option<&'static str>,
    runs: bool,
    feet: Vec3,
    yaw: f32,
    goal: Vec3,
    goal_yaw: f32,
    scale: f32,
    name: String,
    health: (i32, i32),
    /// Seconds since it was swept up.
    gone: Option<f32>,
    /// Seconds for which it has been in a fight, counted down.
    cross: f32,
}

struct Puff {
    at: Vec3,
    speed: Vec3,
    size: f32,
    age: f32,
    life: f32,
    color: Vec3,
}

#[derive(Serialize)]
struct Mark {
    id: u64,
    x: f32,
    y: f32,
    name: String,
    health: Option<(i32, i32)>,
    /// `quest`, `turnin`, `foe`, `target` or nothing.
    kind: &'static str,
}

#[derive(Serialize)]
struct Number {
    x: f32,
    y: f32,
    text: String,
    kind: &'static str,
}

#[derive(Serialize)]
struct Sound {
    name: &'static str,
    volume: f32,
    pan: f32,
}

#[derive(Default, Serialize)]
struct Shown {
    health: (i32, i32),
    energy: (i32, i32),
    rest: [f32; 3],
    talk: bool,
    marks: Vec<Mark>,
    numbers: Vec<Number>,
    sounds: Vec<Sound>,
    told: Vec<Told>,
    detail: f32,
}

#[wasm_bindgen]
pub struct Demo {
    gpu: Arc<Gpu>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    scene: Scene,
    library: Library,
    letters: wgpu::BindGroup,
    environment: Environment,
    terrain: Terrain,
    ground: Ground,
    standing: Vec<Instance>,
    /// The lines on the warpstone, dark and lit, and what turns round it when it is awake.
    lamp: [Instance; 3],
    lamp_at: Vec3,
    lit: bool,
    dusk: f32,

    world: World,
    tick: f32,
    /// The server's messages and when they are due to be seen.
    news: VecDeque<(f32, Event)>,
    me: Player,
    hero: Character,
    motion: Motion,
    /// Seconds for which the player's feet stay where they are.
    busy: f32,
    /// Who was struck at, and the seconds of a step towards them.
    lunge: (Vec2, f32),
    left: bool,
    down: bool,
    fight: f32,
    health: (i32, i32),
    energy: (i32, i32),
    bodies: Vec<Body>,
    /// The light in a jar that one gets in the end.
    light: Option<(Character, Vec3)>,
    puffs: Vec<Puff>,
    stepped: f32,

    look: Vec2,
    /// Seconds for which the camera turns to the warpstone by itself.
    gaze: f32,
    /// The camera is turned by the player only (`prefers-reduced-motion`).
    calm: bool,
    /// The graphics are gone, and will not come back.
    lost: Arc<AtomicBool>,
    /// From 0 to 1: how far the camera has come nearer to show the player and Chatty as they talk.
    close: f32,
    distance: f32,
    reach: f32,
    focus: Vec3,
    time: f32,
    pace: Pace,
    seed: u32,
    shown: Shown,
}

/// The browser's console as our log.
mod console {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console)]
        fn warn(text: &str);
    }

    struct Console;

    impl log::Log for Console {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            warn(&format!("{}: {}", record.target(), record.args()));
        }
        fn flush(&self) {}
    }

    pub fn begin() {
        if log::set_logger(&Console).is_ok() {
            log::set_max_level(log::LevelFilter::Warn);
            std::panic::set_hook(Box::new(|panic| warn(&panic.to_string())));
        }
    }
}

fn text(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// `count`, then for each file the length of its name, the name, its length and its bytes.
fn files(pack: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    fn part<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
        let (length, after) = rest.split_first_chunk::<4>()?;
        let (part, after) = after.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        *rest = after;
        Some(part)
    }
    let mut rest = pack;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (Some(name), Some(bytes)) = (part(&mut rest), part(&mut rest)) else { return Err("the pictures did not arrive whole".into()) };
        let name = String::from_utf8_lossy(name).into_owned();
        // The page plays the sounds itself.
        if name.ends_with(".wav") {
            continue;
        }
        match name.strip_suffix(".png") {
            Some(stem) => out.push((format!("{stem}.dds"), paint::dds(bytes)?)),
            None => out.push((name, bytes.to_vec())),
        }
    }
    Ok(out)
}

fn load(library: &Library, name: &str, slots: &[&str]) -> Result<Character, JsValue> {
    let look = Look { actor: format!("{name}.adr"), textures: vec!["amber".into()], ..Look::default() };
    Character::load(library, name, &[look], slots).map_err(text)
}

/// Walls that stop the player, and a top to stand on.
fn pillar(ground: &mut Ground, at: Vec3, radius: f32, height: f32) {
    const SIDES: usize = 10;
    let corner = |i: usize, y: f32| {
        let (sin, cos) = (i as f32 * 2.0 * PI / SIDES as f32).sin_cos();
        at + Vec3::new(cos * radius, y, sin * radius)
    };
    for i in 0..SIDES {
        let (a, b) = (corner(i, -1.0), corner(i + 1, -1.0));
        let (c, d) = (corner(i, height), corner(i + 1, height));
        ground.add([a, c, b]);
        ground.add([b, c, d]);
        ground.add([c, at + Vec3::Y * height, d]);
    }
}

#[wasm_bindgen]
impl Demo {
    /// `old`: WebGL 2 although there may be WebGPU.
    pub async fn start(canvas: web_sys::HtmlCanvasElement, pack: Vec<u8>, old: bool) -> Result<Demo, JsValue> {
        console::begin();
        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = if old { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL };
        let instance = wgpu::util::new_instance_with_webgpu_detection(wanted).await;
        let size = (canvas.width().max(1), canvas.height().max(1));
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(text)?;
        let gpu = Arc::new(Gpu::open(&instance, Some(&surface), Options::default()).await.map_err(text)?);
        let able = surface.get_capabilities(&gpu.adapter);
        // The scene's colours are finished: the screen is not to brighten them once more.
        let format = able.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).ok_or_else(|| text("no plain colours on this screen"))?;
        let mut config = surface.get_default_config(&gpu.adapter, size.0, size.1).ok_or_else(|| text("this screen cannot be drawn on"))?;
        (config.format, config.present_mode) = (format, wgpu::PresentMode::Fifo);
        surface.configure(&gpu.device, &config);
        let lost = Arc::new(AtomicBool::new(false));
        let told = lost.clone();
        gpu.device.set_device_lost_callback(move |_, _| told.store(true, Relaxed));

        let scene = Scene::new(gpu.clone(), format);
        let layouts = scene.layouts.clone();
        let library = Library::new(Packs::of(files(&pack).map_err(text)?), gpu.clone(), layouts.clone());
        let white = paint::image(1, 1, vec![[255; 4]]);
        let white = Arc::new(gpu.texture(&white).map_err(text)?);
        let letters = layouts.picture(&gpu, &white);

        let (terrain, mut ground) = paint::ground(&gpu, &layouts).map_err(text)?;
        let mut standing = paint::grass(&gpu, &layouts, library.found("tufts.dds").map_err(text)?, &white);
        standing.push(paint::sea(&gpu, &layouts, &white).map_err(text)?);
        let place = |model: &str, at: Vec3, turn: f32, scale: f32, id: u64| -> Result<Instance, JsValue> {
            let name = format!("{model}.adr");
            let look = Look { actor: name.clone(), ..Look::default() };
            let model = library.dressed(&library.actor(&name).map_err(text)?, &look, 0).map_err(text)?;
            let transform = Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(turn), at);
            let bounds = Sphere { center: transform.transform_point3(model.bounds.center), radius: model.bounds.radius * scale };
            Ok(Instance { model, placement: scene::placement(transform), bounds, id, skin: None })
        };
        let mut lamp_at = Vec3::ZERO;
        for (id, thing) in (1..).zip(island::things()) {
            let at = Vec3::from(thing.at);
            standing.push(place(thing.model, at, thing.turn, thing.scale, id)?);
            let mut pillar = |x: f32, z: f32, radius: f32, height: f32| {
                let off = Quat::from_rotation_y(thing.turn) * Vec3::new(x, 0.0, z) * thing.scale;
                pillar(&mut ground, at + off, radius * thing.scale, height * thing.scale);
            };
            match thing.model {
                "tree" => pillar(0.0, 0.0, 0.26, 3.0),
                "blossom" => pillar(0.0, 0.0, 0.26, 3.0),
                "house" => {
                    pillar(0.0, 0.0, 4.0, 0.24);
                    pillar(0.0, 0.0, 3.3, 2.6);
                }
                "fence" => [-1.5, -0.9, -0.3, 0.3, 0.9, 1.5].into_iter().for_each(|x| pillar(x, 0.0, 0.16, 1.0)),
                "rock" => pillar(0.0, 0.0, 0.92, 1.05),
                "signpost" => pillar(0.0, 0.0, 0.12, 2.0),
                "bench" => [-0.55, 0.0, 0.55].into_iter().for_each(|x| pillar(x, 0.0, 0.30, 0.48)),
                "warpstone" => {
                    lamp_at = at;
                    pillar(0.0, 0.0, 2.95, 0.17);
                    pillar(0.1, 0.2, 1.0, 4.6);
                }
                "stage" => {
                    let deck = |x: f32, z: f32| Vec3::new(at.x + x, island::DECK, at.z + z);
                    let [a, b, c, d] = [deck(-1.25, -5.0), deck(1.25, -5.0), deck(-1.25, 5.0), deck(1.25, 5.0)];
                    ground.add([a, c, b]);
                    ground.add([b, c, d]);
                }
                _ => {}
            }
        }
        let [hx, hz] = island::GUIDE;
        let guide_at = Vec3::new(hx, island::height(hx, hz), hz);
        pillar(&mut ground, guide_at, 0.30, 1.8);
        let part = |model: &str| place(model, lamp_at, 0.35, island::WARPSTONE_SIZE, 1 << 42);
        let lamp = [part("runes_out")?, part("runes_lit")?, part("rings")?];

        let hero = load(&library, "adventurer", HERO)?;
        let guide = Body {
            guid: world::GUIDE,
            character: load(&library, "chatty", GUIDE)?,
            once: None,
            runs: false,
            feet: guide_at,
            yaw: PI * 0.5,
            goal: guide_at,
            goal_yaw: PI * 0.5,
            scale: 1.3,
            name: "Chatty".into(),
            health: (0, 0),
            gone: None,
            cross: 0.0,
        };
        let start = Vec3::from(island::START);
        // A narrow picture shows less at the sides, so it is taken from further away.
        let distance = if size.0 < size.1 { 9.0 } else { 7.5 };
        let mut demo = Demo {
            environment: paint::environment(&gpu).map_err(text)?,
            world: World::new().map_err(text)?,
            me: Player::new(start, -PI * 0.5),
            surface, config, scene, library, letters, terrain, ground, standing, lamp, lamp_at, hero, gpu,
            lit: false,
            dusk: 0.0,
            tick: 0.0,
            news: VecDeque::new(),
            motion: Motion::default(),
            busy: 0.0,
            lunge: (Vec2::ZERO, 0.0),
            left: false,
            down: false,
            fight: 0.0,
            health: (100, 100),
            energy: (100, 100),
            bodies: vec![guide],
            light: None,
            puffs: Vec::new(),
            stepped: 0.0,
            look: Vec2::new(-PI * 0.5 + 0.25, -0.22),
            gaze: 0.0,
            calm: false,
            lost,
            close: 0.0,
            distance,
            reach: distance,
            focus: start + Vec3::Y * 1.45,
            time: 0.0,
            pace: Pace::default(),
            seed: 1,
            shown: Shown::default(),
        };
        demo.hear(0.0);
        demo.see(1.0 / 60.0);
        Ok(demo)
    }

    /// `WebGPU` or `WebGL 2`, and what draws.
    pub fn backend(&self) -> String {
        let info = self.gpu.adapter.get_info();
        let kind = if info.backend == wgpu::Backend::BrowserWebGpu { "WebGPU" } else { "WebGL 2" };
        format!("{kind} {}", info.name).trim().to_owned()
    }

    pub fn lost(&self) -> bool {
        self.lost.load(Relaxed)
    }

    /// Whether the camera leaves all turning to the player.
    pub fn calm(&mut self, calm: bool) {
        self.calm = calm;
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        (self.config.width, self.config.height) = (width.clamp(1, most), height.clamp(1, most));
        self.surface.configure(&self.gpu.device, &self.config);
    }

    /// Something the player asks for by a button: `talk`, `accept`, `finish`, or `use` with the slot.
    pub fn act(&mut self, what: &str, slot: i32) {
        let done = match what {
            "talk" => self.world.talk(),
            "accept" => self.world.accept(),
            "finish" => self.world.finish(),
            "use" => return self.strike(slot),
            _ => return,
        };
        if let Err(error) = done {
            log::error!("{what}: {error}");
        }
        self.hear(0.0);
    }

    /// Go on by `dt` seconds and draw. `walk` as on a stick: right and ahead; `turn` in radians; `talks`:
    /// somebody's words are on the screen. The answer is JSON, see `Shown`.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, dt: f32, walk_x: f32, walk_y: f32, jump: bool, turn_x: f32, turn_y: f32, zoom: f32, talks: bool) -> String {
        let real = if dt.is_finite() { dt.clamp(0.0, 1.0) } else { 0.0 };
        let dt = real.min(0.1);
        self.time += dt;
        self.look.x = actor::turn_between(0.0, self.look.x + turn_x);
        self.look.y = (self.look.y + turn_y).clamp(-1.2, 0.25);
        self.gaze = if turn_x != 0.0 || turn_y != 0.0 || walk_x != 0.0 || walk_y != 0.0 { 0.0 } else { (self.gaze - dt).max(0.0) };
        if self.gaze > 0.0 {
            let way = self.lamp_at - self.me.feet;
            let near = 1.0 - (-2.2 * dt).exp();
            let there = way.z.atan2(way.x);
            // A little past it, or the player's hat stands before it.
            if !self.calm {
                self.look.x += actor::turn_between(self.look.x, there + if self.aspect() < 1.0 { 0.13 } else { 0.30 }) * near;
                self.look.y += (0.02 - self.look.y) * near;
            }
            self.me.yaw += actor::turn_between(self.me.yaw, there) * near;
        }
        let near = 1.0 - (-4.0 * dt).exp();
        // Not behind the last card: there the warpstone is to be seen.
        let closer = talks && !self.lit && !self.calm;
        self.close += (if closer { 1.0 } else { 0.0 } - self.close) * near;
        if closer && turn_x == 0.0 && turn_y == 0.0 {
            // Over the player's shoulder, with Chatty's face in the picture.
            let way = Vec2::from(island::GUIDE) - self.me.feet.xz();
            self.look.x += actor::turn_between(self.look.x, way.to_angle() + self.aside()) * near;
            self.me.yaw += actor::turn_between(self.me.yaw, way.to_angle()) * near;
            self.look.y += (-0.12 - self.look.y) * near;
        }
        self.distance = (self.distance * zoom.clamp(0.5, 2.0)).clamp(3.0, 14.0);
        let stick = if talks || self.down { Vec2::ZERO } else { Vec2::new(walk_x, walk_y).clamp_length_max(1.0) };
        self.walk(stick, jump && !talks && !self.down, dt);

        self.world.walk(self.me.feet.to_array());
        self.tick += dt;
        while self.tick >= TICK_S {
            self.tick -= TICK_S;
            if let Err(error) = self.world.tick((TICK_S * 1000.0) as u64) {
                log::error!("the world: {error}");
            }
            self.hear(BUMP_S);
        }
        while self.news.front().is_some_and(|(due, _)| *due <= self.time) {
            if let Some((_, event)) = self.news.pop_front() {
                self.happen(event);
            }
        }
        self.move_bodies(dt, talks);
        self.evening(dt);
        self.pace.frame(real);
        self.see(dt);

        let shown = std::mem::take(&mut self.shown);
        serde_json::to_string(&shown).unwrap_or_default()
    }

    /// Where the player is and how the fight stands, for tests of the page.
    pub fn report(&self) -> String {
        let awake: Vec<_> = self.bodies.iter().filter(|b| b.health.0 > 0).map(|b| (b.guid, b.feet.to_array(), b.health)).collect();
        serde_json::json!({ "feet": self.me.feet.to_array(), "look": self.look.x, "slot": self.hero.slot(), "health": self.health, "foes": awake, "lit": self.lit }).to_string()
    }

    /// The pause is over: the frames before it say nothing about how fast this device is.
    pub fn resume(&mut self) {
        self.pace.pause();
    }
}

impl Demo {
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn sound(&mut self, name: &'static str, at: Vec3, volume: f32) {
        const REACH_M: f32 = 32.0;
        let way = at - self.me.feet;
        let left = 1.0 - way.length() / REACH_M;
        if left > 0.0 {
            let right = Vec3::new(-self.look.x.sin(), 0.0, self.look.x.cos());
            let pan = (way.dot(right) / 9.0).clamp(-0.8, 0.8);
            self.shown.sounds.push(Sound { name, volume: volume * left * left, pan });
        }
    }

    fn puff(&mut self, at: Vec3, count: usize, wide: f32, color: Vec3) {
        for _ in 0..count {
            let (turn, up) = (self.chance() * 2.0 * PI, self.chance());
            let speed = Vec3::new(turn.cos(), 0.4 + up, turn.sin()) * wide * (0.6 + 0.8 * self.chance());
            let (size, life, light) = (0.10 + 0.16 * self.chance(), 0.45 + 0.5 * self.chance(), 0.85 + 0.25 * self.chance());
            self.puffs.push(Puff { at, speed, size: size * wide.max(0.7), age: 0.0, life, color: color * light });
        }
    }

    /// Take what the server has sent. Blows are seen `later`, when they touch; all else is seen at once.
    fn hear(&mut self, later: f32) {
        let out = self.world.take();
        let mut wait = 0.0;
        for event in out.packets.into_iter().flat_map(freerealms_net::events) {
            // What follows a blow follows from it.
            if matches!(&event, Event::Packet(bytes) if matches!(combat::read(bytes), Some(combat::News::Blow(_) | combat::News::Changed { .. } | combat::News::Theirs { .. }))) {
                wait = later;
            }
            let wait = if matches!(event, Event::Animated { .. } | Event::Moved { .. }) { 0.0 } else { wait };
            let due = self.time + wait;
            let at = self.news.iter().rposition(|(other, _)| *other <= due).map_or(0, |at| at + 1);
            self.news.insert(at, (due, event));
        }
        for told in &out.told {
            match told {
                Told::Down => {
                    self.down = true;
                    self.motion.once = Some(DOWN.into());
                    self.sound("down", self.me.feet, 0.8);
                }
                Told::Up => {
                    self.down = false;
                    self.motion.once = None;
                    let [x, z] = island::GUIDE;
                    let feet = Vec3::new(x - 2.0, island::height(x - 2.0, z + 3.0), z + 3.0);
                    self.me.put(feet, -PI * 0.3);
                    self.puff(feet + Vec3::Y * 0.6, 14, 1.4, Vec3::splat(0.95));
                }
                Told::Reward { .. } => self.reward(),
                _ => {}
            }
        }
        self.shown.told.extend(out.told);
    }

    fn reward(&mut self) {
        self.lit = true;
        self.gaze = 6.0;
        self.motion.once = Some(CHEER.into());
        self.sound("reward", self.me.feet, 1.0);
        if let Some(guide) = self.bodies.iter_mut().find(|body| body.guid == world::GUIDE) {
            guide.once = Some("emo_bow");
        }
        match load(&self.library, "plus_creatures_attic_jar", &[actor::STAND]) {
            Ok(light) => self.light = Some((light, self.me.feet + Vec3::Y * 3.0)),
            Err(error) => log::error!("the light: {error:?}"),
        }
        self.puff(self.me.feet + Vec3::Y * 1.4, 22, 2.4, Vec3::new(1.0, 0.86, 0.45));
    }

    fn happen(&mut self, event: Event) {
        match event {
            Event::Added(actor) => {
                let (scale, slots) = if actor.model == world::GRANDMOTHER { (2.9, BUNNY) } else { (1.0, BUNNY) };
                let feet = Vec3::from(actor.position);
                let character = match load(&self.library, "plus_creatures_attic_bunny", slots) {
                    Ok(character) => character,
                    Err(error) => return log::error!("somebody has no body: {error:?}"),
                };
                let yaw = self.chance() * 6.0;
                self.puff(feet + Vec3::Y * 0.4 * scale, 8, 1.2 * scale, Vec3::splat(0.72));
                self.bodies.push(Body {
                    guid: actor.guid,
                    character,
                    once: Some("com_spawn"),
                    runs: false,
                    feet,
                    yaw,
                    goal: feet,
                    goal_yaw: yaw,
                    scale,
                    name: actor.shown(),
                    health: (1, 1),
                    gone: None,
                    cross: 0.0,
                });
            }
            Event::Moved { guid, position, heading } => {
                if let Some(body) = self.body(guid) {
                    // The wire's 0 faces +z; a yaw goes from x to z.
                    (body.goal, body.goal_yaw) = (position.into(), PI * 0.5 - heading);
                }
            }
            Event::Animated { guid, animation, base } => {
                let Some(body) = self.body(guid) else { return };
                if base {
                    body.runs = animation == 3;
                } else {
                    body.once = Some(SWEEP[0]);
                    body.cross = 5.0;
                    let at = body.feet;
                    self.fight = 5.0;
                    self.sound("eep", at, 0.35);
                }
            }
            Event::Removed { guid } => {
                let Some(body) = self.body(guid) else { return };
                (body.gone, body.once, body.health.0) = (Some(0.0), Some(DOWN), 0);
                let (at, scale) = (body.feet + Vec3::Y * 0.4 * body.scale, body.scale);
                self.sound("poof", at, 0.9);
                self.puff(at, 18, 1.5 * scale, Vec3::new(0.78, 0.75, 0.72));
            }
            Event::Packet(bytes) => {
                if let Some(news) = combat::read(&bytes) {
                    self.fought(news);
                }
            }
            _ => {}
        }
    }

    fn body(&mut self, guid: u64) -> Option<&mut Body> {
        self.bodies.iter_mut().find(|body| body.guid == guid && body.gone.is_none())
    }

    fn fought(&mut self, news: combat::News) {
        use combat::News;
        match news {
            News::Health { now, most } => self.health = (now, most),
            News::Energy { now, most } => self.energy = (now, most),
            News::Theirs { guid, now, most } => {
                if let Some(body) = self.body(guid) {
                    body.health = (now, most);
                }
            }
            News::Changed { target, now, most, by, .. } => self.hurt(target, by, now, most),
            News::Blow(blow) => self.hurt(blow.target, -blow.damage, blow.health, blow.most),
            _ => {}
        }
    }

    fn hurt(&mut self, target: u64, by: i32, now: i32, most: i32) {
        if by == 0 {
            return;
        }
        let me = target == world::ME;
        let at = if me {
            self.health = (now, most);
            if by < 0 && !self.down && self.motion.once.is_none() {
                self.motion.once = Some(RECOIL.into());
            }
            self.me.feet + Vec3::Y * 2.0
        } else {
            let Some(body) = self.body(target) else { return };
            body.health = (now, most);
            body.cross = 5.0;
            if by < 0 && now > 0 {
                body.once = Some(RECOIL);
            }
            body.feet + Vec3::Y * body.character.height * body.scale
        };
        if by < 0 {
            self.fight = 5.0;
            self.sound("hit", at, if me { 0.9 } else { 0.7 });
            self.puff(at - Vec3::Y * 0.5, 6, 1.3, if me { Vec3::new(0.98, 0.80, 0.55) } else { Vec3::new(0.80, 0.78, 0.76) });
        }
        if let Some((x, y)) = self.on_screen(at) {
            let kind = if by > 0 { "heal" } else if me { "me" } else { "foe" };
            self.shown.numbers.push(Number { x, y, text: format!("{}{}", if by > 0 { "+" } else { "" }, by.abs()), kind });
        }
    }

    /// The nearest enemy, those ahead first.
    fn nearest(&self) -> Option<&Body> {
        let ahead = Vec2::from_angle(self.me.yaw);
        let cost = |body: &Body| {
            let way = body.feet - self.me.feet;
            let flat = Vec2::new(way.x, way.z);
            way.length() - 1.5 * flat.normalize_or_zero().dot(ahead) - 0.4 * body.scale
        };
        let foes = self.bodies.iter().filter(|b| b.guid != world::GUIDE && b.gone.is_none() && b.feet.distance(self.me.feet) < NOTICED_M);
        foes.min_by(|a, b| cost(a).total_cmp(&cost(b)))
    }

    fn strike(&mut self, slot: i32) {
        const COST: [i32; 3] = [0, 35, 40];
        let Some(rest) = self.world.resting().get(slot as usize).copied() else { return };
        if self.down || rest > 0.0 || self.busy > 0.0 {
            return;
        }
        let refuse = |demo: &mut Self, text: &str| demo.shown.told.push(Told::Notice { text: text.into() });
        if self.energy.0 < COST[slot as usize] {
            return refuse(self, "Not enough energy! It'll refill on its own.");
        }
        let target = self.nearest().map(|body| (body.guid, body.feet, body.scale));
        if slot != 2 {
            if let Some((_, at, scale)) = target {
                let way = Vec2::new(at.x - self.me.feet.x, at.z - self.me.feet.z);
                self.me.yaw = way.y.atan2(way.x);
                // A step towards who is just out of reach.
                let gap = way.length() - 1.3 - 0.35 * scale;
                self.lunge = (way.normalize_or_zero(), (gap / 8.0).clamp(0.0, 0.16));
            } else if slot == 1 {
                return refuse(self, "There's no one close enough to hit.");
            }
        } else if self.health.0 >= self.health.1 {
            return refuse(self, "You're already at full health.");
        }
        self.world.walk((self.me.feet + Vec3::new(self.lunge.0.x, 0.0, self.lunge.0.y) * self.lunge.1 * 8.0).to_array());
        if let Err(error) = self.world.attack(&combat::attack(slot, target.map_or(0, |(guid, ..)| guid))) {
            log::error!("a blow: {error}");
        }
        let (clip, sound, busy) = match slot {
            0 => (SWEEP[usize::from(self.left)], "sweep", 0.42),
            1 => (WHIRL, "whirl", 0.9),
            _ => (BREATH, "breath", 0.5),
        };
        self.left = !self.left;
        (self.motion.once, self.busy) = (Some(clip.into()), busy);
        // The same blow again begins anew.
        self.hero.play(actor::STAND, false);
        self.sound(sound, self.me.feet, 0.8);
        if slot == 2 {
            self.puff(self.me.feet + Vec3::Y * 1.0, 12, 1.0, Vec3::new(0.65, 0.95, 0.70));
        }
        self.hear(if slot == 1 { 0.4 } else { BROOM_S });
    }

    fn walk(&mut self, stick: Vec2, jump: bool, dt: f32) {
        // A camera that nobody turns comes round by itself when one walks sideways.
        if !self.calm {
            self.look.x += stick.x * 0.55 * dt;
        }
        let ahead = Vec2::from_angle(self.look.x);
        let mut wish = Wish { walk: ahead * stick.y + ahead.perp() * stick.x, jump, act: false };
        self.busy = (self.busy - dt).max(0.0);
        if self.busy > 0.0 {
            wish = Wish::default();
        }
        if self.lunge.1 > 0.0 {
            // Not `step`'s wish: walking would end the blow.
            let step = self.lunge.1.min(dt) * 8.0;
            let to = self.me.feet + Vec3::new(self.lunge.0.x, 0.0, self.lunge.0.y) * step;
            let to = ground::push_out([&self.ground].into_iter(), to);
            if island::dry(to.x, to.z) {
                self.me.feet = to;
            }
            self.lunge.1 -= dt;
        }
        let before = self.me.clone();
        self.me.step(wish, &[&self.ground], dt);
        if !island::dry(self.me.feet.x, self.me.feet.z) {
            // The sea holds one like a wall.
            self.me.feet = Vec3::new(before.feet.x, self.me.feet.y, before.feet.z);
        }
        self.fight = (self.fight - dt).max(0.0);
        self.motion.base = (self.fight > 0.0).then(|| READY.into());
        // Down one stays down.
        if self.down {
            if self.hero.slot() != DOWN {
                self.hero.play(DOWN, true);
            }
            self.hero.advance(dt);
        } else {
            self.me.animate(&mut self.hero, &mut self.motion, dt);
        }
        // Two steps in each round of the run.
        self.stepped += if self.me.standing() { wish.walk.length() * dt } else { 0.0 };
        if self.stepped > 0.28 {
            self.stepped = 0.0;
            self.left = !self.left;
            self.sound(if self.left { "step_1" } else { "step_2" }, self.me.feet, 0.5);
            if wish.walk.length() > 0.8 {
                self.puff(self.me.feet + Vec3::Y * 0.08, 1, 0.35, Vec3::new(0.90, 0.84, 0.72));
            }
        }
    }

    fn move_bodies(&mut self, dt: f32, talks: bool) {
        let me = self.me.feet;
        let mut idle = self.chance() < dt * 0.09;
        let mut burst = Vec::new();
        for body in &mut self.bodies {
            let guide = body.guid == world::GUIDE;
            if guide {
                let way = me - body.feet;
                body.goal_yaw = if way.length() < 9.0 { way.z.atan2(way.x) } else { PI * 0.5 };
                if std::mem::take(&mut idle) && !talks && body.once.is_none() {
                    body.once = Some(if self.seed & 64 == 0 { "loc_fidget_01" } else { "loc_fidget_02" });
                }
            } else if body.cross > 0.0 && !body.runs {
                let way = me - body.feet;
                body.goal_yaw = way.z.atan2(way.x);
            }
            body.cross = (body.cross - dt).max(0.0);
            let near = 1.0 - (-14.0 * dt).exp();
            body.feet = body.feet.lerp(body.goal, near);
            body.feet.y = island::height(body.feet.x, body.feet.z);
            body.yaw += actor::turn_between(body.yaw, body.goal_yaw) * (1.0 - (-9.0 * dt).exp());
            if let Some(gone) = &mut body.gone {
                // What is swept up falls over, and is dust again.
                if *gone < POOF_S && *gone + dt >= POOF_S {
                    burst.push((body.feet + Vec3::Y * 0.35 * body.scale, body.scale));
                }
                *gone += dt;
            }
            if let Some(once) = body.once {
                if body.character.slot() == once && body.character.finished() && body.gone.is_none() {
                    body.once = None;
                } else {
                    body.character.play(once, true);
                }
            }
            if body.once.is_none() {
                let base = match () {
                    _ if guide && talks => TALK,
                    _ if body.runs => actor::RUN,
                    _ if body.cross > 0.0 => READY,
                    _ => actor::STAND,
                };
                body.character.play(base, false);
            }
            // A big one is slower in everything.
            body.character.advance(dt / body.scale.sqrt());
        }
        self.bodies.retain(|body| body.gone.is_none_or(|gone| gone < POOF_S + 0.12));
        for (at, scale) in burst {
            self.puff(at, 24, 1.7 * scale, Vec3::new(0.80, 0.77, 0.80));
        }
        for puff in &mut self.puffs {
            puff.age += dt;
            puff.at += puff.speed * dt;
            puff.speed *= (-3.0 * dt).exp();
        }
        self.puffs.retain(|puff| puff.age < puff.life);
        if let Some((light, at)) = &mut self.light {
            let side = Vec2::from_angle(self.me.yaw + 2.2) * 0.85;
            let goal = me + Vec3::new(side.x, 1.55 + 0.12 * (self.time * 1.7).sin(), side.y);
            *at = at.lerp(goal, 1.0 - (-3.5 * dt).exp());
            light.advance(dt);
        }
    }

    /// Once the lamp burns, evening comes.
    fn evening(&mut self, dt: f32) {
        if self.lit && self.dusk < 1.0 {
            self.dusk = (self.dusk + dt / 14.0).min(1.0);
            paint::set_hour(&self.gpu, &mut self.environment, self.dusk);
        }
    }

    fn camera(&self) -> Camera {
        let (sin, cos) = self.look.y.sin_cos();
        let forward = Vec3::new(self.look.x.cos() * cos, sin, self.look.x.sin() * cos);
        Camera { eye: self.focus - forward * self.reach, forward, fov_y: VIEW }
    }

    /// How far beside the line from the player to Chatty the camera looks while they talk.
    fn aside(&self) -> f32 {
        if self.aspect() < 1.0 { 0.42 } else { 0.62 }
    }

    fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height as f32
    }

    /// As shares of the picture's width and height; `None` behind the camera and beyond the edge.
    fn on_screen(&self, at: Vec3) -> Option<(f32, f32)> {
        let clip = self.camera().view_proj(self.aspect()) * at.extend(1.0);
        let (x, y) = (0.5 + 0.5 * clip.x / clip.w, 0.5 - 0.5 * clip.y / clip.w);
        (clip.w > 0.1 && (-0.1..1.1).contains(&x) && (-0.1..1.1).contains(&y)).then_some((x, y))
    }

    fn see(&mut self, dt: f32) {
        let [x, z] = island::GUIDE;
        // Between the two who talk, and low, for their words cover the lower part of the picture.
        let (part, near) = if self.aspect() < 1.0 { (0.4, 4.2) } else { (0.55, 4.6) };
        let guide = Vec3::new(x, self.me.feet.y, z);
        let focus = (self.me.feet + Vec3::Y * 1.45).lerp(self.me.feet.lerp(guide, part) + Vec3::Y * 0.55, self.close);
        // So far away that both are wholly in the picture, however narrow it is.
        let (sin, cos) = self.aside().sin_cos();
        let (mine, his) = (self.me.feet.distance(guide) * part, self.me.feet.distance(guide) * (1.0 - part));
        let wide = (VIEW * 0.5).tan() * self.aspect();
        let both = (mine * cos + (mine * sin + 0.45) / wide).max((his * sin + 0.75) / wide - his * cos).clamp(near, 10.0);
        let distance = self.distance + (both - self.distance) * self.close;
        self.focus = if self.focus.distance(focus) > 6.0 { focus } else { self.focus.lerp(focus, 1.0 - (-16.0 * dt).exp()) };
        let away = -self.camera().forward;
        let free = ground::clear([&self.ground].into_iter(), self.focus, away, distance + 0.3) - 0.3;
        let free = free.clamp(0.8, distance);
        // In at once, out again slowly.
        self.reach = if free < self.reach { free } else { self.reach + (free - self.reach) * (1.0 - (-4.0 * dt).exp()) };
        let camera = self.camera();
        let target = self.nearest().map(|body| body.guid);

        let mut paint = Paint::default();
        let disc = |paint: &mut Paint, at: Vec3, radius: f32, color: Vec4, soft: f32, ring: f32| {
            const SIDES: u16 = 16;
            let corner = |x: f32, z: f32| {
                let (px, pz) = (at.x + x * radius, at.z + z * radius);
                let y = if at.y > island::height(at.x, at.z) + 0.25 { at.y } else { island::height(px, pz) };
                PaintVertex { position: [px, y + 0.02, pz], uv: [x, z], color: color.to_array(), shape: [0.0, soft, ring] }
            };
            for i in 0..SIDES {
                // A little wider than the circle, whose edge the shader cuts.
                let [a, b] = [i, i + 1].map(|i| Vec2::from_angle(f32::from(i) * 2.0 * PI / f32::from(SIDES)) * 1.03);
                paint.vertices.extend([corner(0.0, 0.0), corner(a.x, a.y), corner(b.x, b.y)]);
            }
        };
        let floor = ground::floor([&self.ground].into_iter(), self.me.feet, ground::STEP).unwrap_or(self.me.feet.y);
        let high = (self.me.feet.y - floor).clamp(0.0, 3.0);
        disc(&mut paint, self.me.feet.with_y(floor), 0.52, Vec4::new(0.04, 0.05, 0.10, 0.42 * (1.0 - high / 4.0)), 0.75, 0.0);
        for body in self.bodies.iter() {
            let fade = body.gone.map_or(1.0, |gone| (1.0 - gone / POOF_S).max(0.0));
            disc(&mut paint, body.feet, 0.52 * body.scale, Vec4::new(0.04, 0.05, 0.10, 0.42 * fade), 0.75, 0.0);
            if Some(body.guid) == target {
                let beat = 1.0 + 0.04 * (self.time * 6.0).sin();
                disc(&mut paint, body.feet, 0.72 * body.scale * beat, Vec4::new(1.0, 0.86, 0.42, 0.9), 0.05, 0.11);
            }
        }
        let right = camera.forward.cross(Vec3::Y).normalize();
        let up = right.cross(camera.forward);
        for puff in &self.puffs {
            let t = puff.age / puff.life;
            let size = puff.size * (0.6 + 1.3 * t);
            let color = puff.color.extend(0.75 * (1.0 - t));
            let corner = |x: f32, y: f32| PaintVertex {
                position: (puff.at + (right * x + up * y) * size).to_array(),
                uv: [x, y],
                color: color.to_array(),
                shape: [0.0, 0.7, 0.0],
            };
            paint.vertices.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(x, y)| corner(x, y)));
        }
        let glow = |paint: &mut Paint, at: Vec3, size: f32, color: Vec4| {
            let corner = |x: f32, y: f32| PaintVertex {
                position: (at + (right * x + up * y) * size).to_array(),
                uv: [x, y],
                color: color.to_array(),
                shape: [0.0, 1.0, 0.0],
            };
            paint.vertices.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(x, y)| corner(x, y)));
        };
        if let Some((_, at)) = &self.light {
            let beat = 1.0 + 0.08 * (self.time * 2.3).sin();
            disc(&mut paint, at.with_y(island::height(at.x, at.z)), 2.3, Vec4::new(1.0, 0.74, 0.34, 0.30 * self.dusk), 1.0, 0.0);
            for (size, strength) in [(0.75, 0.30), (0.32, 0.75)] {
                glow(&mut paint, *at + Vec3::Y * 0.22, size * beat, Vec4::new(1.0, 0.80, 0.42, strength));
            }
        }
        if self.lit {
            // A column of light up into the sky: bright at the stone, nothing at its end, soft at its edges
            // (`shape` counts from its middle).
            let lamp = self.lamp_at + Vec3::Y * 3.0;
            let across = Vec3::Y.cross(lamp - camera.eye).normalize_or_zero();
            for (wide, strength) in [(4.2, 0.30), (1.5, 0.45)] {
                let strength = strength * (0.45 + 0.55 * self.dusk) * (1.0 + 0.10 * (self.time * 1.9 + wide).sin());
                let corner = |up: f32, edge: f32| PaintVertex {
                    position: (lamp + Vec3::Y * up * 62.0 + across * edge * wide * (1.0 + 0.5 * up)).to_array(),
                    uv: [edge, 0.0],
                    color: [0.52, 0.94, 1.0, strength * (1.0 - up)],
                    shape: [0.0, 1.0, 0.0],
                };
                let [a, b, c, d] = [corner(0.0, -1.0), corner(0.0, 1.0), corner(1.0, -1.0), corner(1.0, 1.0)];
                // The middle has a corner of its own, or the softness would run from edge to edge.
                let [m, n] = [corner(0.0, 0.0), corner(1.0, 0.0)];
                paint.vertices.extend([a, m, c, c, m, n, m, b, n, n, b, d]);
            }
            glow(&mut paint, lamp + Vec3::Y * 2.6, 8.5, Vec4::new(0.50, 0.92, 1.0, 0.34));
        }
        paint.runs.push((0..paint.vertices.len() as u32, None));

        self.hero.place(&self.gpu, actor::stand(self.me.feet, self.me.yaw, 1.0));
        for body in &self.bodies {
            let left = body.gone.map_or(1.0, |gone| (1.0 - (gone - POOF_S) / 0.12).clamp(0.05, 1.0));
            body.character.place(&self.gpu, actor::stand(body.feet, body.yaw, body.scale * left));
        }
        let mut lamps = Vec::new();
        if let Some((light, at)) = &self.light {
            light.place(&self.gpu, actor::stand(*at, self.time * 0.6, 0.8));
            let glow = 0.75 + 0.10 * (self.time * 2.3).sin();
            lamps.push(Lamp { position: at.to_array(), range: 7.0, color: [glow, glow * 0.70, glow * 0.34] });
        }
        if self.lit {
            lamps.push(Lamp { position: (self.lamp_at + Vec3::Y * 6.0).to_array(), range: 24.0, color: [0.30, 0.80, 0.92] });
            let turned = Mat4::from_scale_rotation_translation(Vec3::splat(island::WARPSTONE_SIZE), Quat::from_rotation_y(self.time * 0.7), self.lamp_at);
            self.lamp[2].placement = scene::placement(turned);
        }

        let mut characters: Vec<_> = self.hero.pieces().collect();
        characters.extend(self.bodies.iter().flat_map(|body| body.character.pieces()));
        characters.extend(self.light.iter().flat_map(|(light, _)| light.pieces()));
        let frame = Frame {
            player: Some(self.me.feet + Vec3::Y * 0.9),
            environment: Some(&self.environment),
            terrain: vec![&self.terrain],
            lamps: lamps.iter().collect(),
            instances: self.standing.iter().chain(if self.lit { &self.lamp[1..] } else { &self.lamp[..1] }).collect(),
            characters,
            paint: Some(&paint),
            effects: Drawn::default(),
            hud: Layer::default(),
            scale: 1.0,
            letters: &self.letters,
            time: self.time,
            detail: self.pace.detail(),
            camera,
        };
        use wgpu::CurrentSurfaceTexture as Got;
        match self.surface.get_current_texture() {
            Got::Success(texture) | Got::Suboptimal(texture) => {
                let view = texture.texture.create_view(&Default::default());
                self.scene.draw(&frame, &view, (self.config.width, self.config.height));
                self.gpu.queue.present(texture);
            }
            Got::Outdated | Got::Lost => self.surface.configure(&self.gpu.device, &self.config),
            _ => {}
        }

        let wanted = self.world.wanted();
        let marks: Vec<Mark> = self
            .bodies
            .iter()
            .filter(|body| body.gone.is_none())
            .filter_map(|body| {
                let guide = body.guid == world::GUIDE;
                let far = body.feet.distance(self.me.feet);
                if far > if guide { 70.0 } else { 16.0 } {
                    return None;
                }
                let (x, y) = self.on_screen(body.feet + Vec3::Y * (body.character.height * body.scale + 0.25))?;
                let kind = match () {
                    _ if guide && wanted => if self.world.status().is_some_and(|s| *s == osfr_tools::quest_engine::QuestStatus::Active) { "turnin" } else { "quest" },
                    _ if guide => "",
                    _ if Some(body.guid) == target => "target",
                    _ => "foe",
                };
                Some(Mark { id: body.guid, x, y, name: body.name.clone(), health: (!guide).then_some(body.health), kind })
            })
            .collect();
        let shown = &mut self.shown;
        shown.marks = marks;
        (shown.health, shown.energy, shown.rest) = (self.health, self.energy, self.world.resting());
        shown.talk = self.world.near_guide();
        shown.detail = self.pace.detail().size;
    }
}
