use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::galebone::scene::{OCEAN_RADIUS, SKY_RADIUS};

#[derive(Resource, Default, Clone)]
pub struct GaleboneMeshes {
    pub sky_dome: Handle<Mesh>,
    pub ocean_disc: Handle<Mesh>,
    pub sea_stacks: [Handle<Mesh>; 4],
    pub foam_collar: Handle<Mesh>,
    pub waterfall: Handle<Mesh>,
    pub bridge_span: Handle<Mesh>,
    pub lantern: Handle<Mesh>,
    pub piston_buttress: Handle<Mesh>,
    pub piston_core: Handle<Mesh>,
    pub bone_rib: Handle<Mesh>,
    pub crystal_floor: Handle<Mesh>,
    pub crystal_rim: Handle<Mesh>,
    pub louver_blade: Handle<Mesh>,
    pub truss_rod: Handle<Mesh>,
    pub damper_sphere: Handle<Mesh>,
    pub damper_ring: Handle<Mesh>,
    pub damper_tether: Handle<Mesh>,
    pub crown_halo: Handle<Mesh>,
    pub wind_ribbon: Handle<Mesh>,
    pub lightning_bolts: [Handle<Mesh>; 3],
    pub spark: Handle<Mesh>,
    pub debris_chunk: Handle<Mesh>,
    pub splash_puff: Handle<Mesh>,
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    fn vertex(&mut self, p: [f32; 3], n: [f32; 3], uv: [f32; 2], col: [f32; 4]) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(p);
        self.normals.push(n);
        self.uvs.push(uv);
        self.colors.push(col);
        i
    }

    fn tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, ca: [f32; 4], cb: [f32; 4], cc: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let i0 = self.vertex(
            a.to_array(),
            n.to_array(),
            [a.x * 0.25 + 0.5, a.z * 0.25 + 0.5],
            ca,
        );
        let i1 = self.vertex(
            b.to_array(),
            n.to_array(),
            [b.x * 0.25 + 0.5, b.z * 0.25 + 0.5],
            cb,
        );
        let i2 = self.vertex(
            c.to_array(),
            n.to_array(),
            [c.x * 0.25 + 0.5, c.z * 0.25 + 0.5],
            cc,
        );
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    fn fan(&mut self, center: Vec3, ring: &[Vec3], up: bool, col: [f32; 4]) {
        let n = if up { Vec3::Y } else { -Vec3::Y };
        let count = ring.len();
        let ic = self.vertex(center.to_array(), n.to_array(), [0.5, 0.5], col);
        for s in 0..count {
            let cur = ring[s];
            let next = ring[(s + 1) % count];
            let i_cur = self.vertex(
                cur.to_array(),
                n.to_array(),
                [cur.x * 0.25 + 0.5, cur.z * 0.25 + 0.5],
                col,
            );
            let i_next = self.vertex(
                next.to_array(),
                n.to_array(),
                [next.x * 0.25 + 0.5, next.z * 0.25 + 0.5],
                col,
            );
            if up {
                self.indices.extend_from_slice(&[ic, i_next, i_cur]);
            } else {
                self.indices.extend_from_slice(&[ic, i_cur, i_next]);
            }
        }
    }

    fn merge(&mut self, other: Builder, offset: Vec3, scale: Vec3) {
        let base = self.positions.len() as u32;
        for p in other.positions {
            self.positions
                .push((Vec3::from_array(p) * scale + offset).to_array());
        }
        self.normals.extend(other.normals);
        self.uvs.extend(other.uvs);
        self.colors.extend(other.colors);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

fn quad_normal(
    b: &mut Builder,
    a: Vec3,
    bb: Vec3,
    c: Vec3,
    d: Vec3,
    n: Vec3,
    ca: [f32; 4],
    cb: [f32; 4],
    cc: [f32; 4],
    cd: [f32; 4],
) {
    let na = n.to_array();
    let i0 = b.vertex(a.to_array(), na, [a.x * 0.25 + 0.5, a.z * 0.25 + 0.5], ca);
    let i1 = b.vertex(bb.to_array(), na, [bb.x * 0.25 + 0.5, bb.z * 0.25 + 0.5], cb);
    let i2 = b.vertex(c.to_array(), na, [c.x * 0.25 + 0.5, c.z * 0.25 + 0.5], cc);
    let i3 = b.vertex(d.to_array(), na, [d.x * 0.25 + 0.5, d.z * 0.25 + 0.5], cd);
    b.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
}

fn param_surface(us: u32, vs: u32, f: &dyn Fn(f32, f32) -> Vec3) -> Builder {
    let mut b = Builder::default();
    let eps = 1e-3;
    let stride = us + 1;
    for j in 0..=vs {
        let v = j as f32 / vs as f32;
        for i in 0..=us {
            let u = i as f32 / us as f32;
            let p = f(u, v);
            let mut n = (f(u + eps, v) - p)
                .cross(f(u, v + eps) - p)
                .normalize_or_zero();
            if n.length_squared() < 0.25 {
                n = Vec3::Y;
            }
            b.vertex(p.to_array(), n.to_array(), [u, v], WHITE);
        }
    }
    for j in 0..vs {
        for i in 0..us {
            let a = j * stride + i;
            let bb = a + 1;
            let d = a + stride;
            let c = d + 1;
            b.indices.extend_from_slice(&[a, bb, c, a, c, d]);
        }
    }
    b
}

fn flip(b: &mut Builder) {
    for tri in b.indices.chunks_exact_mut(3) {
        tri.swap(1, 2);
    }
    for n in b.normals.iter_mut() {
        n[0] = -n[0];
        n[1] = -n[1];
        n[2] = -n[2];
    }
}

fn facet(b: &Builder) -> Builder {
    let mut out = Builder::default();
    for tri in b.indices.chunks_exact(3) {
        let a = Vec3::from_array(b.positions[tri[0] as usize]);
        let bb = Vec3::from_array(b.positions[tri[1] as usize]);
        let c = Vec3::from_array(b.positions[tri[2] as usize]);
        let n = (bb - a).cross(c - a).normalize_or_zero();
        let i0 = out.vertex(
            a.to_array(),
            n.to_array(),
            b.uvs[tri[0] as usize],
            b.colors[tri[0] as usize],
        );
        let i1 = out.vertex(
            bb.to_array(),
            n.to_array(),
            b.uvs[tri[1] as usize],
            b.colors[tri[1] as usize],
        );
        let i2 = out.vertex(
            c.to_array(),
            n.to_array(),
            b.uvs[tri[2] as usize],
            b.colors[tri[2] as usize],
        );
        out.indices.extend_from_slice(&[i0, i1, i2]);
    }
    out
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(747796405).wrapping_add(2891336453);
    x = (x ^ (x >> 13)).wrapping_mul(1274126177) ^ x;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn sphere_f(radius: f32) -> impl Fn(f32, f32) -> Vec3 {
    move |u, v| {
        let th = TAU * u;
        let ph = PI * v;
        Vec3::new(
            ph.sin() * th.cos() * radius,
            ph.cos() * radius,
            ph.sin() * th.sin() * radius,
        )
    }
}

fn sky_dome_mesh() -> Mesh {
    let mut mesh = Sphere::new(SKY_RADIUS).mesh().uv(64, 36);
    if let Some(Indices::U32(idx)) = mesh.indices_mut() {
        for tri in idx.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    } else if let Some(Indices::U16(idx)) = mesh.indices_mut() {
        for tri in idx.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    {
        for n in normals.iter_mut() {
            n[0] = -n[0];
            n[1] = -n[1];
            n[2] = -n[2];
        }
    }
    if let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        let n = pos.len();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![WHITE; n]);
    }
    mesh
}

fn ocean_disc_mesh() -> Mesh {
    let rings = 160u32;
    let segs = 192u32;
    let mut b = Builder::default();
    let center = b.vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.5, 0.5], WHITE);
    let mut prev: Vec<u32> = Vec::new();
    for ring in 1..=rings {
        let rt = ring as f32 / rings as f32;
        let r = OCEAN_RADIUS * rt.powf(1.80);
        let mut cur = Vec::with_capacity(segs as usize);
        for s in 0..segs {
            let a = TAU * s as f32 / segs as f32;
            let (sin, cos) = (a.sin(), a.cos());
            let idx = b.vertex(
                [r * cos, 0.0, r * sin],
                [0.0, 1.0, 0.0],
                [0.5 + 0.5 * cos * rt, 0.5 + 0.5 * sin * rt],
                WHITE,
            );
            cur.push(idx);
        }
        if ring == 1 {
            for s in 0..segs {
                let s2 = (s + 1) % segs;
                b.indices
                    .extend_from_slice(&[center, cur[s2 as usize], cur[s as usize]]);
            }
        } else {
            for s in 0..segs {
                let s2 = (s + 1) % segs;
                let a = prev[s as usize];
                let bb = prev[s2 as usize];
                let c = cur[s2 as usize];
                let d = cur[s as usize];
                b.indices.extend_from_slice(&[a, bb, c, a, c, d]);
            }
        }
        prev = cur;
    }
    b.finish()
}

fn sea_stack_mesh(seed: u32) -> Mesh {
    let mut b = Builder::default();
    let sides = 30usize;
    let levels = [
        (0.0f32, 1.0f32),
        (-0.32, 1.04),
        (-0.64, 1.08),
        (-0.72, 1.16),
        (-1.20, 1.24),
        (-1.30, 1.34),
        (-1.85, 1.44),
        (-2.40, 1.56),
    ];
    let slate = [0.25, 0.27, 0.31, 1.0];
    let wall = [0.16, 0.175, 0.205, 1.0];
    let wet = [0.095, 0.11, 0.138, 1.0];
    let col_scale: Vec<f32> = (0..sides)
        .map(|s| {
            let a = TAU * s as f32 / sides as f32 + 0.26;
            let flute = match s % 3 {
                0 => 1.0,
                1 => 0.92,
                _ => 0.85,
            };
            let col_jag = 0.84 + 0.20 * hash01(seed * 193 + s as u32 * 29);
            let col_asym = 1.0 + 0.12 * (2.0 * a + seed as f32 * 1.3).sin()
                + 0.07 * (3.0 * a - seed as f32 * 0.8).cos();
            (flute * col_jag * col_asym).clamp(0.66, 1.12)
        })
        .collect();
    let y_rim: Vec<f32> = (0..sides)
        .map(|s| (hash01(seed * 503 + s as u32 * 41) - 0.55) * 0.24)
        .collect();
    let plinth: Vec<Vec3> = (0..sides)
        .map(|s| {
            let a = TAU * s as f32 / sides as f32 + 0.26;
            let pr = 0.78 * col_scale[s];
            Vec3::new(pr * a.cos(), 0.0, pr * a.sin())
        })
        .collect();
    let last = levels.len() - 1;
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    for (li, &(y, r)) in levels.iter().enumerate() {
        let mut pts = Vec::with_capacity(sides);
        for s in 0..sides {
            let a = TAU * s as f32 / sides as f32 + 0.26;
            let rr = r * col_scale[s];
            let yy = if li == 0 { y_rim[s] } else { y };
            pts.push(Vec3::new(rr * a.cos(), yy, rr * a.sin()));
        }
        rings.push(pts);
    }
    for li in 0..last {
        let upper = &rings[li];
        let lower = &rings[li + 1];
        let tu = li as f32 / last as f32;
        let td = (li + 1) as f32 / last as f32;
        for s in 0..sides {
            let s2 = (s + 1) % sides;
            let n_face = (upper[s2] - upper[s])
                .cross(lower[s2] - upper[s])
                .normalize_or_zero();
            let face_var = 0.80 + 0.38 * hash01(seed * 701 + s as u32 * 53);
            let col_face = |t: f32| -> [f32; 4] {
                let dry = [
                    slate[0] + (wall[0] - slate[0]) * t,
                    slate[1] + (wall[1] - slate[1]) * t,
                    slate[2] + (wall[2] - slate[2]) * t,
                ];
                let wet_t = ((t - 0.52) / 0.48).clamp(0.0, 1.0);
                let w = wet_t * wet_t;
                [
                    (dry[0] + (wet[0] - dry[0]) * w) * face_var,
                    (dry[1] + (wet[1] - dry[1]) * w) * face_var,
                    (dry[2] + (wet[2] - dry[2]) * w) * face_var,
                    1.0,
                ]
            };
            let cu = col_face(tu);
            let cd = col_face(td);
            quad_normal(
                &mut b,
                upper[s],
                upper[s2],
                lower[s2],
                lower[s],
                n_face,
                cu,
                cu,
                cd,
                cd,
            );
        }
    }
    for s in 0..sides {
        let s2 = (s + 1) % sides;
        let n_shoulder = ((plinth[s2] - plinth[s]).cross(rings[0][s2] - plinth[s])
            + (rings[0][s2] - plinth[s]).cross(rings[0][s] - plinth[s]))
            .normalize_or_zero();
        quad_normal(
            &mut b,
            plinth[s],
            plinth[s2],
            rings[0][s2],
            rings[0][s],
            n_shoulder,
            slate,
            slate,
            slate,
            slate,
        );
    }
    b.fan(Vec3::ZERO, &plinth, true, slate);
    b.fan(Vec3::new(0.0, -2.4, 0.0), &rings[last], false, wall);
    let cap_col = [0.27, 0.285, 0.32, 1.0];
    for p in 0..12usize {
        let pa = TAU * p as f32 / 12.0 + 0.41 * hash01(seed * 419 + p as u32 * 13);
        let t_rad = hash01(seed * 613 + p as u32 * 17);
        let pr = 0.88 + 0.26 * t_rad;
        let rad_top = (0.16 + 0.09 * hash01(seed * 827 + p as u32 * 19)) * 0.84;
        let rad_bot = rad_top * 1.42;
        let y_top = -0.26 - 0.85 * t_rad - 0.25 * hash01(seed * 941 + p as u32 * 23);
        let y_bot = -2.40f32;
        let (cx, cz) = (pr * pa.cos(), pr * pa.sin());
        let mut top_ring = Vec::with_capacity(6);
        let mut bot_ring = Vec::with_capacity(6);
        for k in 0..6usize {
            let ka = TAU * k as f32 / 6.0;
            top_ring.push(Vec3::new(
                cx + rad_top * ka.cos(),
                y_top,
                cz + rad_top * ka.sin(),
            ));
            bot_ring.push(Vec3::new(
                cx + rad_bot * ka.cos(),
                y_bot,
                cz + rad_bot * ka.sin(),
            ));
        }
        for k in 0..6usize {
            let k2 = (k + 1) % 6;
            let n_face = (top_ring[k2] - top_ring[k])
                .cross(bot_ring[k2] - top_ring[k])
                .normalize_or_zero();
            quad_normal(
                &mut b,
                top_ring[k],
                top_ring[k2],
                bot_ring[k2],
                bot_ring[k],
                n_face,
                cap_col,
                cap_col,
                wall,
                wall,
            );
        }
        b.fan(Vec3::new(cx, y_top, cz), &top_ring, true, cap_col);
    }
    b.finish()
}

fn foam_collar_mesh() -> Mesh {
    let mut b = param_surface(96, 10, &|u, v| {
        let th = TAU * u;
        let scallop_o = 1.0 + 0.15 * (5.0 * th).sin() + 0.09 * (9.0 * th + 1.3).sin();
        let r = (1.04 + 0.58 * v) * scallop_o;
        let crest = 0.52 + 0.16 * (5.0 * th).sin() * (8.0 * th + 0.7).cos();
        let y = crest * (1.0 - v) + 0.08 * v;
        Vec3::new(r * th.cos(), y, r * th.sin())
    });
    for i in 0..b.uvs.len() {
        let [u, v] = b.uvs[i];
        let raw_lobe = (0.52 + 0.30 * (5.0 * TAU * u).sin()
            + 0.18 * (9.0 * TAU * u + 1.4).cos())
            .clamp(0.0, 1.0);
        let smooth_lobe = raw_lobe * raw_lobe * (3.0 - 2.0 * raw_lobe);
        let inner_fade = (v / 0.14).clamp(0.0, 1.0);
        let outer_fade = (1.0 - v).max(0.0).powf(1.65);
        let radial_fade = inner_fade * outer_fade;
        b.colors[i][3] = (radial_fade * smooth_lobe).clamp(0.0, 1.0);
    }
    b.finish()
}

fn waterfall_mesh() -> Mesh {
    let mut b = param_surface(24, 32, &|u, v| {
        let x = (u - 0.5) * (0.72 + 0.65 * v);
        let y = -v;
        let z = 0.32 * (1.0 - (PI * v).cos()) + 0.12 * v;
        Vec3::new(x, y, z)
    });
    for i in 0..b.uvs.len() {
        let [u, v] = b.uvs[i];
        let edge = (PI * u).sin().max(0.0).powf(1.3);
        let top_fade = (v / 0.12).clamp(0.0, 1.0);
        let bot_fade = (1.0 - v * v * 0.92).clamp(0.0, 1.0);
        let s1 = 0.5 + 0.5 * (u * 19.3 + v * 6.2 + (u * 7.1).sin() * 1.4).sin();
        let s2 = 0.5 + 0.5 * (u * 31.7 - v * 9.4 + 1.8).sin();
        let mist = v * v * 0.45;
        let strands = (s1 * (0.40 + 0.60 * s2)).max(0.0).powf(1.8);
        let strand = (0.04 + 0.88 * strands + mist * 0.65).clamp(0.0, 1.0);
        b.colors[i][3] = (edge * top_fade * bot_fade * strand).clamp(0.0, 1.0);
    }
    flip(&mut b);
    b.finish()
}

const BOX_FACES: [[usize; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [1, 6, 5],
    [1, 2, 6],
    [0, 4, 7],
    [0, 7, 3],
    [0, 1, 5],
    [0, 5, 4],
    [2, 3, 7],
    [2, 7, 6],
];

fn box_flat(b: &mut Builder, center: Vec3, half: Vec3, col: [f32; 4]) {
    let c = [
        center + Vec3::new(-half.x, -half.y, -half.z),
        center + Vec3::new(half.x, -half.y, -half.z),
        center + Vec3::new(half.x, half.y, -half.z),
        center + Vec3::new(-half.x, half.y, -half.z),
        center + Vec3::new(-half.x, -half.y, half.z),
        center + Vec3::new(half.x, -half.y, half.z),
        center + Vec3::new(half.x, half.y, half.z),
        center + Vec3::new(-half.x, half.y, half.z),
    ];
    for f in BOX_FACES {
        b.tri_flat(c[f[0]], c[f[1]], c[f[2]], col, col, col);
    }
}

fn bridge_span_mesh() -> Mesh {
    let mut b = Builder::default();
    let n = 10usize;
    let hw = 0.23f32;
    let thick = 0.075f32;
    let arch = |z: f32| 0.18 * (PI * (z + 0.5)).sin();
    let deck = [0.78, 0.78, 0.82, 1.0];
    let post = [0.90, 0.90, 0.94, 1.0];
    let pt = |z: f32, x: f32, dy: f32| Vec3::new(x, arch(z) + dy, z);
    for i in 0..n {
        let z0 = -0.5 + i as f32 / n as f32;
        let z1 = -0.5 + (i + 1) as f32 / n as f32;
        let t0l = pt(z0, -hw, 0.0);
        let t0r = pt(z0, hw, 0.0);
        let t1l = pt(z1, -hw, 0.0);
        let t1r = pt(z1, hw, 0.0);
        let b0l = pt(z0, -hw, -thick);
        let b0r = pt(z0, hw, -thick);
        let b1l = pt(z1, -hw, -thick);
        let b1r = pt(z1, hw, -thick);
        b.tri_flat(t0l, t1l, t1r, deck, deck, deck);
        b.tri_flat(t0l, t1r, t0r, deck, deck, deck);
        b.tri_flat(b0l, b0r, b1r, deck, deck, deck);
        b.tri_flat(b0l, b1r, b1l, deck, deck, deck);
        b.tri_flat(t0r, b1r, b0r, deck, deck, deck);
        b.tri_flat(t0r, t1r, b1r, deck, deck, deck);
        b.tri_flat(t0l, b0l, b1l, deck, deck, deck);
        b.tri_flat(t0l, b1l, t1l, deck, deck, deck);
    }
    let tl0 = pt(-0.5, -hw, 0.0);
    let tr0 = pt(-0.5, hw, 0.0);
    let bl0 = pt(-0.5, -hw, -thick);
    let br0 = pt(-0.5, hw, -thick);
    let tl1 = pt(0.5, -hw, 0.0);
    let tr1 = pt(0.5, hw, 0.0);
    let bl1 = pt(0.5, -hw, -thick);
    let br1 = pt(0.5, hw, -thick);
    b.tri_flat(tl1, br1, tr1, deck, deck, deck);
    b.tri_flat(tl1, bl1, br1, deck, deck, deck);
    b.tri_flat(tl0, tr0, br0, deck, deck, deck);
    b.tri_flat(tl0, br0, bl0, deck, deck, deck);
    for &pz in [-0.36f32, -0.12, 0.12, 0.36].iter() {
        for px in [-0.195f32, 0.195] {
            box_flat(
                &mut b,
                Vec3::new(px, arch(pz) + 0.085, pz),
                Vec3::new(0.028, 0.085, 0.028),
                post,
            );
        }
    }
    b.finish()
}

fn cylinder_mesh(radius: f32, y0: f32, y1: f32, segs: u32) -> Mesh {
    let mut b = Builder::default();
    let mut top = Vec::with_capacity(segs as usize);
    let mut bot = Vec::with_capacity(segs as usize);
    for s in 0..segs as usize {
        let a = TAU * s as f32 / segs as f32;
        top.push(Vec3::new(radius * a.cos(), y1, radius * a.sin()));
        bot.push(Vec3::new(radius * a.cos(), y0, radius * a.sin()));
    }
    for s in 0..segs as usize {
        let s2 = (s + 1) % segs as usize;
        b.tri_flat(top[s], top[s2], bot[s2], WHITE, WHITE, WHITE);
        b.tri_flat(top[s], bot[s2], bot[s], WHITE, WHITE, WHITE);
    }
    b.fan(Vec3::new(0.0, y1, 0.0), &top, true, WHITE);
    b.fan(Vec3::new(0.0, y0, 0.0), &bot, false, WHITE);
    b.finish()
}

fn lantern_mesh() -> Mesh {
    facet(&param_surface(10, 7, &sphere_f(0.5))).finish()
}

fn piston_buttress_mesh() -> Mesh {
    param_surface(24, 20, &|u, v| {
        let a = TAU * u;
        let t = v;
        let cx = 0.60 * (1.0 - t).powf(1.8);
        let tx = -1.08 * (1.0 - t).powf(0.8);
        let tl = (tx * tx + 1.0).sqrt();
        let other = Vec3::new(-1.0 / tl, tx / tl, 0.0);
        let w = 0.24 * (1.0 + 1.8 * (1.0 - t).powf(2.4));
        let d = 0.62 * w;
        Vec3::new(
            cx + other.x * a.cos() * w,
            t,
            other.z * a.cos() * w + a.sin() * d,
        )
    })
    .finish()
}

fn piston_core_mesh() -> Mesh {
    cylinder_mesh(0.14, 0.0, 1.0, 20)
}

fn bone_rib_mesh() -> Mesh {
    param_surface(48, 32, &|u, v| {
        let th = TAU * u;
        let t = v;
        let hour = 0.52 * (1.0 - 0.06 * (2.0 * t - 1.0) * (2.0 * t - 1.0));
        let mid_swell = 0.03 * (-((t - 0.5) / 0.32) * ((t - 0.5) / 0.32)).exp();
        let flute = 1.0 - 0.03 * (0.5 + 0.5 * (8.0 * th).cos());
        let r = (hour + mid_swell) * flute;
        Vec3::new(r * th.cos(), t, -r * th.sin())
    })
    .finish()
}

fn octo_rings(sides: usize, levels: &[(f32, f32)]) -> Vec<Vec<Vec3>> {
    levels
        .iter()
        .map(|&(r, y)| {
            (0..sides)
                .map(|s| {
                    let a = TAU * s as f32 / sides as f32 + PI / 8.0;
                    Vec3::new(r * a.cos(), y, r * a.sin())
                })
                .collect()
        })
        .collect()
}

fn crystal_floor_mesh() -> Mesh {
    let mut b = Builder::default();
    let sides = 8usize;
    let levels = [(0.93f32, 0.12f32), (1.0, 0.05), (1.0, -0.05), (0.93, -0.12)];
    let rings = octo_rings(sides, &levels);
    let col = [0.30, 0.42, 0.55, 1.0];
    for li in 0..levels.len() - 1 {
        let upper = &rings[li];
        let lower = &rings[li + 1];
        for s in 0..sides {
            let s2 = (s + 1) % sides;
            b.tri_flat(upper[s], upper[s2], lower[s2], col, col, col);
            b.tri_flat(upper[s], lower[s2], lower[s], col, col, col);
        }
    }
    let apex_top = Vec3::new(0.0, 0.22, 0.0);
    let apex_bot = Vec3::new(0.0, -0.22, 0.0);
    let apex_col = [0.78, 0.90, 1.0, 1.0];
    let rim_a = [0.34, 0.44, 0.72, 1.0];
    let rim_b = [0.54, 0.64, 0.94, 1.0];
    for s in 0..sides {
        let s2 = (s + 1) % sides;
        let rim = if s % 2 == 0 { rim_a } else { rim_b };
        b.tri_flat(apex_top, rings[0][s2], rings[0][s], apex_col, rim, rim);
        b.tri_flat(apex_bot, rings[3][s], rings[3][s2], apex_col, rim, rim);
    }
    b.finish()
}

fn crystal_rim_mesh() -> Mesh {
    let mut b = Builder::default();
    let sides = 8usize;
    let top = octo_rings(sides, &[(1.04, 0.06), (0.88, 0.06)]);
    let bot = octo_rings(sides, &[(1.04, -0.06), (0.88, -0.06)]);
    let (or_t, ir_t) = (&top[0], &top[1]);
    let (or_b, ir_b) = (&bot[0], &bot[1]);
    let col = [0.52, 0.68, 0.84, 1.0];
    for s in 0..sides {
        let s2 = (s + 1) % sides;
        b.tri_flat(ir_t[s], ir_t[s2], or_t[s2], col, col, col);
        b.tri_flat(ir_t[s], or_t[s2], or_t[s], col, col, col);
        b.tri_flat(ir_b[s], or_b[s], or_b[s2], col, col, col);
        b.tri_flat(ir_b[s], or_b[s2], ir_b[s2], col, col, col);
        b.tri_flat(or_t[s], or_t[s2], or_b[s2], col, col, col);
        b.tri_flat(or_t[s], or_b[s2], or_b[s], col, col, col);
        b.tri_flat(ir_t[s], ir_b[s2], ir_t[s2], col, col, col);
        b.tri_flat(ir_t[s], ir_b[s], ir_b[s2], col, col, col);
    }
    b.finish()
}

fn louver_profile(k: usize) -> Vec<Vec3> {
    let thick = |x: f32| {
        0.8 * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
            - 0.1015 * x.powi(4))
    };
    let camber = |x: f32| {
        let (m, p) = (0.05f32, 0.45f32);
        if x < p {
            m / (p * p) * (2.0 * p * x - x * x)
        } else {
            m / ((1.0 - p) * (1.0 - p)) * ((1.0 - 2.0 * p) + 2.0 * p * x - x * x)
        }
    };
    let mut pts = Vec::with_capacity(2 * k);
    for i in 0..=k {
        let x = i as f32 / k as f32;
        pts.push(Vec3::new(x - 0.5, 0.0, camber(x) + thick(x)));
    }
    for i in 1..k {
        let x = 1.0 - i as f32 / k as f32;
        pts.push(Vec3::new(x - 0.5, 0.0, camber(x) - thick(x)));
    }
    pts
}

fn louver_cap(b: &mut Builder, ring: &[Vec3], y: f32, up: bool, col: [f32; 4]) {
    let n = if up {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, -1.0, 0.0]
    };
    let ic = b.vertex([0.0, y, 0.0], n, [0.5, 0.5], col);
    for s in 0..ring.len() {
        let s2 = (s + 1) % ring.len();
        let i_cur = b.vertex(
            ring[s].to_array(),
            n,
            [ring[s].x + 0.5, ring[s].z + 0.5],
            col,
        );
        let i_next = b.vertex(
            ring[s2].to_array(),
            n,
            [ring[s2].x + 0.5, ring[s2].z + 0.5],
            col,
        );
        if up {
            b.indices.extend_from_slice(&[ic, i_cur, i_next]);
        } else {
            b.indices.extend_from_slice(&[ic, i_next, i_cur]);
        }
    }
}

fn louver_blade_mesh() -> Mesh {
    let profile = louver_profile(11);
    let n = profile.len();
    let levels = [(-0.21f32, 0.86f32), (0.0, 1.0), (0.21, 0.86)];
    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    for &(y, sc) in levels.iter() {
        rings.push(
            profile
                .iter()
                .map(|p| Vec3::new(p.x * sc, y, p.z * sc))
                .collect(),
        );
    }
    let mut b = Builder::default();
    let col = [0.70, 0.82, 0.92, 1.0];
    for li in 0..levels.len() - 1 {
        let lo = &rings[li];
        let hi = &rings[li + 1];
        for s in 0..n {
            let s2 = (s + 1) % n;
            b.tri_flat(lo[s], lo[s2], hi[s2], col, col, col);
            b.tri_flat(lo[s], hi[s2], hi[s], col, col, col);
        }
    }
    louver_cap(&mut b, &rings[2], 0.21, true, col);
    louver_cap(&mut b, &rings[0], -0.21, false, col);
    let (sin, cos) = (0.42f32.sin(), 0.42f32.cos());
    for v in b.positions.iter_mut().chain(b.normals.iter_mut()) {
        let (y, z) = (v[1] * cos - v[2] * sin, v[1] * sin + v[2] * cos);
        v[1] = y;
        v[2] = z;
    }
    b.finish()
}

fn truss_rod_mesh() -> Mesh {
    let mut b = Builder::default();
    let sides = 6usize;
    let mut bot = Vec::with_capacity(sides);
    let mut top = Vec::with_capacity(sides);
    for s in 0..sides {
        let a = TAU * s as f32 / sides as f32;
        bot.push(Vec3::new(a.cos(), 0.0, a.sin()));
        top.push(Vec3::new(a.cos(), 1.0, a.sin()));
    }
    let col = [0.55, 0.62, 0.70, 1.0];
    for s in 0..sides {
        let s2 = (s + 1) % sides;
        b.tri_flat(top[s], top[s2], bot[s2], col, col, col);
        b.tri_flat(top[s], bot[s2], bot[s], col, col, col);
    }
    b.fan(Vec3::new(0.0, 1.0, 0.0), &top, true, col);
    b.fan(Vec3::new(0.0, 0.0, 0.0), &bot, false, col);
    b.finish()
}

fn damper_sphere_mesh() -> Mesh {
    let mut mesh = Sphere::new(0.5).mesh().uv(48, 32);
    if let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        let n = pos.len();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![WHITE; n]);
    }
    mesh
}

fn damper_ring_mesh() -> Mesh {
    let h = 0.068f32;
    let bv = 0.026f32;
    let prof = [
        [h - bv, h],
        [h, h - bv],
        [h, -(h - bv)],
        [h - bv, -h],
        [-(h - bv), -h],
        [-h, -(h - bv)],
        [-h, h - bv],
        [-(h - bv), h],
    ];
    param_surface(48, 16, &move |u, v| {
        let th = TAU * u;
        let f = v * 8.0;
        let e = f.floor() as usize % 8;
        let t = f - f.floor();
        let pr = prof[e][0] + (prof[(e + 1) % 8][0] - prof[e][0]) * t;
        let py = prof[e][1] + (prof[(e + 1) % 8][1] - prof[e][1]) * t;
        let rr = 0.94 + pr;
        Vec3::new(rr * th.cos(), py, rr * th.sin())
    })
    .finish()
}

fn damper_tether_mesh() -> Mesh {
    cylinder_mesh(0.05, -0.5, 0.5, 12)
}

fn crown_halo_mesh() -> Mesh {
    let mut b = Builder::default();
    let mut ring = param_surface(48, 12, &|u, v| {
        let th = TAU * u;
        let ph = TAU * v;
        let rr = 1.0 + 0.115 * ph.cos();
        Vec3::new(rr * th.cos(), 0.115 * ph.sin(), rr * th.sin())
    });
    flip(&mut ring);
    b.merge(ring, Vec3::ZERO, Vec3::ONE);
    for k in 0..12u32 {
        let th = TAU * k as f32 / 12.0;
        let (rad, tan) = (
            Vec3::new(th.cos(), 0.0, th.sin()),
            Vec3::new(-th.sin(), 0.0, th.cos()),
        );
        let br = 0.082;
        let h = if k % 2 == 0 { 0.72 } else { 0.46 };
        let c0 = Vec3::new(th.cos(), 0.06, th.sin());
        let c1 = c0 + Vec3::Y * (0.45 * h);
        let p0 = c0 + (rad + tan) * br;
        let p1 = c0 + (rad - tan) * br;
        let p2 = c0 + (-rad - tan) * br;
        let p3 = c0 + (-rad + tan) * br;
        let q0 = c1 + (rad + tan) * br * 0.8;
        let q1 = c1 + (rad - tan) * br * 0.8;
        let q2 = c1 + (-rad - tan) * br * 0.8;
        let q3 = c1 + (-rad + tan) * br * 0.8;
        let apex = c1 + Vec3::Y * (0.55 * h);
        b.tri_flat(p0, p1, q1, WHITE, WHITE, WHITE);
        b.tri_flat(p0, q1, q0, WHITE, WHITE, WHITE);
        b.tri_flat(p1, p2, q2, WHITE, WHITE, WHITE);
        b.tri_flat(p1, q2, q1, WHITE, WHITE, WHITE);
        b.tri_flat(p2, p3, q3, WHITE, WHITE, WHITE);
        b.tri_flat(p2, q3, q2, WHITE, WHITE, WHITE);
        b.tri_flat(p3, p0, q0, WHITE, WHITE, WHITE);
        b.tri_flat(p3, q0, q3, WHITE, WHITE, WHITE);
        b.tri_flat(q0, q1, apex, WHITE, WHITE, WHITE);
        b.tri_flat(q1, q2, apex, WHITE, WHITE, WHITE);
        b.tri_flat(q2, q3, apex, WHITE, WHITE, WHITE);
        b.tri_flat(q3, q0, apex, WHITE, WHITE, WHITE);
        b.tri_flat(c0, p1, p0, WHITE, WHITE, WHITE);
    }
    for s in 0..6u32 {
        let th_a = TAU * s as f32 / 6.0;
        let anchor = Vec3::new(0.64 * th_a.cos(), -0.36, 0.64 * th_a.sin());
        for th in [th_a + 0.22, th_a - 0.22] {
            let attach = Vec3::new(th.cos(), 0.0, th.sin());
            beam(&mut b, anchor, attach, 0.042, WHITE);
        }
    }
    b.finish()
}

fn wind_ribbon_mesh() -> Mesh {
    let mut b = param_surface(56, 12, &|u, v| {
        let theta = (u - 0.5) * 3.20;
        let radial = Vec3::new(theta.cos(), 0.0, theta.sin());
        let r = 1.0 + 0.40 * u * u + 0.07 * (TAU * u).sin();
        let y_center = 0.62 * (u - 0.5) + 0.06 * (TAU * u).sin();
        let center = radial * r + Vec3::Y * y_center;
        let w = 0.135 * (PI * u).sin().max(0.0).powf(1.15);
        let twist = 0.55 * PI * (u - 0.5);
        let side = Vec3::Y * twist.cos() + radial * twist.sin();
        center + side * ((v - 0.5) * 2.0 * w)
    });
    for i in 0..b.uvs.len() {
        let [u, v] = b.uvs[i];
        let end_fade = (PI * u).sin().max(0.0).powf(1.5);
        let edge_fade = (PI * v).sin().max(0.0).powf(1.5);
        let strands = 0.55 + 0.45 * (v * 3.0 * PI).sin().abs();
        b.colors[i][3] = (end_fade * edge_fade * strands).clamp(0.0, 1.0);
    }
    b.finish()
}

fn beam(b: &mut Builder, a: Vec3, bp: Vec3, r: f32, col: [f32; 4]) {
    let seg = bp - a;
    let len = seg.length();
    if len < 1e-6 {
        return;
    }
    let t = seg / len;
    let ref_ax = if t.dot(Vec3::Y).abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let s = t.cross(ref_ax).normalize_or_zero();
    let u = t.cross(s);
    let ra = [
        a + (s + u) * r,
        a + (u - s) * r,
        a + (-s - u) * r,
        a + (s - u) * r,
    ];
    let rb = [
        bp + (s + u) * r,
        bp + (u - s) * r,
        bp + (-s - u) * r,
        bp + (s - u) * r,
    ];
    for k in 0..4 {
        let k2 = (k + 1) % 4;
        b.tri_flat(ra[k], rb[k2], rb[k], col, col, col);
        b.tri_flat(ra[k], ra[k2], rb[k2], col, col, col);
    }
}

fn lightning_bolt_mesh(seed: u32) -> Mesh {
    let mut b = Builder::default();
    let col = WHITE;
    let base: Vec<Vec3> = (0..11usize)
        .map(|i| {
            let t = i as f32 / 10.0;
            let amp = 0.34 * (1.0 - 0.5 * t);
            Vec3::new(
                (hash01(seed * 7919 + i as u32 * 61) - 0.5) * amp,
                t,
                (hash01(seed * 104729 + i as u32 * 37) - 0.5) * amp,
            )
        })
        .collect();
    let mut path = Vec::with_capacity(21);
    for (i, w) in base.windows(2).enumerate() {
        let mid = (w[0] + w[1]) * 0.5
            + Vec3::new(
                (hash01(seed * 15485863 + i as u32 * 211) - 0.5) * 0.14,
                (hash01(seed * 49979 + i as u32 * 213) - 0.5) * 0.05,
                (hash01(seed * 32452843 + i as u32 * 217) - 0.5) * 0.14,
            );
        path.push(w[0]);
        path.push(mid);
    }
    path.push(base[10]);
    for i in 0..20usize {
        let r = 0.015 - 0.007 * (i as f32 / 19.0);
        beam(&mut b, path[i], path[i + 1], r, col);
    }
    for bi in [3usize, 6, 9, 13, 16] {
        let mut prev = path[bi];
        let mut dir = Vec3::new(
            (hash01(seed * 15485863 + bi as u32) - 0.5) * 2.0,
            -(0.22 + 0.35 * hash01(seed + bi as u32 * 7)),
            (hash01(seed * 32452843 + bi as u32 * 13) - 0.5) * 2.0,
        )
        .normalize_or_zero();
        for k in 1..=3 {
            let next = prev
                + dir * 0.20
                + Vec3::new(
                    (hash01(seed * 49979 + bi as u32 * 101 + k as u32) - 0.5) * 0.10,
                    (hash01(seed * 50021 + bi as u32 * 103 + k as u32) - 0.5) * 0.06,
                    (hash01(seed * 50023 + bi as u32 * 107 + k as u32) - 0.5) * 0.10,
                );
            let r = 0.0095 - 0.0022 * (k as f32 - 1.0);
            beam(&mut b, prev, next, r, col);
            dir = (next - prev).normalize_or_zero();
            prev = next;
        }
    }
    b.finish()
}

fn spark_mesh() -> Mesh {
    let mut b = Builder::default();
    let top = Vec3::new(0.0, 1.4, 0.0);
    let bot = Vec3::new(0.0, -1.4, 0.0);
    let eq = [
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.5),
        Vec3::new(-0.5, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -0.5),
    ];
    let col = [1.0, 0.85, 0.55, 1.0];
    for i in 0..4 {
        let i2 = (i + 1) % 4;
        b.tri_flat(top, eq[i2], eq[i], col, col, col);
        b.tri_flat(bot, eq[i], eq[i2], col, col, col);
    }
    b.finish()
}

fn debris_chunk_mesh() -> Mesh {
    let mut b = Builder::default();
    let dark = [0.16, 0.16, 0.20, 1.0];
    let glow = [0.45, 0.55, 0.95, 1.0];
    let corner = |i: usize| {
        let sx = if i & 1 == 0 { -1.0 } else { 1.0 };
        let sy = if i & 2 == 0 { -1.0 } else { 1.0 };
        let sz = if i & 4 == 0 { -1.0 } else { 1.0 };
        let j = |k: u32| (hash01(6343 + i as u32 * 31 + k * 7) - 0.5) * 0.12;
        Vec3::new(sx * 0.42 + j(1), sy * 0.16 + j(2), sz * 0.30 + j(3))
    };
    let cols: Vec<[f32; 4]> = (0..8usize)
        .map(|i| {
            let g = hash01(991 + i as u32 * 13);
            [
                dark[0] + (glow[0] - dark[0]) * g,
                dark[1] + (glow[1] - dark[1]) * g,
                dark[2] + (glow[2] - dark[2]) * g,
                1.0,
            ]
        })
        .collect();
    for f in BOX_FACES {
        b.tri_flat(
            corner(f[0]),
            corner(f[1]),
            corner(f[2]),
            cols[f[0]],
            cols[f[1]],
            cols[f[2]],
        );
    }
    b.finish()
}

fn splash_puff_mesh() -> Mesh {
    let mut b = Builder::default();
    for i in 0..6u32 {
        let a = TAU * i as f32 / 6.0;
        let rr = if i == 0 { 0.0 } else { 0.34 };
        let off = Vec3::new(
            rr * a.cos(),
            if i == 0 {
                0.22
            } else {
                0.10 + 0.14 * hash01(i * 17 + 3)
            },
            rr * a.sin(),
        );
        let scale = Vec3::new(
            0.55 + 0.35 * hash01(i * 31 + 7),
            0.45 + 0.40 * hash01(i * 37 + 11),
            0.55 + 0.35 * hash01(i * 41 + 13),
        );
        let blob = facet(&param_surface(9, 7, &sphere_f(0.5)));
        b.merge(blob, off, scale);
    }
    b.finish()
}

pub fn build_meshes(meshes: &mut Assets<Mesh>) -> GaleboneMeshes {
    GaleboneMeshes {
        sky_dome: meshes.add(sky_dome_mesh()),
        ocean_disc: meshes.add(ocean_disc_mesh()),
        sea_stacks: std::array::from_fn(|i| meshes.add(sea_stack_mesh(i as u32 + 1))),
        foam_collar: meshes.add(foam_collar_mesh()),
        waterfall: meshes.add(waterfall_mesh()),
        bridge_span: meshes.add(bridge_span_mesh()),
        lantern: meshes.add(lantern_mesh()),
        piston_buttress: meshes.add(piston_buttress_mesh()),
        piston_core: meshes.add(piston_core_mesh()),
        bone_rib: meshes.add(bone_rib_mesh()),
        crystal_floor: meshes.add(crystal_floor_mesh()),
        crystal_rim: meshes.add(crystal_rim_mesh()),
        louver_blade: meshes.add(louver_blade_mesh()),
        truss_rod: meshes.add(truss_rod_mesh()),
        damper_sphere: meshes.add(damper_sphere_mesh()),
        damper_ring: meshes.add(damper_ring_mesh()),
        damper_tether: meshes.add(damper_tether_mesh()),
        crown_halo: meshes.add(crown_halo_mesh()),
        wind_ribbon: meshes.add(wind_ribbon_mesh()),
        lightning_bolts: std::array::from_fn(|i| meshes.add(lightning_bolt_mesh(i as u32 + 11))),
        spark: meshes.add(spark_mesh()),
        debris_chunk: meshes.add(debris_chunk_mesh()),
        splash_puff: meshes.add(splash_puff_mesh()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid(mesh: &Mesh) {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(nrm)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        assert!(!pos.is_empty());
        assert_eq!(pos.len(), nrm.len());
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing uvs");
        };
        let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing colors");
        };
        assert_eq!(pos.len(), uv.len());
        assert_eq!(pos.len(), col.len());
        for c in uv {
            for v in c {
                assert!(v.is_finite());
            }
        }
        for c in col {
            for v in c {
                assert!(v.is_finite());
            }
        }
        for p in pos.iter().chain(nrm.iter()) {
            for c in p {
                assert!(c.is_finite());
            }
        }
        match mesh.indices() {
            Some(Indices::U32(idx)) => {
                assert_eq!(idx.len() % 3, 0);
                for i in idx {
                    assert!((*i as usize) < pos.len());
                }
            }
            Some(Indices::U16(idx)) => {
                assert_eq!(idx.len() % 3, 0);
                for i in idx {
                    assert!((*i as usize) < pos.len());
                }
            }
            None => panic!("missing indices"),
        }
    }

    #[test]
    fn all_meshes_valid() {
        let mut assets = Assets::<Mesh>::default();
        let meshes = build_meshes(&mut assets);
        let mut all: Vec<&Handle<Mesh>> = vec![
            &meshes.sky_dome,
            &meshes.ocean_disc,
            &meshes.foam_collar,
            &meshes.waterfall,
            &meshes.bridge_span,
            &meshes.lantern,
            &meshes.piston_buttress,
            &meshes.piston_core,
            &meshes.bone_rib,
            &meshes.crystal_floor,
            &meshes.crystal_rim,
            &meshes.louver_blade,
            &meshes.truss_rod,
            &meshes.damper_sphere,
            &meshes.damper_ring,
            &meshes.damper_tether,
            &meshes.crown_halo,
            &meshes.wind_ribbon,
            &meshes.spark,
            &meshes.debris_chunk,
            &meshes.splash_puff,
        ];
        for h in meshes.sea_stacks.iter() {
            all.push(h);
        }
        for h in meshes.lightning_bolts.iter() {
            all.push(h);
        }
        assert_eq!(all.len(), 28);
        for h in all {
            assert_valid(assets.get(h).expect("mesh missing"));
        }
    }

    #[test]
    fn sky_dome_normals_point_inward() {
        let mut assets = Assets::<Mesh>::default();
        let meshes = build_meshes(&mut assets);
        let mesh = assets.get(&meshes.sky_dome).unwrap();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(nrm)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        for (p, n) in pos.iter().zip(nrm.iter()) {
            let p = Vec3::from_array(*p);
            let n = Vec3::from_array(*n);
            assert!(n.dot(p) < 0.0);
        }
    }

    #[test]
    fn ocean_disc_layout() {
        let mut assets = Assets::<Mesh>::default();
        let meshes = build_meshes(&mut assets);
        let mesh = assets.get(&meshes.ocean_disc).unwrap();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        assert_eq!(pos.len(), 1 + 160 * 192);
        for p in pos {
            assert_eq!(p[1], 0.0);
            let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
            assert!(r <= OCEAN_RADIUS + 1e-3);
        }
    }

    #[test]
    fn sea_stack_extents() {
        let mut assets = Assets::<Mesh>::default();
        let meshes = build_meshes(&mut assets);
        let mesh = assets.get(&meshes.sea_stacks[0]).unwrap();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let mut top_r = 0.0f32;
        let mut bottom_r = 0.0f32;
        for p in pos {
            let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
            if p[1] > -0.20 {
                top_r = top_r.max(r);
            }
            if p[1] < -2.35 {
                bottom_r = bottom_r.max(r);
            }
        }
        assert!(top_r > 0.85 && top_r < 1.25);
        assert!(bottom_r > 1.20 && bottom_r < 1.85);
        assert!(pos.iter().any(|p| (p[1] + 2.4).abs() < 1e-4));
        assert!(pos.iter().any(|p| p[1].abs() < 1e-4));
    }
}
