//! Snooze Isle: the ground as arithmetic, so that the page downloads none of it, and what stands where.
//! Metres; x is east, z is south, the sea is at 0.

/// Half the side of the square that has ground.
pub const HALF: f32 = 72.0;
/// The landing stage, whose deck is this high and goes along z.
pub const STAGE: [f32; 3] = [0.0, 0.30, 45.5];
pub const DECK: f32 = STAGE[1] + 0.345;
/// Where the player begins: on it, looking up the path at the porter.
pub const START: [f32; 3] = [0.0, DECK, 44.0];
pub const HUSH: [f32; 2] = [2.6, 25.0];
/// The lighthouse, whose lamp is out.
pub const LIGHTHOUSE: [f32; 2] = [-14.0, -26.0];
/// Where the bunnies are, and where their grandmother sleeps.
pub const MEADOW: [f32; 2] = [15.0, 1.0];
pub const HOLLOW: [f32; 2] = [27.0, -20.0];

/// The path: from the beach past the porter, then a fork to the lighthouse and one to the meadow.
const PATHS: [&[[f32; 2]]; 2] = [
    &[[0.0, 41.5], [0.5, 34.0], [0.0, 25.0], [-3.0, 14.0], [-10.0, 2.0], [-10.0, -10.0], [-14.0, -22.0]],
    &[[-3.0, 14.0], [6.0, 7.0], [15.0, 1.0], [22.0, -9.0], [26.0, -17.0]],
];

fn smooth(value: f32) -> f32 {
    let v = value.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// Soft noise from 0 to 1. `round`: after so many cells it begins again, for pictures that repeat; 0 for never.
pub fn noise(x: f32, z: f32, seed: i32, round: i32) -> f32 {
    let spot = |i: i32, k: i32| {
        let (i, k) = if round > 0 { (i.rem_euclid(round), k.rem_euclid(round)) } else { (i, k) };
        let mut n = (i.wrapping_mul(374_761_393) as u32)
            .wrapping_add(k.wrapping_mul(668_265_263) as u32)
            .wrapping_add((seed as u32).wrapping_mul(2_147_483_647));
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65_535.0
    };
    let (i, k) = (x.floor(), z.floor());
    let (a, b) = (smooth(x - i), smooth(z - k));
    let (i, k) = (i as i32, k as i32);
    let top = spot(i, k) + (spot(i + 1, k) - spot(i, k)) * a;
    let low = spot(i, k + 1) + (spot(i + 1, k + 1) - spot(i, k + 1)) * a;
    top + (low - top) * b
}

fn far([x, z]: [f32; 2], [px, pz]: [f32; 2]) -> f32 {
    (x - px).hypot(z - pz)
}

/// Metres to the middle of the path.
pub fn path(x: f32, z: f32) -> f32 {
    let along = |pair: &[[f32; 2]]| {
        let ([ax, az], [bx, bz]) = (pair[0], pair[1]);
        let (dx, dz) = (bx - ax, bz - az);
        let t = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        far([x, z], [ax + dx * t, az + dz * t])
    };
    PATHS.iter().flat_map(|way| way.windows(2)).map(along).fold(f32::MAX, f32::min)
}

pub fn height(x: f32, z: f32) -> f32 {
    let (angle, away) = (z.atan2(x), x.hypot(z));
    let shore = 47.0 + 4.0 * (3.0 * angle + 0.6).sin() + 2.5 * (5.0 * angle + 1.0).sin();
    let land = smooth((shore + 10.0 - away) / 20.0);
    let waves = 1.5 * (noise(x / 17.0, z / 17.0, 3, 0) - 0.5) + 0.35 * (noise(x / 5.0, z / 5.0, 5, 0) - 0.5);
    // The lighthouse stands on a hill with a flat top, the grandmother sleeps in a hollow with a rim.
    let hill = (9.5 * smooth(1.16 - far([x, z], LIGHTHOUSE) / 25.0)).min(8.2);
    let ring = far([x, z], HOLLOW);
    let hollow = 1.7 * smooth(1.0 - (ring - 13.0).abs() / 5.0) * smooth(path(x, z) / 5.0);
    let level = 1.0 - 0.8 * smooth(1.4 - path(x, z) / 5.0);
    -5.0 + land * (7.4 + waves * level + hill + hollow)
}

/// How much of the ground is sand, bare earth, rock and clover, each from 0 to 1.
pub fn cover(x: f32, z: f32) -> [f32; 4] {
    let y = height(x, z);
    let edge = noise(x / 2.3, z / 2.3, 9, 0) - 0.5;
    let slope = (height(x + 0.5, z) - height(x - 0.5, z)).hypot(height(x, z + 0.5) - height(x, z - 0.5));
    let sand = smooth((1.75 - y + 0.7 * edge) / 0.8);
    let earth = smooth((2.0 - path(x, z) + 1.3 * edge) / 1.1) * (1.0 - sand);
    let rock = smooth((slope - 0.62 + 0.25 * edge) / 0.25);
    let clover = smooth((noise(x / 8.0, z / 8.0, 21, 0) - 0.55 + 0.2 * edge) / 0.18);
    [sand, earth, rock, clover]
}

/// Where somebody can walk: not into the sea.
pub fn dry(x: f32, z: f32) -> bool {
    let stage = (x - STAGE[0]).abs() < 1.15 && (z - STAGE[2]).abs() < 4.85;
    stage || x.abs() < HALF - 2.0 && z.abs() < HALF - 2.0 && height(x, z) > -0.35
}

/// A thing that stands on the island: its model, place, turn and size.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub model: &'static str,
    pub at: [f32; 3],
    pub turn: f32,
    pub scale: f32,
}

/// Everything that stands still. Scattered by numbers, so it is the same for everybody.
pub fn things() -> Vec<Thing> {
    let thing = |model, x: f32, z: f32, turn, scale, sunk| Thing { model, at: [x, height(x, z) - sunk, z], turn, scale };
    let mut out = vec![
        thing("lighthouse", LIGHTHOUSE[0], LIGHTHOUSE[1], 0.0, 1.0, 0.15),
        thing("bench", 5.4, 27.4, -1.9, 1.0, 0.02),
        thing("signpost", -4.6, 15.6, 0.3, 1.0, 0.05),
        Thing { model: "stage", at: STAGE, turn: 0.0, scale: 1.0 },
        thing("rock", HOLLOW[0] + 9.0, HOLLOW[1] - 7.0, 1.0, 2.2, 0.5),
        thing("rock", HOLLOW[0] - 9.5, HOLLOW[1] - 7.5, 2.6, 1.7, 0.4),
        thing("rock", -9.0, 41.0, 0.4, 1.3, 0.3),
        thing("rock", 13.0, 40.5, 4.0, 1.0, 0.2),
    ];
    let free = |x: f32, z: f32, room: f32| {
        path(x, z) > room
            && far([x, z], HUSH) > room + 2.0
            && far([x, z], LIGHTHOUSE) > room + 5.0
            && far([x, z], HOLLOW) > 11.0
            && far([x, z], MEADOW) > 9.0
    };
    for n in 0..150u16 {
        let (turn, away) = (f32::from(n) * 2.399_963, 3.7 * f32::from(n).sqrt() + 3.0);
        let (x, z) = (away * turn.cos(), away * turn.sin());
        let y = height(x, z);
        let size = 0.8 + 0.5 * noise(f32::from(n) * 0.7, 0.5, 31, 0);
        if y > 2.0 && n % 3 == 0 && free(x, z, 4.2) {
            out.push(thing(if n % 2 == 0 { "tree" } else { "pine" }, x, z, turn, size, 0.15));
        } else if y > 1.2 && n % 7 == 1 && free(x, z, 2.5) {
            out.push(thing("rock", x, z, turn, size * 0.7, 0.2));
        } else if y > 2.0 && free(x, z, 1.8) {
            out.push(thing("bush", x, z, turn, size, 0.08));
        }
    }
    out
}

/// Tufts of grass and flowers: place, turn, size and which of the four pictures.
pub fn tufts() -> Vec<([f32; 3], f32, f32, usize)> {
    let mut out = Vec::new();
    for n in 0..2600u16 {
        let k = f32::from(n);
        let (x, z) = ((noise(k * 1.37, 0.5, 41, 0) - 0.5) * 100.0, (noise(0.5, k * 1.71, 43, 0) - 0.5) * 100.0);
        let [sand, earth, rock, clover] = cover(x, z);
        if sand + earth + rock > 0.15 || far([x, z], LIGHTHOUSE) < 4.5 {
            continue;
        }
        let which = if clover > 0.4 { 1 + usize::from(n % 3) } else if n % 9 == 0 { 1 } else { 0 };
        out.push(([x, height(x, z) - 0.04, z], k * 2.4, 0.75 + 0.6 * noise(k, 2.5, 47, 0), which));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_stands_on_dry_ground_and_the_way_there_is_open() {
        for [x, z] in [HUSH, LIGHTHOUSE, MEADOW, HOLLOW] {
            assert!(height(x, z) > 0.5, "{x} {z}: {}", height(x, z));
        }
        assert!(dry(START[0], START[2]) && DECK - height(0.0, STAGE[2] - 4.6) < 0.55, "{}", height(0.0, STAGE[2] - 4.6));
        // No step of the path is too steep to walk (50 degrees), and none is wet.
        for way in PATHS {
            for pair in way.windows(2) {
                for step in 0..100u8 {
                    let t = f32::from(step) / 100.0;
                    let at = |t: f32| [pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t];
                    let ([x, z], [nx, nz]) = (at(t), at(t + 0.01));
                    let rise = (height(nx, nz) - height(x, z)).abs() / far([x, z], [nx, nz]);
                    assert!(rise < 0.9, "{x} {z}: {rise}");
                    assert!(dry(x, z), "{x} {z}");
                }
            }
        }
        // The square of ground ends under the sea.
        for step in -70..70i8 {
            let s = f32::from(step);
            for [x, z] in [[s, -HALF], [s, HALF], [-HALF, s], [HALF, s]] {
                assert!(height(x, z) < -2.0, "{x} {z}: {}", height(x, z));
            }
        }
    }
}
