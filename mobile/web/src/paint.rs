//! What the page makes for itself instead of downloading it: the ground, its pictures, the grass, the sea
//! and the sky.
use crate::{
    gpu::Gpu,
    ground::Ground,
    island::{self, HALF, noise},
    scene::{self, Environment, Geometry, Instance, Layouts, Mesh, Model, ModelVertex, Part, Ring, Sphere, Terrain, TerrainVertex, Tile},
};
use fr_assets::{Format, Image, dme};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::{f32::consts::PI, sync::Arc};

type View = Arc<wgpu::TextureView>;

/// A picture and all its smaller copies.
pub fn image(width: u32, height: u32, texels: Vec<[u8; 4]>) -> Image {
    let mut mips = vec![texels.concat()];
    let (mut w, mut h) = (width as usize, height as usize);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let above = &mips[mips.len() - 1];
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, k)| ((y * 2 + k).min(h - 1) * w + (x * 2 + i).min(w - 1)) * 4);
                // Clear texels have no colour of their own to give.
                let weight: u32 = four.iter().map(|at| u32::from(above[at + 3]) + 1).sum();
                for channel in 0..3 {
                    let sum: u32 = four.iter().map(|at| u32::from(above[at + channel]) * (u32::from(above[at + 3]) + 1)).sum();
                    next.push((sum / weight) as u8);
                }
                next.push((four.iter().map(|at| u32::from(above[at + 3])).sum::<u32>() / 4) as u8);
            }
        }
        mips.push(next);
        (w, h) = (nw, nh);
    }
    Image { format: Format::Rgba8, width, height, mips }
}

/// A PNG as the DDS file that the models ask for.
pub fn dds(png: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("a picture is too large")?];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let texels = match info.color_type {
        png::ColorType::Rgba => bytes.chunks_exact(4).map(|t| [t[0], t[1], t[2], t[3]]).collect(),
        png::ColorType::Rgb => bytes.chunks_exact(3).map(|t| [t[0], t[1], t[2], 255]).collect(),
        other => return Err(format!("a picture has colours of the kind {other:?}")),
    };
    let image = image(info.width, info.height, texels);
    let mut out = b"DDS ".to_vec();
    let head = [124, 0x2_100f, info.height, info.width, info.width * 4, 0, image.mips.len() as u32];
    let format = [32, 0x41, 0, 32, 0xff, 0xff00, 0xff_0000, 0xff00_0000, 0x40_1008, 0, 0, 0, 0];
    for word in head.into_iter().chain([0; 11]).chain(format) {
        out.extend(word.to_le_bytes());
    }
    image.mips.iter().for_each(|mip| out.extend(mip));
    Ok(out)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn drawn(gpu: &Gpu, side: u32, texel: impl Fn(f32, f32) -> [f32; 4]) -> Result<View, String> {
    let at = |i: u32| (i as f32 + 0.5) / side as f32;
    let texels = (0..side * side).map(|i| texel(at(i % side), at(i / side)).map(byte)).collect();
    gpu.texture(&image(side, side, texels)).map(Arc::new).map_err(|e| e.to_string())
}

/// Noise that repeats at the picture's edges.
fn grain(u: f32, v: f32, cells: i32, seed: i32) -> f32 {
    noise(u * cells as f32, v * cells as f32, seed, cells)
}

fn shade(color: [f32; 3], light: f32, gloss: f32) -> [f32; 4] {
    [color[0] * light, color[1] * light, color[2] * light, gloss]
}

fn layers(gpu: &Gpu) -> Result<[View; 5], String> {
    const SIDE: u32 = 256;
    // Blades: noise pulled long, in two directions.
    let blades = |u: f32, v: f32, seed| {
        let bend = (grain(u, v, 6, seed + 1) - 0.5) * 0.06;
        noise((u + bend).rem_euclid(1.0) * 72.0, v * 24.0, seed, 72)
    };
    let grass = drawn(gpu, SIDE, |u, v| {
        let k = 0.28 * blades(u, v, 1) + 0.44 * grain(u, v, 52, 2) + 0.28 * grain(u, v, 7, 3);
        shade([0.42 + 0.12 * grain(u, v, 5, 4), 0.60, 0.21], 0.68 + 0.44 * k, 0.05)
    })?;
    let clover = drawn(gpu, SIDE, |u, v| {
        let spot = grain(u, v, 34, 5);
        let k = 0.5 * grain(u, v, 60, 6) + 0.5 * spot;
        let flower = (spot > 0.93) as u8 as f32;
        let green = shade([0.30, 0.55, 0.22], 0.64 + 0.56 * k, 0.05);
        let white = [0.93, 0.92, 0.86, 0.05];
        std::array::from_fn(|i| green[i] + (white[i] - green[i]) * flower)
    })?;
    // Flat stones, each of its own colour, with earth between them: which one is nearest, and how much nearer than the next.
    const STONES: i32 = 7;
    let stones = |u: f32, v: f32| {
        let (x, y) = (u * STONES as f32, v * STONES as f32);
        let mut near = [(9.0f32, 0, 0); 2];
        for k in -1..=1 {
            for i in -1..=1 {
                let (ci, ck) = (x.floor() as i32 + i, y.floor() as i32 + k);
                let spot = |seed| noise(ci as f32, ck as f32, seed, STONES);
                let far = (ci as f32 + 0.12 + 0.76 * spot(121) - x).hypot(ck as f32 + 0.12 + 0.76 * spot(122) - y);
                if far < near[0].0 {
                    near = [(far, ci, ck), near[0]];
                } else if far < near[1].0 {
                    near[1] = (far, ci, ck);
                }
            }
        }
        (near[1].0 - near[0].0, noise(near[0].1 as f32, near[0].2 as f32, 123, STONES))
    };
    let earth = drawn(gpu, 512, |u, v| {
        let k = 0.5 * grain(u, v, 14, 7) + 0.3 * grain(u, v, 48, 8) + 0.2 * grain(u, v, 110, 9);
        let (gap, which) = stones(u + 0.012 * (grain(u, v, 22, 18) - 0.5), v + 0.012 * (grain(u, v, 22, 19) - 0.5));
        let stone = ((gap - 0.07) * 13.0).clamp(0.0, 1.0);
        // A light rim, as if the stone were a little round.
        let rim = 1.0 + 0.16 * (1.0 - ((gap - 0.17).abs() * 14.0).min(1.0));
        let soil = shade([0.52, 0.36, 0.22], 0.62 + 0.44 * k, 0.03);
        let color = Vec3::new(0.50, 0.62, 0.63).lerp(Vec3::new(0.78, 0.72, 0.60), which);
        let gray = shade(color.to_array(), (0.70 + 0.46 * k) * rim, 0.14);
        std::array::from_fn(|i| soil[i] + (gray[i] - soil[i]) * stone)
    })?;
    let rock = drawn(gpu, SIDE, |u, v| {
        let k = 0.45 * grain(u, v, 6, 11) + 0.3 * grain(u, v, 18, 12) + 0.25 * grain(u, v, 70, 13);
        let crack = 1.0 - 0.45 * (1.0 - ((grain(u, v, 9, 14) - 0.5).abs() * 26.0).min(1.0));
        shade([0.42, 0.60, 0.68], (0.66 + 0.55 * k) * crack, 0.14)
    })?;
    let sand = drawn(gpu, SIDE, |u, v| {
        let ripple = (2.0 * PI * (v * 9.0 + 0.5 * grain(u, v, 5, 15))).sin();
        let k = 0.5 + 0.10 * ripple + 0.25 * (grain(u, v, 90, 16) - 0.5) + 0.2 * (grain(u, v, 10, 17) - 0.5);
        shade([0.93, 0.76, 0.52], 0.76 + 0.36 * k, 0.05)
    })?;
    Ok([grass, clover, earth, rock, sand])
}

/// The ground to see and to walk on.
pub fn ground(gpu: &Gpu, layouts: &Layouts) -> Result<(Terrain, Ground), String> {
    /// Metres between two corners, and corners along a side of one tile.
    const STEP: f32 = 1.0;
    const TILE: usize = 24;
    let across = (2.0 * HALF / STEP) as usize;
    let at = |i: usize| i as f32 * STEP - HALF;
    let heights: Vec<f32> = (0..(across + 1).pow(2)).map(|n| island::height(at(n % (across + 1)), at(n / (across + 1)))).collect();
    let corner = |i: usize, k: usize| Vec3::new(at(i), heights[k * (across + 1) + i], at(k));
    let mut vertices = Vec::with_capacity(heights.len());
    for k in 0..=across {
        for i in 0..=across {
            let near = |i: isize, k: isize| corner(i.clamp(0, across as isize) as usize, k.clamp(0, across as isize) as usize).y;
            let (x, z) = (i as isize, k as isize);
            let normal = Vec3::new(near(x - 1, z) - near(x + 1, z), 2.0 * STEP, near(x, z - 1) - near(x, z + 1)).normalize();
            let p = corner(i, k);
            let light = byte(0.415 + 0.10 * noise(p.x / 9.0, p.z / 9.0, 61, 0));
            let uv = [i as f32 / across as f32, k as f32 / across as f32];
            vertices.push(TerrainVertex {
                position: p.to_array(),
                normal: scene::snorm(normal.to_array()),
                color: [light, light, light, 255],
                glow: [0; 4],
                uv: [uv[0], uv[1], uv[0], uv[1]],
            });
        }
    }
    let mut walk = Ground::over(Vec2::splat(-HALF + 1.0), Vec2::splat(HALF - 1.0));
    let mut indices: Vec<u32> = Vec::with_capacity(across * across * 6);
    let mut bounds = Vec::new();
    for tk in (0..across).step_by(TILE) {
        for ti in (0..across).step_by(TILE) {
            let first = indices.len() as u32;
            let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
            for k in tk..(tk + TILE).min(across) {
                for i in ti..(ti + TILE).min(across) {
                    let four = [(i, k), (i + 1, k), (i, k + 1), (i + 1, k + 1)];
                    for three in [[0, 1, 2], [1, 3, 2]] {
                        let points = three.map(|n: usize| corner(four[n].0, four[n].1));
                        indices.extend(three.map(|n| (four[n].1 * (across + 1) + four[n].0) as u32));
                        if points.iter().any(|p| p.y > -3.0) {
                            walk.add(points);
                        }
                        (min, max) = points.iter().fold((min, max), |(a, b), p| (a.min(*p), b.max(*p)));
                    }
                }
            }
            bounds.push((first..indices.len() as u32, Sphere { center: (min + max) * 0.5, radius: (max - min).length() * 0.5 }));
        }
    }
    walk.is_land();
    const MASK: u32 = 320;
    let mask = (0..MASK * MASK).flat_map(|i| {
        let at = |i: u32| ((i as f32 + 0.5) / MASK as f32 * 2.0 - 1.0) * HALF;
        let [sand, earth, rock, clover] = island::cover(at(i % MASK), at(i / MASK));
        // Which channel is which layer: see `terrain_fs`.
        [clover, rock, sand, earth].map(byte)
    });
    let mask = Image { format: Format::Rgba8, width: MASK, height: MASK, mips: vec![mask.collect()] };
    let mask = gpu.texture(&mask).map_err(|e| e.to_string())?;
    let views = layers(gpu)?;
    // Metres that one copy of each picture covers.
    let repeats = [3.1, 2.7, 4.6, 5.3, 4.1].map(|metres: f32| (2.0 * HALF / metres).round());
    let tiles = bounds
        .into_iter()
        .map(|(indices, bounds)| {
            let [a, b, c, d, e] = views.each_ref().map(|view| &**view);
            Tile { indices, bounds, layers: layouts.terrain(gpu, repeats, [&mask, a, b, c, d, e]), _textures: views.to_vec() }
        })
        .collect();
    let terrain = Terrain {
        tiles,
        vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&vertices)),
        indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
    };
    Ok((terrain, walk))
}

fn vertex(position: Vec3, normal: Vec3, uv: [f32; 2]) -> ModelVertex {
    ModelVertex { position: position.to_array(), normal: scene::snorm(normal.to_array()), uv: [uv[0], uv[1], 0.0, 0.0], weights: [0; 4], bones: [0; 4] }
}

/// Something of our own shape that stands where its corners say.
fn standing(gpu: &Gpu, vertices: &[ModelVertex], indices: &[u32], kind: dme::Kind, material: wgpu::BindGroup, textures: Vec<View>, id: u64) -> Instance {
    let points = || vertices.iter().map(|v| Vec3::from(v.position));
    let (min, max) = points().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let bounds = Sphere { center: (min + max) * 0.5, radius: (max - min).length() * 0.5 };
    let mesh = Mesh {
        vertices: gpu.buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(vertices)),
        indices: gpu.buffer(wgpu::BufferUsages::INDEX, bytemuck::cast_slice(indices)),
    };
    let model = dme::Model { materials: Vec::new(), min: min.to_array(), max: max.to_array(), meshes: Vec::new(), bones: Vec::new() };
    let part = Part { mesh: 0, indices: vec![0..indices.len() as u32], kind, shades: false, z_range: 0.0, material, _textures: textures };
    let model = Model { geometry: Arc::new(Geometry { model, meshes: vec![mesh] }), parts: vec![part], bounds };
    Instance { model: Arc::new(model), placement: scene::placement(Mat4::IDENTITY), bounds, id, skin: None }
}

/// Grass and flowers, a model for each part of the island so that what is behind one is not drawn.
pub fn grass(gpu: &Gpu, layouts: &Layouts, picture: View, white: &View) -> Vec<Instance> {
    const CELL: f32 = 20.0;
    let mut cells = std::collections::BTreeMap::<(i32, i32), (Vec<ModelVertex>, Vec<u32>)>::new();
    for (at, turn, size, which) in island::tufts() {
        let (vertices, indices) = cells.entry(((at[0] / CELL).floor() as i32, (at[2] / CELL).floor() as i32)).or_default();
        let corner = Vec2::new((which % 2) as f32, (which / 2) as f32) * 0.5;
        for half in [0.0, PI * 0.5] {
            let side = Vec3::new((turn + half).cos(), 0.0, (turn + half).sin()) * 0.42 * size;
            let first = vertices.len() as u32;
            for (s, t) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                // A little less than the whole tile, or its neighbour shows at the edge.
                let uv = corner + Vec2::new(0.25 + s * 0.24, 0.49 - t * 0.48);
                let place = Vec3::from(at) + side * s + Vec3::Y * 0.62 * size * t;
                vertices.push(vertex(place, (Vec3::Y + side * s * 0.4).normalize(), uv.to_array()));
            }
            indices.extend([0, 1, 2, 1, 3, 2].map(|n| first + n));
        }
    }
    let make = |(n, (vertices, indices)): (u64, (Vec<_>, Vec<_>))| {
        let material = layouts.material(gpu, [1.0; 3], 1, [&picture, white]);
        standing(gpu, &vertices, &indices, dme::Kind::Cutout, material, vec![picture.clone(), white.clone()], 1 << 40 | n)
    };
    (0..).zip(cells.into_values()).map(make).collect()
}

/// The sea, as far as one sees.
pub fn sea(gpu: &Gpu, layouts: &Layouts, white: &View) -> Result<Instance, String> {
    let ripples = drawn(gpu, 128, |u, v| {
        let wave = |seed| 0.5 * grain(u, v, 7, seed) + 0.32 * grain(u, v, 15, seed + 1) + 0.18 * grain(u, v, 31, seed + 2);
        [wave(71), wave(81), 1.0, 1.0]
    })?;
    const FAR: f32 = 440.0;
    let corners = [(-FAR, -FAR), (FAR, -FAR), (-FAR, FAR), (FAR, FAR)].map(|(x, z)| vertex(Vec3::new(x, 0.0, z), Vec3::Y, [0.0; 2]));
    let material = layouts.material(gpu, [0.10, 0.37, 0.46], 1, [&ripples, white]);
    Ok(standing(gpu, &corners, &[0, 1, 2, 1, 3, 2], dme::Kind::Water, material, vec![ripples, white.clone()], 1 << 41))
}

const AMBIENT: (u32, u32) = (16, 16);
const DOME: (u32, u32) = (4, 128);

fn between(stops: &[(f32, [f32; 3])], at: f32) -> Vec3 {
    let after = stops.iter().position(|(place, _)| *place >= at).unwrap_or(stops.len() - 1).max(1);
    let ((a, low), (b, high)) = (stops[after - 1], stops[after]);
    Vec3::from(low).lerp(high.into(), ((at - a) / (b - a)).clamp(0.0, 1.0))
}

/// The two small pictures of the sky's light: from the ground up, and from the zenith down.
fn sky_light(dusk: f32) -> [Vec<Vec3>; 2] {
    let both = |day: Vec3, night: Vec3| day.lerp(night, dusk);
    let ambient = |up: f32| {
        both(
            between(&[(0.0, [0.42, 0.40, 0.34]), (0.5, [0.62, 0.66, 0.68]), (1.0, [0.70, 0.80, 0.92])], up),
            between(&[(0.0, [0.24, 0.22, 0.30]), (0.5, [0.46, 0.40, 0.50]), (1.0, [0.38, 0.42, 0.66])], up),
        )
    };
    let dome = |down: f32| {
        both(
            between(&[(0.0, [0.24, 0.50, 0.86]), (0.3, [0.42, 0.68, 0.94]), (0.5, [0.84, 0.93, 0.97]), (0.515, [0.20, 0.46, 0.56]), (1.0, [0.10, 0.34, 0.44])], down),
            between(&[(0.0, [0.10, 0.12, 0.34]), (0.3, [0.27, 0.24, 0.50]), (0.44, [0.70, 0.42, 0.50]), (0.5, [0.98, 0.66, 0.44]), (0.515, [0.16, 0.20, 0.36]), (1.0, [0.08, 0.13, 0.26])], down),
        )
    };
    let rows = |(width, height): (u32, u32), color: &dyn Fn(f32) -> Vec3| {
        (0..width * height).map(|i| color(((i / width) as f32 + 0.5) / height as f32)).collect()
    };
    [rows(AMBIENT, &ambient), rows(DOME, &dome)]
}

/// Clouds around the horizon and far islands under them.
fn horizon(gpu: &Gpu) -> Result<View, String> {
    let (width, height) = (1024u32, 128u32);
    let texels = (0..width * height).map(|i| {
        let (u, v) = (((i % width) as f32 + 0.5) / width as f32, 1.0 - ((i / width) as f32 + 0.5) / height as f32);
        let soft = |cells: i32, tall: f32, seed| noise(u * cells as f32, v * tall, seed, cells);
        let puff = 0.52 * soft(14, 3.0, 91) + 0.28 * soft(36, 7.0, 92) + 0.14 * soft(90, 16.0, 93) + 0.06 * soft(200, 34.0, 94);
        // Flat below, heaped above.
        let shape = puff - 0.40 - 0.42 * (v - 0.42).abs().powf(1.1) - if v < 0.22 { (0.22 - v) * 1.6 } else { 0.0 };
        let cloud = (shape * 7.0).clamp(0.0, 1.0);
        let light = (0.80 + 0.9 * (0.52 * soft(14, 3.0, 91) + 0.28 * soft(36, 7.0, 92) - 0.52 * noise(u * 14.0, v * 3.0 + 0.35, 91, 14)) + 0.22 * v).clamp(0.62, 1.0);
        // Far islands, soft hills that come out of the sea (which is at 0.111) and go back into it.
        let hills = noise(u * 7.0, 0.5, 95, 7) + 0.18 * noise(u * 34.0, 0.5, 96, 34) + 0.05 * noise(u * 130.0, 0.5, 97, 130);
        let land = 0.075 + 0.15 * (hills - 0.52).max(0.0);
        if v < land {
            return [0.56, 0.69, 0.77, ((land - v) * 90.0).min(0.85)].map(byte);
        }
        [light, light, (light + 0.03).min(1.0), cloud * 0.92].map(byte)
    });
    gpu.texture(&image(width, height, texels.collect())).map(Arc::new).map_err(|e| e.to_string())
}

pub fn environment(gpu: &Gpu) -> Result<Environment, String> {
    let flat = |(width, height): (u32, u32)| {
        gpu.texture(&Image { format: Format::Rgba8, width, height, mips: vec![vec![255; (width * height * 4) as usize]] }).map_err(|e| e.to_string())
    };
    // The sharper the mirror, the smaller and the brighter the sun in it.
    let glints: Vec<u8> = (0..32 * 16)
        .flat_map(|i| {
            let (across, gloss) = ((i % 32) as f32 / 31.0, (i / 32) as f32 / 15.0);
            let light = byte(across.powf(8.0 + 90.0 * gloss) * gloss * 0.8);
            [light, light, light, 255]
        })
        .collect();
    let mut out = Environment {
        to_sun: Vec3::Y,
        sun_color: Vec3::ONE,
        ambient: 1.0,
        fog_color: Vec3::ONE,
        fog_range: Vec4::new(40.0, 520.0, 250.0, 420.0),
        ambient_map: flat(AMBIENT)?,
        dome_map: flat(DOME)?,
        rings: vec![Ring { map: horizon(gpu)?, color: Vec4::ONE, range: Vec2::new(-3.0, 24.0) }],
        glint_map: gpu.texture(&Image { format: Format::Rgba8, width: 32, height: 16, mips: vec![glints] }).map_err(|e| e.to_string())?,
    };
    set_hour(gpu, &mut out, 0.0);
    Ok(out)
}

/// `dusk`: 0 for a late afternoon, 1 for the evening after it.
pub fn set_hour(gpu: &Gpu, out: &mut Environment, dusk: f32) {
    let both = |day: [f32; 3], night: [f32; 3]| Vec3::from(day).lerp(night.into(), dusk);
    out.to_sun = both([0.62, 0.62, 0.42], [0.86, 0.20, 0.30]).normalize();
    out.sun_color = both([0.98, 0.88, 0.68], [0.72, 0.42, 0.32]);
    out.fog_color = both([0.80, 0.90, 0.95], [0.72, 0.50, 0.50]);
    out.rings[0].color = both([1.0, 1.0, 1.0], [0.95, 0.62, 0.62]).extend(1.0);
    let [ambient, dome] = sky_light(dusk);
    gpu.repaint(&out.ambient_map, &ambient);
    gpu.repaint(&out.dome_map, &dome);
}
