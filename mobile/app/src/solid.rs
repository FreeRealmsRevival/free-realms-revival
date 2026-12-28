//! What a house's furniture stops and carries, by the collision meshes of its models. The original
//! makes every placed actor with a mesh solid (group 2 at 0078c2e9, which the player's sweep at
//! 00bf8291 asks for); only a mesh of material 8 is water, asked for its level alone (00bf83db).
//! An open door is a model of its own with a way through. Known: a jump goes up through a ceiling, as it does
//! through the floors of the world.
use crate::{
    actor::{Player, SPEED, Wish, stand},
    ground::{self, Ground, PLAYER_RADIUS, STEP},
};
use fr_assets::cdt::Collision;
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

const WATER: u16 = 8;
/// As far as the camera goes back.
const REACH: f32 = 26.0;
/// (R) So many triangles, those of the nearest pieces first, are looked at for a step, and as many for
/// the camera: a packed house must not cost more than any other. The largest model has 2,698. A full
/// house of 9,999 pieces then takes 1 ms of a frame on a computer, 1.6 at the most.
const MOST: usize = 8000;
/// (R) Farther than this from where the last step ended somebody was put there.
const PUT_M: f32 = 0.05;
/// (R) A body is wider than a crack between two pieces: it stands so far beside an edge, too.
const LEDGE_M: f32 = 0.2;
/// (R) Meshes read in one frame, those nearest to the feet first.
const READS: usize = 8;
/// How high the body is wide, as in `ground::push_out`.
const CHEST: [f32; 2] = [STEP + PLAYER_RADIUS, 1.5];

type Triangle = [Vec3; 3];

/// The mesh of a model.
struct Mesh {
    triangles: Vec<Triangle>,
    min: Vec3,
    max: Vec3,
    /// From the model's own middle to its farthest corner.
    radius: f32,
}

impl Mesh {
    fn new(collision: &Collision) -> Option<Self> {
        let corners = || collision.vertices.iter().map(|v| Vec3::from(*v));
        if collision.material == WATER || collision.triangles.is_empty() || !corners().all(Vec3::is_finite) {
            return None;
        }
        Some(Self {
            triangles: collision.triangles.iter().map(|t| t.map(|i| collision.vertices[usize::from(i)].into())).collect(),
            min: corners().fold(Vec3::MAX, Vec3::min),
            max: corners().fold(Vec3::MIN, Vec3::max),
            radius: corners().map(Vec3::length).fold(0.0, f32::max),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub guid: u64,
    pub model: i32,
    pub feet: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

#[derive(Default)]
pub struct Solids {
    /// By model; `None` for those without a mesh.
    meshes: HashMap<i32, Option<Mesh>>,
    /// The pieces that the player or the camera can reach.
    near: Vec<Piece>,
    /// Whether the meshes of all those are read.
    ready: bool,
    /// Those beside the player in the last step, by guid.
    beside: HashMap<u64, Piece>,
    /// Pieces that the player is caught in. Their walls stop nobody until the player has left them: also
    /// what is hollow when it was put around the player (true), which somebody put into a room can leave
    /// by its door.
    free: HashMap<u64, bool>,
    /// Where the last step ended.
    left: Vec3,
}

impl Solids {
    /// Which pieces there are now. `load` reads the mesh of a model that is new here, if it has one; `Err` for
    /// a number that is no model, of which a server can invent any number.
    pub fn look(&mut self, at: Vec3, pieces: impl Iterator<Item = Piece>, load: impl Fn(i32) -> Result<Option<Collision>, ()>) {
        self.near.clear();
        let mut unread: HashMap<i32, (f32, Vec<Piece>)> = HashMap::new();
        for piece in pieces.filter(|piece| piece.scale > 0.0 && piece.feet.is_finite()) {
            let away = piece.feet.distance(at);
            match self.meshes.get(&piece.model) {
                Some(Some(mesh)) if away < REACH + mesh.radius * piece.scale => self.near.push(piece),
                Some(_) => {}
                None => {
                    let (least, those) = unread.entry(piece.model).or_insert((away, Vec::new()));
                    *least = least.min(away);
                    those.push(piece);
                }
            }
        }
        let mut unread: Vec<_> = unread.into_iter().collect();
        unread.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
        let (mut reads, mut unread) = (0, unread.into_iter());
        for (model, (_, those)) in unread.by_ref() {
            let Ok(collision) = load(model) else { continue };
            let mesh = self.meshes.entry(model).or_insert(collision.and_then(|collision| Mesh::new(&collision)));
            if let Some(mesh) = mesh {
                self.near.extend(those.into_iter().filter(|p| p.feet.distance(at) < REACH + mesh.radius * p.scale));
            }
            reads += 1;
            if reads == READS {
                break;
            }
        }
        self.ready = unread.next().is_none();
    }

    /// Whether everything that can carry the player is known: until then nobody is put on a floor.
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// Not in a house.
    pub fn clear(&mut self) {
        self.ready = true;
        self.near.clear();
        self.beside.clear();
        self.free.clear();
    }

    fn mesh(&self, piece: &Piece) -> Option<&Mesh> {
        self.meshes.get(&piece.model)?.as_ref()
    }

    /// The furniture that a step from `feet` can meet: `far` to the sides, and `high` over the head and below the
    /// feet. Who stands `still` is neither pushed nor lifted by what somebody puts there.
    pub fn around(&mut self, feet: Vec3, still: bool, far: f32, high: f32) -> Ground {
        let mut found = Ground::of_pieces(LEDGE_M);
        let far = far + PLAYER_RADIUS;
        let (low, high) = (feet - Vec3::new(far, high, far), feet + Vec3::new(far, 2.0 + high, far));
        let mut beside: Vec<_> = self.near.iter().filter_map(|piece| {
            let mesh = self.mesh(piece)?;
            if piece.feet.distance(piece.feet.clamp(low, high)) > mesh.radius * piece.scale {
                return None;
            }
            let place = stand(piece.feet, piece.yaw, piece.scale);
            let inverse = place.inverse();
            let (min, max) = within(&inverse, low, high);
            let own = inverse.transform_point3(feet);
            let away = own.distance(own.clamp(mesh.min, mesh.max)) * piece.scale;
            (min.cmple(mesh.max).all() && max.cmpge(mesh.min).all()).then_some((away, *piece, place, min, max))
        }).collect();
        beside.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Of all that the player is in the box of, what they stand on comes first.
        let (boxed, mut count) = (beside.partition_point(|(away, ..)| *away <= 0.0), 0);
        let mut carries = |piece: &Piece, place: &Mat4| {
            let Some(mesh) = self.mesh(piece).filter(|_| count < MOST) else { return false };
            count += mesh.triangles.len();
            let own = place.inverse().transform_point3(feet);
            let under = |t: &Triangle| ground::height_in(t, own).is_some_and(|y| (y - own.y).abs() * piece.scale < STEP);
            mesh.triangles.iter().any(|t| under(t) && ground::carries(t))
        };
        if boxed > 1 {
            beside[..boxed].sort_by_cached_key(|(_, piece, place, ..)| !carries(piece, place));
        }
        let put = feet.distance(self.left) > PUT_M;
        let mut free = HashMap::new();
        count = 0;
        for (_, piece, place, min, max) in &beside {
            let Some(mesh) = self.mesh(piece) else { continue };
            // What did not change could only be walked against.
            let new = put || self.beside.get(&piece.guid) != Some(piece);
            let held = self.free.get(&piece.guid).copied();
            let around = held == Some(true) || new && !put;
            let caught = match held {
                Some(_) if still => true,
                None if !new => inside(mesh, place, feet),
                _ => around && in_box(mesh, place, feet) || stuck(mesh, place, feet),
            };
            if caught {
                free.insert(piece.guid, around);
            }
            let there = |t: &&Triangle| {
                let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                low.cmple(*max).all() && high.cmpge(*min).all()
            };
            for t in mesh.triangles.iter().filter(there) {
                let t = t.map(|p| place.transform_point3(p));
                let wall = !ground::carries(&t);
                let lifts = still && !wall && ground::height_by(&t, feet, LEDGE_M).is_some_and(|y| y > feet.y + 0.01);
                if !(wall && caught) && !lifts {
                    found.add(t);
                }
            }
            count += mesh.triangles.len();
            if count >= MOST {
                break;
            }
        }
        (self.free, self.beside) = (free, beside.into_iter().map(|(_, piece, ..)| (piece.guid, piece)).collect());
        found
    }

    /// The same for the next step of the player.
    pub fn beside(&mut self, player: &Player, wish: &Wish, dt: f32) -> Ground {
        let still = player.standing() && wish.walk == Vec2::ZERO && !wish.jump;
        // In a frame nobody falls farther than this beyond the metres that are looked at anyway.
        let high = 3.0 + player.fall_speed().abs() * dt;
        self.around(player.feet, still, SPEED * dt + PUT_M, high)
    }

    pub fn stepped(&mut self, feet: Vec3) {
        self.left = feet;
    }

    /// How far along `ray` (from `from`, up to `reach`) no piece is in the way.
    pub fn clear_way(&self, from: Vec3, ray: Vec3, reach: f32) -> f32 {
        let mut met: Vec<_> = self.near.iter().filter_map(|piece| {
            let mesh = self.mesh(piece)?;
            // Past it, or not near the ray at all.
            let along = (piece.feet - from).dot(ray).clamp(0.0, reach);
            if (from + ray * along).distance(piece.feet) > mesh.radius * piece.scale || self.free.contains_key(&piece.guid) {
                return None;
            }
            let own = stand(piece.feet, piece.yaw, piece.scale).inverse();
            let (from, ray) = (own.transform_point3(from), own.transform_vector3(ray));
            let (a, b) = ((mesh.min - from) / ray, (mesh.max - from) / ray);
            let (into, out) = (a.min(b).max_element().max(0.0), a.max(b).min_element());
            // A ray along a side of the box has no number there; the triangles then tell.
            (!(into > out) && !(into >= reach)).then_some((into, mesh, from, ray))
        }).collect();
        met.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut nearest, mut count) = (reach, 0);
        for (into, mesh, from, ray) in met {
            if into >= nearest || count >= MOST {
                break;
            }
            count += mesh.triangles.len();
            nearest = mesh.triangles.iter().filter_map(|t| ground::hit(t, from, ray)).fold(nearest, f32::min);
        }
        nearest
    }
}

/// The box around a box, seen from another place.
fn within(own: &Mat4, low: Vec3, high: Vec3) -> (Vec3, Vec3) {
    let corner = |i: u8| {
        let pick = |bit: u8, low, high| if i & bit == 0 { low } else { high };
        own.transform_point3(Vec3::new(pick(1, low.x, high.x), pick(2, low.y, high.y), pick(4, low.z, high.z)))
    };
    (0..8).map(corner).fold((Vec3::MAX, Vec3::MIN), |(min, max), p| (min.min(p), max.max(p)))
}

/// Whether a body at `feet` is in the box around a piece, and not only a step below its top.
fn in_box(mesh: &Mesh, place: &Mat4, feet: Vec3) -> bool {
    let (own, size) = (place.inverse().transform_point3(feet), place.x_axis.length());
    let [low, high] = [STEP, CHEST[1] + PLAYER_RADIUS].map(|height| own.y + height / size);
    let away = own - own.clamp(mesh.min, mesh.max);
    low < mesh.max.y && high > mesh.min.y && away.x.hypot(away.z) < PLAYER_RADIUS / size
}

/// Whether the feet or the chest are in what is solid of a piece: the sides of these meshes face inwards, so
/// from there each way ends at a side that faces the body.
fn inside(mesh: &Mesh, place: &Mat4, feet: Vec3) -> bool {
    let own = place.inverse();
    [0.1, CHEST[0]].into_iter().any(|height| {
        let at = own.transform_point3(feet + Vec3::Y * height);
        let faces = |way: Vec3| {
            let met = mesh.triangles.iter().filter_map(|t| Some((ground::hit(t, at, way)?, ground::normal(t).dot(way))));
            met.min_by(|a, b| a.0.total_cmp(&b.0)).is_some_and(|(_, along)| along < 0.0)
        };
        at.cmpge(mesh.min).all() && at.cmple(mesh.max).all() && [Vec3::Y, Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z].into_iter().all(faces)
    })
}

/// Whether a body at `feet` touches the walls of a piece or is inside one.
fn stuck(mesh: &Mesh, place: &Mat4, feet: Vec3) -> bool {
    let own = place.inverse();
    let size = place.x_axis.length();
    let [chest, head] = CHEST.map(|height| own.transform_point3(feet + Vec3::Y * height));
    let near = PLAYER_RADIUS / size;
    let touches = |t: &Triangle| [chest, head].into_iter().any(|p| ground::closest(t, p).distance(p) < near);
    if mesh.triangles.iter().any(|t| !ground::carries(t) && touches(t)) {
        return true;
    }
    // The sides of these meshes face inwards, so the first one above is a top only from inside.
    let above = mesh.triangles.iter().filter_map(|t| Some((ground::hit(t, chest, Vec3::Y)?, ground::normal(t).y)));
    above.min_by(|a, b| a.0.total_cmp(&b.0)).is_some_and(|(_, up)| up < 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed box around the middle of its floor, its sides facing inwards as those of the game's files.
    fn block(size: Vec3) -> Collision {
        let vertices = (0..8u8).map(|i| {
            let side = |bit| if i & bit == 0 { -0.5 } else { 0.5 };
            [side(1) * size.x, (side(2) + 0.5) * size.y, side(4) * size.z]
        });
        let sides = [[0u16, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6], [0, 4, 6, 2], [1, 3, 7, 5]];
        let vertices: Vec<[f32; 3]> = vertices.collect();
        let middle = Vec3::Y * size.y / 2.0;
        let turned = |t: [u16; 3]| {
            let corners = t.map(|i| Vec3::from(vertices[usize::from(i)]));
            if ground::normal(&corners).dot(corners[0] - middle) > 0.0 { [t[0], t[2], t[1]] } else { t }
        };
        let triangles = sides.iter().flat_map(|&[a, b, c, d]| [turned([a, b, c]), turned([a, c, d])]).collect();
        Collision { material: 1, vertices, triangles }
    }

    const DOOR: i32 = 1;
    const STAIR: i32 = 2;
    const TALL: i32 = 3;

    struct House {
        land: Ground,
        solids: Solids,
        pieces: Vec<Piece>,
        player: Player,
        housed: bool,
    }

    impl House {
        fn new(pieces: Vec<Piece>) -> Self {
            let mut land = Ground::over(Vec2::splat(-50.0), Vec2::splat(50.0));
            let corner = |x, z| Vec3::new(x, 0.0, z);
            land.add([corner(-50.0, -50.0), corner(50.0, -50.0), corner(-50.0, 50.0)]);
            land.add([corner(50.0, 50.0), corner(50.0, -50.0), corner(-50.0, 50.0)]);
            let mut player = Player::new(Vec3::ZERO, 0.0);
            player.settle(&[&land]);
            Self { land, solids: Solids::default(), pieces, player, housed: true }
        }

        /// A wall of the land, three metres high.
        fn wall(&mut self, a: Vec2, b: Vec2) {
            let [a, b] = [a, b].map(|at| Vec3::new(at.x, 0.0, at.y));
            self.land.add([a, b, a + Vec3::Y * 3.0]);
            self.land.add([b + Vec3::Y * 3.0, b, a + Vec3::Y * 3.0]);
        }

        fn walk(&mut self, way: Vec2, frames: u32) -> Vec3 {
            for _ in 0..frames {
                self.frame(way, 1.0 / 60.0);
            }
            self.player.feet
        }

        fn frame(&mut self, way: Vec2, dt: f32) -> Vec3 {
            let load = |model| match model {
                DOOR => Ok(Some(block(Vec3::new(3.0, 3.0, 0.5)))),
                STAIR => Ok(Some(block(Vec3::new(2.0, 0.5, 2.0)))),
                TALL => Ok(Some(block(Vec3::splat(3.0)))),
                _ => Err(()),
            };
            let wish = Wish { walk: way, ..Wish::default() };
            self.solids.look(self.player.feet, self.pieces.iter().copied(), load);
            let furniture = self.housed.then(|| self.solids.beside(&self.player, &wish, dt));
            let around: Vec<_> = [&self.land].into_iter().chain(&furniture).collect();
            self.player.step(wish, &around, dt);
            self.solids.stepped(self.player.feet);
            self.player.feet
        }
    }

    fn piece(guid: u64, model: i32, feet: Vec3) -> Piece {
        Piece { guid, model, feet, yaw: std::f32::consts::FRAC_PI_2, scale: 1.0 }
    }

    /// Whoever stands in a door that shuts isn't moved, walks out, and then the door is a wall.
    #[test]
    fn a_door_that_shuts_on_the_player_lets_them_out_once() {
        let mut house = House::new(Vec::new());
        house.walk(Vec2::ZERO, 5);
        house.pieces.push(piece(1, DOOR, Vec3::new(0.0, 0.0, 0.1)));
        assert_eq!(house.walk(Vec2::ZERO, 60), Vec3::ZERO);
        assert!(house.walk(Vec2::Y, 60).z > 5.0);
        let back = house.walk(-Vec2::Y, 120).z;
        assert!((back - 0.35 - PLAYER_RADIUS).abs() < 0.02, "{back}");
        let camera = house.solids.clear_way(Vec3::new(0.0, 1.6, 3.0), -Vec3::Z, 9.0);
        assert!((camera - 2.65).abs() < 1e-3, "{camera}");
    }

    /// Blocks half a metre high each are stairs, with cracks between them, also in a house so full that
    /// not all of it can be looked at.
    #[test]
    fn stairs_carry_in_a_packed_house() {
        let stair = |i: u64| piece(i, STAIR, Vec3::new(3.0 + 2.15 * i as f32, 0.5 * i as f32, 0.0));
        let mut pieces: Vec<_> = (0..4).map(stair).collect();
        let far = |i: u64| Vec3::new((i % 100) as f32 * 0.02 + 3.0, 0.0, 1.45 + (i / 100) as f32 * 0.001);
        pieces.extend((4..9999).map(|i| piece(i, STAIR, far(i))));
        let mut house = House::new(pieces);
        house.walk(Vec2::X, 20);
        assert!(house.solids.beside.len() * 12 > MOST, "{}", house.solids.beside.len());
        let up = house.walk(Vec2::X, 46);
        assert!((up.y - 2.0).abs() < 1e-3 && up.x > 8.0, "{up}");
        // What is put down on somebody's feet lifts them only when they walk.
        house.pieces.push(piece(10_000, STAIR, up - Vec3::Y * 0.2));
        assert_eq!(house.walk(Vec2::ZERO, 30), up);
        assert!((house.walk(Vec2::X * 0.1, 5).y - 2.3).abs() < 1e-3);
    }

    /// Two blocks stand closer together than a body is wide. Who drops in between never ends in one of them, and
    /// gets out along the gap.
    #[test]
    fn a_narrow_gap_between_two_blocks_is_no_trap() {
        // Steps of 13 and of 20 cm.
        let runs = [(0.45, 60.0), (0.55, 60.0), (0.45, 40.0), (0.55, 40.0)];
        for ((gap, rate), i) in runs.into_iter().flat_map(|run| (0..32).map(move |i| (run, i))) {
            let away = (3.0 + gap) / 2.0;
            let mut house = House::new(vec![piece(1, TALL, Vec3::X * away), piece(2, TALL, -Vec3::X * away)]);
            house.player = Player::new(Vec3::new(0.01, 2.2, 0.0), 0.0);
            house.solids.stepped(house.player.feet);
            // They stood there before.
            house.solids.beside = house.pieces.iter().map(|piece| (piece.guid, *piece)).collect();
            let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.0);
            for _ in 0..90 {
                let at = house.frame(way, 1.0 / rate);
                let mid = Vec2::new(at.x.abs() - away, at.z).abs();
                assert!(mid.max_element() > 1.5 - 1e-3, "{gap} {way}: in a block at {at}");
            }
            let out = house.walk(Vec2::Y, 60);
            assert!(out.z.abs() > 1.8 || out.x.abs() > away + 1.8, "{gap} {way}: still there at {out}");
        }
    }

    /// The same between a block and a wall of the house, through which nobody gets out.
    #[test]
    fn a_narrow_gap_beside_a_wall_leads_along_it() {
        let gaps = [0.45, 0.55, 0.65].into_iter().flat_map(|gap| [(gap, 60.0), (gap, 40.0)]);
        for ((gap, rate), i) in gaps.flat_map(|run| (0..32).map(move |i| (run, i))) {
            let mut house = House::new(vec![piece(1, TALL, Vec3::X * (1.5 + gap))]);
            house.wall(Vec2::new(0.0, -20.0), Vec2::new(0.0, 20.0));
            house.player = Player::new(Vec3::new(gap / 2.0, 2.2, 0.0), 0.0);
            house.solids.stepped(house.player.feet);
            house.solids.beside = house.pieces.iter().map(|piece| (piece.guid, *piece)).collect();
            let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.0);
            for _ in 0..90 {
                let at = house.frame(way, 1.0 / rate);
                assert!(at.x > 0.0, "{gap} {way}: through the wall at {at}");
            }
            let out = house.walk(Vec2::Y, 60);
            assert!(out.x > 0.0 && (out.z.abs() > 1.8 || out.x > gap + 3.3), "{gap} {way}: still there at {out}");
        }
    }

    /// Outside a house nobody gets slim: a sharp corner of two walls holds.
    #[test]
    fn a_sharp_corner_outside_holds() {
        for (rate, i) in [60.0, 40.0].into_iter().flat_map(|rate| (0..32).map(move |i| (rate, i))) {
            let mut house = House::new(Vec::new());
            house.housed = false;
            let sides = [15f32, -15.0].map(|side| Vec2::from_angle(side.to_radians()));
            sides.into_iter().for_each(|side| house.wall(Vec2::ZERO, side * 30.0));
            house.player = Player::new(Vec3::X * 4.0, 0.0);
            let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.0);
            for _ in 0..90 {
                let at = house.frame(way, 1.0 / rate);
                assert!(at.x > 0.0 && at.z.abs() < at.x * 15f32.to_radians().tan(), "{way}: through the wall at {at}");
            }
        }
    }

    /// Who is somehow in a block after all walks out of it.
    #[test]
    fn who_is_in_a_block_walks_out() {
        let mut house = House::new(vec![piece(1, TALL, Vec3::ZERO)]);
        house.walk(Vec2::ZERO, 2);
        house.solids.free.clear();
        assert!(house.walk(Vec2::X, 60).x > 5.0);
    }

    /// A teleporter in a room with a ceiling 2.2 m up puts nobody on the roof.
    #[test]
    fn a_low_ceiling_is_not_the_floor_of_the_room_under_it() {
        let mut house = House::new(vec![piece(1, STAIR, Vec3::Y * 2.2)]);
        house.walk(Vec2::ZERO, 1);
        let furniture = house.solids.around(Vec3::ZERO, false, 0.0, 60.0);
        for y in [0.0, 0.4] {
            let mut player = Player::new(Vec3::Y * y, 0.0);
            assert!(player.settle(&[&house.land, &furniture]));
            assert_eq!(player.feet.y, 0.0);
        }
    }
}
