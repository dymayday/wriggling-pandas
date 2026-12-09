use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

type Vertex = (Vec3, [f32; 2]);

const TRI_BARY: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 1.0],
];

const QUAD_TRI1_BARY: [[f32; 4]; 3] = [
    [1.0, 1.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0, 1.0],
];

const QUAD_TRI2_BARY: [[f32; 4]; 3] = [
    [1.0, 1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
];

struct FlatMeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Option<Vec<[f32; 4]>>,
}

impl FlatMeshBuilder {
    fn with_triangle_capacity(triangles: usize) -> Self {
        let verts = triangles * 3;
        Self {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            colors: None,
        }
    }

    fn with_barycentric_capacity(triangles: usize) -> Self {
        let verts = triangles * 3;
        Self {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            colors: Some(Vec::with_capacity(verts)),
        }
    }

    fn push_tri_bary(&mut self, verts: [Vertex; 3], bary: [[f32; 4]; 3], outward: Vec3) {
        let [(a, uv_a), (b, uv_b), (c, uv_c)] = verts;
        let raw_n = (b - a).cross(c - a);
        let (p1, p2, u1, u2, c1, c2, n) = if raw_n.dot(outward) >= 0.0 {
            (
                b,
                c,
                uv_b,
                uv_c,
                bary[1],
                bary[2],
                raw_n.normalize_or_zero(),
            )
        } else {
            (
                c,
                b,
                uv_c,
                uv_b,
                bary[2],
                bary[1],
                (-raw_n).normalize_or_zero(),
            )
        };
        let n_arr = n.to_array();
        self.positions.push(a.to_array());
        self.positions.push(p1.to_array());
        self.positions.push(p2.to_array());
        self.normals.push(n_arr);
        self.normals.push(n_arr);
        self.normals.push(n_arr);
        self.uvs.push(uv_a);
        self.uvs.push(u1);
        self.uvs.push(u2);
        if let Some(colors) = &mut self.colors {
            colors.push(bary[0]);
            colors.push(c1);
            colors.push(c2);
        }
    }

    fn push_tri_smooth_bary(
        &mut self,
        verts: [Vertex; 3],
        normals: [Vec3; 3],
        bary: [[f32; 4]; 3],
        outward: Vec3,
    ) {
        let [(a, uv_a), (b, uv_b), (c, uv_c)] = verts;
        let raw_n = (b - a).cross(c - a);
        let (p1, p2, u1, u2, n1, n2, c1, c2) = if raw_n.dot(outward) >= 0.0 {
            (b, c, uv_b, uv_c, normals[1], normals[2], bary[1], bary[2])
        } else {
            (c, b, uv_c, uv_b, normals[2], normals[1], bary[2], bary[1])
        };
        self.positions.push(a.to_array());
        self.positions.push(p1.to_array());
        self.positions.push(p2.to_array());
        self.normals.push(normals[0].normalize_or_zero().to_array());
        self.normals.push(n1.normalize_or_zero().to_array());
        self.normals.push(n2.normalize_or_zero().to_array());
        self.uvs.push(uv_a);
        self.uvs.push(u1);
        self.uvs.push(u2);
        if let Some(colors) = &mut self.colors {
            colors.push(bary[0]);
            colors.push(c1);
            colors.push(c2);
        }
    }

    fn push_tri_smooth(&mut self, verts: [Vertex; 3], normals: [Vec3; 3], outward: Vec3) {
        self.push_tri_smooth_bary(verts, normals, TRI_BARY, outward);
    }

    fn push_quad_smooth(&mut self, verts: [Vertex; 4], normals: [Vec3; 4], outward: Vec3) {
        let [a, b, c, d] = verts;
        let [na, nb, nc, nd] = normals;
        self.push_tri_smooth_bary([a, b, c], [na, nb, nc], QUAD_TRI1_BARY, outward);
        self.push_tri_smooth_bary([a, c, d], [na, nc, nd], QUAD_TRI2_BARY, outward);
    }

    fn push_tri(&mut self, verts: [Vertex; 3], outward: Vec3) {
        self.push_tri_bary(verts, TRI_BARY, outward);
    }

    fn push_quad(&mut self, verts: [Vertex; 4], outward: Vec3) {
        let [a, b, c, d] = verts;
        self.push_tri_bary([a, b, c], QUAD_TRI1_BARY, outward);
        self.push_tri_bary([a, c, d], QUAD_TRI2_BARY, outward);
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        if let Some(colors) = self.colors {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        }
        mesh
    }
}

pub fn crystal_shard_mesh() -> Mesh {
    const SIDES: usize = 6;
    const RADII: [f32; SIDES] = [1.04, 0.87, 1.09, 0.91, 1.03, 0.85];
    const ANGLE_OFFSETS: [f32; SIDES] = [0.0, 0.07, -0.05, 0.06, -0.06, 0.04];
    const CROWN_HEIGHTS: [f32; SIDES] = [0.75, 0.72, 0.77, 0.73, 0.76, 0.71];

    let mut base_ring = [Vec3::ZERO; SIDES];
    let mut waist_ring = [Vec3::ZERO; SIDES];
    let mut crown_ring = [Vec3::ZERO; SIDES];
    let mut face_u = [0.0_f32; SIDES + 1];

    for i in 0..SIDES {
        let theta = i as f32 * TAU / SIDES as f32 + ANGLE_OFFSETS[i];
        let dir = Vec2::new(theta.cos(), theta.sin());
        let r = RADII[i];
        base_ring[i] = Vec3::new(dir.x * r * 0.84, 0.0, dir.y * r * 0.84);
        waist_ring[i] = Vec3::new(dir.x * r, 0.18, dir.y * r);
        crown_ring[i] = Vec3::new(dir.x * r * 0.85, CROWN_HEIGHTS[i], dir.y * r * 0.85);
        face_u[i] = i as f32 / SIDES as f32;
    }
    face_u[SIDES] = 1.0;

    let base_center = Vec3::ZERO;
    let apex = Vec3::new(0.025, 1.0, -0.02);

    let mut builder = FlatMeshBuilder::with_triangle_capacity(SIDES * 6);

    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = face_u[i];
        let u1 = face_u[i + 1];
        let u_mid = 0.5 * (u0 + u1);

        let b0 = base_ring[i];
        let b1 = base_ring[next];
        let w0 = waist_ring[i];
        let w1 = waist_ring[next];
        let c0 = crown_ring[i];
        let c1 = crown_ring[next];

        let side_out = Vec3::new(w0.x + w1.x, 0.0, w0.z + w1.z).normalize_or_zero();

        builder.push_tri(
            [
                (base_center, [u_mid, 0.0]),
                (b1, [u1, 0.0]),
                (b0, [u0, 0.0]),
            ],
            -Vec3::Y,
        );

        builder.push_quad(
            [
                (b0, [u0, 0.0]),
                (b1, [u1, 0.0]),
                (w1, [u1, 0.18]),
                (w0, [u0, 0.18]),
            ],
            side_out,
        );

        builder.push_quad(
            [
                (w0, [u0, 0.18]),
                (w1, [u1, 0.18]),
                (c1, [u1, c1.y]),
                (c0, [u0, c0.y]),
            ],
            side_out,
        );

        let crown_out = (side_out + Vec3::Y * 0.45).normalize_or_zero();
        builder.push_tri(
            [(c0, [u0, c0.y]), (c1, [u1, c1.y]), (apex, [u_mid, 1.0])],
            crown_out,
        );
    }

    builder.finish()
}

pub fn crystal_rock_base_mesh() -> Mesh {
    const SIDES: usize = 9;
    const ROOT_RADII: [f32; SIDES] = [0.44, 0.32, 0.50, 0.36, 0.46, 0.30, 0.48, 0.34, 0.42];
    const BASE_RADII: [f32; SIDES] = [1.02, 0.82, 1.12, 0.88, 1.06, 0.80, 1.10, 0.86, 0.98];
    const BASE_Y: [f32; SIDES] = [
        -0.30, -0.44, -0.26, -0.40, -0.32, -0.46, -0.28, -0.42, -0.34,
    ];
    const MID_RADII: [f32; SIDES] = [0.94, 1.06, 0.84, 1.02, 0.82, 1.00, 0.90, 1.08, 0.84];
    const MID_Y: [f32; SIDES] = [-0.02, 0.06, -0.01, 0.08, -0.04, 0.05, 0.01, 0.07, -0.02];
    const TOP_RADII: [f32; SIDES] = [0.56, 0.48, 0.62, 0.50, 0.58, 0.46, 0.60, 0.52, 0.48];
    const TOP_Y: [f32; SIDES] = [0.16, 0.21, 0.14, 0.22, 0.15, 0.20, 0.17, 0.22, 0.15];

    let mut root_ring = [Vec3::ZERO; SIDES];
    let mut bottom_ring = [Vec3::ZERO; SIDES];
    let mut mid_ring = [Vec3::ZERO; SIDES];
    let mut top_ring = [Vec3::ZERO; SIDES];

    for i in 0..SIDES {
        let theta = i as f32 * TAU / SIDES as f32;
        let twist_root = theta - 0.16;
        let twist_mid = theta + 0.18;
        let twist_top = theta + 0.31;
        root_ring[i] = Vec3::new(
            twist_root.cos() * ROOT_RADII[i],
            -0.82,
            twist_root.sin() * ROOT_RADII[i],
        );
        bottom_ring[i] = Vec3::new(
            theta.cos() * BASE_RADII[i],
            BASE_Y[i],
            theta.sin() * BASE_RADII[i],
        );
        mid_ring[i] = Vec3::new(
            twist_mid.cos() * MID_RADII[i],
            MID_Y[i],
            twist_mid.sin() * MID_RADII[i],
        );
        top_ring[i] = Vec3::new(
            twist_top.cos() * TOP_RADII[i],
            TOP_Y[i],
            twist_top.sin() * TOP_RADII[i],
        );
    }

    let root_tip = Vec3::new(0.03, -1.12, -0.02);
    let top_center = Vec3::new(0.02, 0.21, -0.01);
    let norm_y = |y: f32| ((y + 1.12) / 1.34).clamp(0.0, 1.0);

    let mut builder = FlatMeshBuilder::with_triangle_capacity(SIDES * 8);

    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = i as f32 / SIDES as f32;
        let u1 = (i + 1) as f32 / SIDES as f32;
        let u_mid = 0.5 * (u0 + u1);

        let r0 = root_ring[i];
        let r1 = root_ring[next];
        let b0 = bottom_ring[i];
        let b1 = bottom_ring[next];
        let m0 = mid_ring[i];
        let m1 = mid_ring[next];
        let t0 = top_ring[i];
        let t1 = top_ring[next];

        let tip_out = Vec3::new(r0.x + r1.x, -0.65, r0.z + r1.z).normalize_or_zero();
        builder.push_tri(
            [
                (root_tip, [u_mid, 0.0]),
                (r1, [u1, norm_y(r1.y)]),
                (r0, [u0, norm_y(r0.y)]),
            ],
            tip_out,
        );

        let root_out = Vec3::new(r0.x + r1.x + b0.x + b1.x, -0.55, r0.z + r1.z + b0.z + b1.z)
            .normalize_or_zero();
        builder.push_quad(
            [
                (r0, [u0, norm_y(r0.y)]),
                (r1, [u1, norm_y(r1.y)]),
                (b1, [u1, norm_y(b1.y)]),
                (b0, [u0, norm_y(b0.y)]),
            ],
            root_out,
        );

        let lower_out = Vec3::new(b0.x + b1.x + m0.x + m1.x, 0.2, b0.z + b1.z + m0.z + m1.z)
            .normalize_or_zero();
        builder.push_quad(
            [
                (b0, [u0, norm_y(b0.y)]),
                (b1, [u1, norm_y(b1.y)]),
                (m1, [u1, norm_y(m1.y)]),
                (m0, [u0, norm_y(m0.y)]),
            ],
            lower_out,
        );

        let upper_out = Vec3::new(m0.x + m1.x + t0.x + t1.x, 1.1, m0.z + m1.z + t0.z + t1.z)
            .normalize_or_zero();
        builder.push_quad(
            [
                (m0, [u0, norm_y(m0.y)]),
                (m1, [u1, norm_y(m1.y)]),
                (t1, [u1, norm_y(t1.y)]),
                (t0, [u0, norm_y(t0.y)]),
            ],
            upper_out,
        );

        builder.push_tri(
            [
                (t0, [u0, norm_y(t0.y)]),
                (t1, [u1, norm_y(t1.y)]),
                (top_center, [u_mid, norm_y(top_center.y)]),
            ],
            Vec3::Y,
        );
    }

    builder.finish()
}

pub fn portal_ring_mesh(segments: usize, major_r: f32, tube_w: f32, tube_h: f32) -> Mesh {
    let segs = segments.max(8);
    let hw = tube_w * 0.5;
    let hh = tube_h * 0.5;
    let cw = hw * 0.68;
    let ch = hh * 0.64;

    const PROFILE_LEN: usize = 8;
    let profile: [(f32, f32); PROFILE_LEN] = [
        (hw, ch),
        (cw, hh),
        (-cw, hh),
        (-hw, ch),
        (-hw, -ch),
        (-cw, -hh),
        (cw, -hh),
        (hw, -ch),
    ];

    let mut builder = FlatMeshBuilder::with_triangle_capacity(segs * PROFILE_LEN * 2);

    for s in 0..segs {
        let a0 = s as f32 * TAU / segs as f32;
        let a1 = (s + 1) as f32 * TAU / segs as f32;
        let radial0 = Vec3::new(a0.cos(), 0.0, a0.sin());
        let radial1 = Vec3::new(a1.cos(), 0.0, a1.sin());
        let center0 = radial0 * major_r;
        let center1 = radial1 * major_r;
        let u0 = s as f32 / segs as f32;
        let u1 = (s + 1) as f32 / segs as f32;

        for p in 0..PROFILE_LEN {
            let p_next = (p + 1) % PROFILE_LEN;
            let (dr0, dy0) = profile[p];
            let (dr1, dy1) = profile[p_next];

            let v00 = center0 + radial0 * dr0 + Vec3::Y * dy0;
            let v10 = center1 + radial1 * dr0 + Vec3::Y * dy0;
            let v11 = center1 + radial1 * dr1 + Vec3::Y * dy1;
            let v01 = center0 + radial0 * dr1 + Vec3::Y * dy1;

            let mid_center = (center0 + center1) * 0.5;
            let mid_face = (v00 + v10 + v11 + v01) * 0.25;
            let outward = (mid_face - mid_center).normalize_or_zero();

            let pv0 = p as f32 / PROFILE_LEN as f32;
            let pv1 = (p + 1) as f32 / PROFILE_LEN as f32;

            builder.push_quad(
                [
                    (v00, [u0, pv0]),
                    (v10, [u1, pv0]),
                    (v11, [u1, pv1]),
                    (v01, [u0, pv1]),
                ],
                outward,
            );
        }
    }

    builder.finish()
}

fn sphere_uv(p: Vec3) -> [f32; 2] {
    let u = p.z.atan2(p.x) / TAU + 0.5;
    let v = (p.y * 0.5 + 0.5).clamp(0.0, 1.0);
    [u, v]
}

fn subdivided_icosphere_mesh(
    geodesic_subdivisions: u32,
    smooth_subdivisions: u32,
    with_barycentric: bool,
) -> Mesh {
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let base_verts = [
        Vec3::new(-1.0, phi, 0.0).normalize(),
        Vec3::new(1.0, phi, 0.0).normalize(),
        Vec3::new(-1.0, -phi, 0.0).normalize(),
        Vec3::new(1.0, -phi, 0.0).normalize(),
        Vec3::new(0.0, -1.0, phi).normalize(),
        Vec3::new(0.0, 1.0, phi).normalize(),
        Vec3::new(0.0, -1.0, -phi).normalize(),
        Vec3::new(0.0, 1.0, -phi).normalize(),
        Vec3::new(phi, 0.0, -1.0).normalize(),
        Vec3::new(phi, 0.0, 1.0).normalize(),
        Vec3::new(-phi, 0.0, -1.0).normalize(),
        Vec3::new(-phi, 0.0, 1.0).normalize(),
    ];
    const BASE_FACES: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    let mut parent_tris: Vec<[Vec3; 3]> = BASE_FACES
        .iter()
        .map(|&[i, j, k]| [base_verts[i], base_verts[j], base_verts[k]])
        .collect();

    for _ in 0..geodesic_subdivisions {
        let mut next = Vec::with_capacity(parent_tris.len() * 4);
        for [a, b, c] in parent_tris {
            let ab = (a + b).normalize();
            let bc = (b + c).normalize();
            let ca = (c + a).normalize();
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        parent_tris = next;
    }

    let mut tris: Vec<[(Vec3, Vec3); 3]> = parent_tris
        .into_iter()
        .map(|[a, b, c]| [(a, Vec3::X), (b, Vec3::Y), (c, Vec3::Z)])
        .collect();

    for _ in 0..smooth_subdivisions {
        let mut next = Vec::with_capacity(tris.len() * 4);
        for [(a, ba), (b, bb), (c, bc)] in tris {
            let ab = (a + b).normalize();
            let bc_p = (b + c).normalize();
            let ca = (c + a).normalize();
            let bab = (ba + bb) * 0.5;
            let bbc = (bb + bc) * 0.5;
            let bca = (bc + ba) * 0.5;
            next.push([(a, ba), (ab, bab), (ca, bca)]);
            next.push([(b, bb), (bc_p, bbc), (ab, bab)]);
            next.push([(c, bc), (ca, bca), (bc_p, bbc)]);
            next.push([(ab, bab), (bc_p, bbc), (ca, bca)]);
        }
        tris = next;
    }

    let mut builder = if with_barycentric {
        FlatMeshBuilder::with_barycentric_capacity(tris.len())
    } else {
        FlatMeshBuilder::with_triangle_capacity(tris.len())
    };

    for [(a, ba), (b, bb), (c, bc)] in tris {
        let outward = (a + b + c).normalize_or_zero();
        builder.push_tri_smooth_bary(
            [(a, sphere_uv(a)), (b, sphere_uv(b)), (c, sphere_uv(c))],
            [a.normalize(), b.normalize(), c.normalize()],
            [
                [ba.x, ba.y, ba.z, 1.0],
                [bb.x, bb.y, bb.z, 1.0],
                [bc.x, bc.y, bc.z, 1.0],
            ],
            outward,
        );
    }

    builder.finish()
}

pub fn geodesic_dome_mesh() -> Mesh {
    subdivided_icosphere_mesh(1, 2, true)
}

pub fn parabolic_dish_mesh() -> Mesh {
    const SIDES: usize = 8;
    const RINGS: [(f32, f32, f32); 7] = [
        (0.26, 0.20, 0.14),
        (0.62, 0.02, 0.32),
        (0.94, -0.32, 0.48),
        (1.00, -0.36, 0.52),
        (0.97, -0.25, 0.62),
        (0.64, 0.10, 0.78),
        (0.28, 0.29, 0.90),
    ];

    let hub_front = Vec3::new(0.0, 0.0, 0.24);
    let hub_back = Vec3::new(0.0, 0.0, 0.34);

    let mut ring_pts = [[Vec3::ZERO; SIDES]; RINGS.len()];
    let mut dirs = [Vec2::ZERO; SIDES];
    for i in 0..SIDES {
        let theta = i as f32 * TAU / SIDES as f32;
        dirs[i] = Vec2::new(theta.cos(), theta.sin());
        for (ring_idx, &(r, z, _)) in RINGS.iter().enumerate() {
            ring_pts[ring_idx][i] = Vec3::new(dirs[i].x * r, dirs[i].y * r, z);
        }
    }

    let mut builder = FlatMeshBuilder::with_barycentric_capacity(SIDES * 14);

    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = i as f32 / SIDES as f32;
        let u1 = (i + 1) as f32 / SIDES as f32;
        let u_mid = 0.5 * (u0 + u1);
        let mid_dir = (dirs[i] + dirs[next]).normalize_or_zero();
        let radial = Vec3::new(mid_dir.x, mid_dir.y, 0.0);

        builder.push_tri(
            [
                (hub_front, [u_mid, 0.0]),
                (ring_pts[0][next], [u1, RINGS[0].2]),
                (ring_pts[0][i], [u0, RINGS[0].2]),
            ],
            -Vec3::Z,
        );

        let band_outwards = [
            (-radial * 0.35 - Vec3::Z).normalize(),
            (-radial * 0.58 - Vec3::Z).normalize(),
            (radial * 0.35 - Vec3::Z).normalize(),
            radial,
            (radial * 0.58 + Vec3::Z).normalize(),
            (radial * 0.35 + Vec3::Z).normalize(),
        ];

        for (band, outward) in band_outwards.into_iter().enumerate() {
            let v0 = RINGS[band].2;
            let v1 = RINGS[band + 1].2;
            builder.push_quad(
                [
                    (ring_pts[band][i], [u0, v0]),
                    (ring_pts[band][next], [u1, v0]),
                    (ring_pts[band + 1][next], [u1, v1]),
                    (ring_pts[band + 1][i], [u0, v1]),
                ],
                outward,
            );
        }

        builder.push_tri(
            [
                (ring_pts[6][i], [u0, RINGS[6].2]),
                (ring_pts[6][next], [u1, RINGS[6].2]),
                (hub_back, [u_mid, 1.0]),
            ],
            Vec3::Z,
        );
    }

    builder.finish()
}

fn lathe_profile_z(
    sides: usize,
    profile: &[(f32, f32)],
    start_cap: (f32, Vec3),
    end_cap: (f32, Vec3),
) -> Mesh {
    let mut builder = FlatMeshBuilder::with_triangle_capacity(sides * (profile.len() * 2));
    let mut dirs = Vec::with_capacity(sides);
    for i in 0..sides {
        let theta = i as f32 * TAU / sides as f32;
        dirs.push(Vec2::new(theta.cos(), theta.sin()));
    }

    let z_min = profile
        .iter()
        .map(|&(_, z)| z)
        .chain([start_cap.0, end_cap.0])
        .fold(f32::INFINITY, f32::min);
    let z_max = profile
        .iter()
        .map(|&(_, z)| z)
        .chain([start_cap.0, end_cap.0])
        .fold(f32::NEG_INFINITY, f32::max);
    let z_span = (z_max - z_min).max(1e-4);
    let norm_z = |z: f32| ((z - z_min) / z_span).clamp(0.0, 1.0);

    let ring_point = |dir: Vec2, r: f32, z: f32| Vec3::new(dir.x * r, dir.y * r, z);

    let start_center = Vec3::new(0.0, 0.0, start_cap.0);
    let end_center = Vec3::new(0.0, 0.0, end_cap.0);

    for i in 0..sides {
        let next = (i + 1) % sides;
        let u0 = i as f32 / sides as f32;
        let u1 = (i + 1) as f32 / sides as f32;
        let u_mid = 0.5 * (u0 + u1);
        let d0 = dirs[i];
        let d1 = dirs[next];
        let mid_dir = (d0 + d1).normalize_or_zero();
        let radial = Vec3::new(mid_dir.x, mid_dir.y, 0.0);

        let (r0, z0) = profile[0];
        builder.push_tri(
            [
                (start_center, [u_mid, norm_z(start_cap.0)]),
                (ring_point(d0, r0, z0), [u0, norm_z(z0)]),
                (ring_point(d1, r0, z0), [u1, norm_z(z0)]),
            ],
            start_cap.1,
        );

        for seg in 0..(profile.len() - 1) {
            let (ra, za) = profile[seg];
            let (rb, zb) = profile[seg + 1];
            let dr = rb - ra;
            let dz = zb - za;
            let p00 = ring_point(d0, ra, za);
            let p10 = ring_point(d1, ra, za);
            let p11 = ring_point(d1, rb, zb);
            let p01 = ring_point(d0, rb, zb);
            let outward = (radial * dz - Vec3::Z * dr).normalize_or_zero();
            let outward = if outward.length_squared() < 1e-6 {
                radial
            } else {
                outward
            };
            builder.push_quad(
                [
                    (p00, [u0, norm_z(za)]),
                    (p10, [u1, norm_z(za)]),
                    (p11, [u1, norm_z(zb)]),
                    (p01, [u0, norm_z(zb)]),
                ],
                outward,
            );
        }

        let (rl, zl) = profile[profile.len() - 1];
        builder.push_tri(
            [
                (ring_point(d0, rl, zl), [u0, norm_z(zl)]),
                (ring_point(d1, rl, zl), [u1, norm_z(zl)]),
                (end_center, [u_mid, norm_z(end_cap.0)]),
            ],
            end_cap.1,
        );
    }

    builder.finish()
}

pub fn thruster_nozzle_mesh() -> Mesh {
    const PROFILE: [(f32, f32); 8] = [
        (0.54, -0.55),
        (0.66, -0.36),
        (0.52, -0.18),
        (0.78, 0.16),
        (1.00, 0.50),
        (0.94, 0.55),
        (0.82, 0.52),
        (0.38, -0.04),
    ];
    lathe_profile_z(8, &PROFILE, (-0.55, -Vec3::Z), (-0.08, Vec3::Z))
}

pub fn cannon_barrel_mesh() -> Mesh {
    const PROFILE: [(f32, f32); 12] = [
        (0.40, -0.96),
        (0.62, -1.00),
        (0.72, -0.93),
        (0.54, -0.82),
        (0.74, -0.76),
        (0.78, -0.69),
        (0.66, -0.50),
        (0.88, -0.45),
        (0.90, -0.38),
        (0.76, -0.20),
        (1.00, -0.14),
        (1.00, 0.00),
    ];
    lathe_profile_z(8, &PROFILE, (-0.84, -Vec3::Z), (0.0, Vec3::Z))
}

pub fn gimbal_ring_mesh(inner_r: f32, outer_r: f32, segments: usize) -> Mesh {
    let inner = inner_r.min(outer_r).max(0.01);
    let outer = outer_r.max(inner + 0.01);
    let major_r = 0.5 * (inner + outer);
    let tube_w = outer - inner;
    let tube_h = tube_w * 0.85;
    portal_ring_mesh(segments.max(12), major_r, tube_w, tube_h)
}

pub fn plasma_lance_mesh() -> Mesh {
    const SIDES: usize = 6;
    const RINGS: [(f32, f32); 3] = [(1.0, 1.8), (0.54, -2.5), (0.20, -7.0)];
    let nose_tip = Vec3::new(0.0, 4.5, 0.0);
    let tail_tip = Vec3::new(0.0, -11.5, 0.0);
    let norm_y = |y: f32| ((y + 11.5) / 16.0).clamp(0.0, 1.0);

    let mut dirs = [Vec2::ZERO; SIDES];
    let mut ring_pts = [[Vec3::ZERO; SIDES]; RINGS.len()];
    for i in 0..SIDES {
        let theta = i as f32 * TAU / SIDES as f32;
        dirs[i] = Vec2::new(theta.cos(), theta.sin());
        for (ri, &(r, y)) in RINGS.iter().enumerate() {
            ring_pts[ri][i] = Vec3::new(dirs[i].x * r, y, dirs[i].y * r);
        }
    }

    let mut builder = FlatMeshBuilder::with_triangle_capacity(SIDES * 6);
    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = i as f32 / SIDES as f32;
        let u1 = (i + 1) as f32 / SIDES as f32;
        let u_mid = 0.5 * (u0 + u1);
        let mid_dir = (dirs[i] + dirs[next]).normalize_or_zero();
        let radial = Vec3::new(mid_dir.x, 0.0, mid_dir.y);

        let nose_out = (radial + Vec3::Y * 0.45).normalize();
        builder.push_tri(
            [
                (ring_pts[0][i], [u0, norm_y(RINGS[0].1)]),
                (ring_pts[0][next], [u1, norm_y(RINGS[0].1)]),
                (nose_tip, [u_mid, 1.0]),
            ],
            nose_out,
        );

        for band in 0..(RINGS.len() - 1) {
            let v0 = norm_y(RINGS[band].1);
            let v1 = norm_y(RINGS[band + 1].1);
            builder.push_quad(
                [
                    (ring_pts[band][i], [u0, v0]),
                    (ring_pts[band][next], [u1, v0]),
                    (ring_pts[band + 1][next], [u1, v1]),
                    (ring_pts[band + 1][i], [u0, v1]),
                ],
                radial,
            );
        }

        let tail_out = (radial - Vec3::Y * 0.25).normalize();
        let last = RINGS.len() - 1;
        builder.push_tri(
            [
                (ring_pts[last][next], [u1, norm_y(RINGS[last].1)]),
                (ring_pts[last][i], [u0, norm_y(RINGS[last].1)]),
                (tail_tip, [u_mid, 0.0]),
            ],
            tail_out,
        );
    }

    builder.finish()
}

pub fn starburst_mesh() -> Mesh {
    let diag = 1.0 / 3.0_f32.sqrt();
    let spikes: [(Vec3, f32, f32, f32); 14] = [
        (Vec3::X, 1.0, 0.20, 0.06),
        (-Vec3::X, 1.0, 0.20, 0.06),
        (Vec3::Y, 1.0, 0.20, 0.06),
        (-Vec3::Y, 1.0, 0.20, 0.06),
        (Vec3::Z, 1.0, 0.20, 0.06),
        (-Vec3::Z, 1.0, 0.20, 0.06),
        (Vec3::new(diag, diag, diag), 0.72, 0.13, 0.05),
        (Vec3::new(-diag, diag, diag), 0.72, 0.13, 0.05),
        (Vec3::new(diag, -diag, diag), 0.72, 0.13, 0.05),
        (Vec3::new(-diag, -diag, diag), 0.72, 0.13, 0.05),
        (Vec3::new(diag, diag, -diag), 0.72, 0.13, 0.05),
        (Vec3::new(-diag, diag, -diag), 0.72, 0.13, 0.05),
        (Vec3::new(diag, -diag, -diag), 0.72, 0.13, 0.05),
        (Vec3::new(-diag, -diag, -diag), 0.72, 0.13, 0.05),
    ];

    let mut builder = FlatMeshBuilder::with_triangle_capacity(spikes.len() * 4);
    for (axis, length, base_r, base_offset) in spikes {
        let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let u = axis.cross(up_ref).normalize();
        let w = axis.cross(u).normalize();
        let center = axis * base_offset;
        let corners = [
            center + u * base_r,
            center + w * base_r,
            center - u * base_r,
            center - w * base_r,
        ];
        let tip = axis * length;

        for i in 0..4 {
            let next = (i + 1) % 4;
            let u0 = i as f32 / 4.0;
            let u1 = (i + 1) as f32 / 4.0;
            let u_mid = 0.5 * (u0 + u1);
            let outward = ((corners[i] - center) + (corners[next] - center) + axis * base_r)
                .normalize_or_zero();
            builder.push_tri(
                [
                    (corners[i], [u0, 0.0]),
                    (corners[next], [u1, 0.0]),
                    (tip, [u_mid, 1.0]),
                ],
                outward,
            );
        }
    }

    builder.finish()
}

pub fn crystal_splinter_mesh() -> Mesh {
    const SIDES: usize = 5;
    const UPPER_RADII: [f32; SIDES] = [0.54, 0.30, 0.62, 0.28, 0.46];
    const UPPER_Y: [f32; SIDES] = [0.32, 0.44, 0.26, 0.48, 0.36];
    const LOWER_RADII: [f32; SIDES] = [0.46, 0.58, 0.32, 0.52, 0.34];
    const LOWER_Y: [f32; SIDES] = [-0.28, -0.16, -0.34, -0.20, -0.30];

    let top_tip = Vec3::new(0.14, 1.18, -0.09);
    let bot_tip = Vec3::new(-0.16, -0.98, 0.11);
    let norm_y = |y: f32| ((y + 0.98) / 2.16).clamp(0.0, 1.0);

    let mut upper_ring = [Vec3::ZERO; SIDES];
    let mut lower_ring = [Vec3::ZERO; SIDES];
    for i in 0..SIDES {
        let theta_u = i as f32 * TAU / SIDES as f32;
        let theta_l = theta_u + 0.22;
        upper_ring[i] = Vec3::new(
            theta_u.cos() * UPPER_RADII[i],
            UPPER_Y[i],
            theta_u.sin() * UPPER_RADII[i],
        );
        lower_ring[i] = Vec3::new(
            theta_l.cos() * LOWER_RADII[i],
            LOWER_Y[i],
            theta_l.sin() * LOWER_RADII[i],
        );
    }

    let mut builder = FlatMeshBuilder::with_triangle_capacity(SIDES * 4);
    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = i as f32 / SIDES as f32;
        let u1 = (i + 1) as f32 / SIDES as f32;
        let u_mid = 0.5 * (u0 + u1);

        let a = upper_ring[i];
        let b = upper_ring[next];
        let c = lower_ring[next];
        let d = lower_ring[i];

        let top_out = (a + b + Vec3::Y * 0.45).normalize_or_zero();
        builder.push_tri(
            [
                (a, [u0, norm_y(a.y)]),
                (b, [u1, norm_y(b.y)]),
                (top_tip, [u_mid, 1.0]),
            ],
            top_out,
        );

        let side_out =
            Vec3::new(a.x + b.x + c.x + d.x, 0.0, a.z + b.z + c.z + d.z).normalize_or_zero();
        builder.push_quad(
            [
                (a, [u0, norm_y(a.y)]),
                (b, [u1, norm_y(b.y)]),
                (c, [u1, norm_y(c.y)]),
                (d, [u0, norm_y(d.y)]),
            ],
            side_out,
        );

        let bot_out = (c + d - Vec3::Y * 0.45).normalize_or_zero();
        builder.push_tri(
            [
                (c, [u1, norm_y(c.y)]),
                (d, [u0, norm_y(d.y)]),
                (bot_tip, [u_mid, 0.0]),
            ],
            bot_out,
        );
    }

    builder.finish()
}

pub fn thruster_plume_mesh() -> Mesh {
    const SIDES: usize = 24;
    const RINGS: [(f32, f32); 5] = [
        (0.44, 0.00),
        (0.56, 0.10),
        (0.36, 0.38),
        (0.15, 0.72),
        (0.00, 1.00),
    ];
    let tip = Vec3::Y;

    let mut dirs = [Vec2::ZERO; SIDES];
    let mut ring_pts = [[Vec3::ZERO; SIDES]; RINGS.len() - 1];
    let mut ring_slope = [(1.0_f32, 0.0_f32); RINGS.len()];
    for (ri, slot) in ring_slope.iter_mut().enumerate() {
        let prev = ri.saturating_sub(1);
        let next = (ri + 1).min(RINGS.len() - 1);
        let dr = RINGS[next].0 - RINGS[prev].0;
        let dy = RINGS[next].1 - RINGS[prev].1;
        let len = (dr * dr + dy * dy).sqrt().max(1e-5);
        *slot = (dy / len, -dr / len);
    }

    for i in 0..SIDES {
        let theta = i as f32 * TAU / SIDES as f32;
        dirs[i] = Vec2::new(theta.cos(), theta.sin());
        for (ri, &(r, y)) in RINGS.iter().take(RINGS.len() - 1).enumerate() {
            ring_pts[ri][i] = Vec3::new(dirs[i].x * r, y, dirs[i].y * r);
        }
    }

    let slope_normal = |dir: Vec2, ri: usize| {
        let (nr, ny) = ring_slope[ri];
        Vec3::new(dir.x * nr, ny, dir.y * nr).normalize()
    };

    let mut builder = FlatMeshBuilder::with_triangle_capacity(SIDES * ((RINGS.len() - 2) * 2 + 1));
    for i in 0..SIDES {
        let next = (i + 1) % SIDES;
        let u0 = i as f32 / SIDES as f32;
        let u1 = (i + 1) as f32 / SIDES as f32;
        let u_mid = 0.5 * (u0 + u1);
        let mid_dir = (dirs[i] + dirs[next]).normalize_or_zero();
        let radial = Vec3::new(mid_dir.x, 0.0, mid_dir.y);

        for band in 0..(RINGS.len() - 2) {
            let v0 = RINGS[band].1;
            let v1 = RINGS[band + 1].1;
            let n00 = slope_normal(dirs[i], band);
            let n10 = slope_normal(dirs[next], band);
            let n11 = slope_normal(dirs[next], band + 1);
            let n01 = slope_normal(dirs[i], band + 1);
            builder.push_quad_smooth(
                [
                    (ring_pts[band][i], [u0, v0]),
                    (ring_pts[band][next], [u1, v0]),
                    (ring_pts[band + 1][next], [u1, v1]),
                    (ring_pts[band + 1][i], [u0, v1]),
                ],
                [n00, n10, n11, n01],
                radial,
            );
        }

        let last = RINGS.len() - 2;
        let n0 = slope_normal(dirs[i], last);
        let n1 = slope_normal(dirs[next], last);
        let n_tip = slope_normal(mid_dir, RINGS.len() - 1);
        let tip_out = (radial + Vec3::Y * 0.35).normalize();
        builder.push_tri_smooth(
            [
                (ring_pts[last][i], [u0, RINGS[last].1]),
                (ring_pts[last][next], [u1, RINGS[last].1]),
                (tip, [u_mid, 1.0]),
            ],
            [n0, n1, n_tip],
            tip_out,
        );
    }

    builder.finish()
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    fn assert_valid_flat_mesh(mesh: &Mesh, min_tris: usize) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing uvs");
        };

        assert_eq!(positions.len(), normals.len());
        assert_eq!(positions.len(), uvs.len());
        assert_eq!(positions.len() % 3, 0);
        assert!(positions.len() / 3 >= min_tris);

        for tri in 0..(positions.len() / 3) {
            let base = tri * 3;
            let n0 = Vec3::from_array(normals[base]);
            let n1 = Vec3::from_array(normals[base + 1]);
            let n2 = Vec3::from_array(normals[base + 2]);
            assert!((n0.length() - 1.0).abs() < 1e-4, "non-unit normal {n0:?}");
            assert!((n0 - n1).length() < 1e-5);
            assert!((n0 - n2).length() < 1e-5);

            for v in 0..3 {
                let uv = uvs[base + v];
                assert!(uv[0].is_finite() && uv[1].is_finite());
                assert!(
                    (-1e-4..=1.0001).contains(&uv[1]),
                    "uv.y out of range: {uv:?}"
                );
            }
        }
    }

    fn assert_valid_smooth_mesh(mesh: &Mesh, min_tris: usize) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing uvs");
        };

        assert_eq!(positions.len(), normals.len());
        assert_eq!(positions.len(), uvs.len());
        assert_eq!(positions.len() % 3, 0);
        assert!(positions.len() / 3 >= min_tris);

        let mut has_varying_normals = false;
        for tri in 0..(positions.len() / 3) {
            let base = tri * 3;
            let n0 = Vec3::from_array(normals[base]);
            let n1 = Vec3::from_array(normals[base + 1]);
            let n2 = Vec3::from_array(normals[base + 2]);
            for n in [n0, n1, n2] {
                assert!((n.length() - 1.0).abs() < 1e-4, "non-unit normal {n:?}");
            }
            if (n0 - n1).length() > 1e-3 || (n0 - n2).length() > 1e-3 {
                has_varying_normals = true;
            }

            for v in 0..3 {
                let uv = uvs[base + v];
                assert!(uv[0].is_finite() && uv[1].is_finite());
                assert!(
                    (-1e-4..=1.0001).contains(&uv[1]),
                    "uv.y out of range: {uv:?}"
                );
            }
        }
        assert!(
            has_varying_normals,
            "expected smooth varying vertex normals"
        );
    }

    fn assert_valid_barycentric_colors(mesh: &Mesh) {
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing barycentric vertex colors");
        };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        assert_eq!(colors.len(), positions.len());
        for c in colors {
            assert!(
                c.iter()
                    .all(|v| v.is_finite() && (-1e-4..=1.0001).contains(v))
            );
            assert!((c[3] - 1.0).abs() < 1e-5);
            assert!(c[0] + c[1] + c[2] >= 0.99);
        }
    }

    fn assert_valid_barycentric_mesh(mesh: &Mesh, min_tris: usize) {
        assert_valid_flat_mesh(mesh, min_tris);
        assert_valid_barycentric_colors(mesh);
    }

    fn assert_valid_smooth_barycentric_mesh(mesh: &Mesh, min_tris: usize) {
        assert_valid_smooth_mesh(mesh, min_tris);
        assert_valid_barycentric_colors(mesh);
    }

    #[test]
    fn procedural_crystal_and_portal_meshes_have_valid_flat_normals_and_uvs() {
        let shard = crystal_shard_mesh();
        assert_valid_flat_mesh(&shard, 30);

        let rock = crystal_rock_base_mesh();
        assert_valid_flat_mesh(&rock, 45);

        let ring = portal_ring_mesh(48, 205.0, 22.0, 18.0);
        assert_valid_flat_mesh(&ring, 48 * 16);
    }

    #[test]
    fn hero_ship_hardware_and_geodesic_meshes_are_valid() {
        let dome = geodesic_dome_mesh();
        assert_valid_smooth_barycentric_mesh(&dome, 1280);

        let dish = parabolic_dish_mesh();
        assert_valid_barycentric_mesh(&dish, 80);

        let nozzle = thruster_nozzle_mesh();
        assert_valid_flat_mesh(&nozzle, 80);

        let barrel = cannon_barrel_mesh();
        assert_valid_flat_mesh(&barrel, 120);

        let gimbal = gimbal_ring_mesh(0.92, 1.0, 24);
        assert_valid_flat_mesh(&gimbal, 24 * 16);
    }

    #[test]
    fn combat_vfx_procedural_meshes_are_valid() {
        let lance = plasma_lance_mesh();
        assert_valid_flat_mesh(&lance, 36);

        let starburst = starburst_mesh();
        assert_valid_flat_mesh(&starburst, 56);

        let splinter = crystal_splinter_mesh();
        assert_valid_flat_mesh(&splinter, 20);

        let plume = thruster_plume_mesh();
        assert_valid_smooth_mesh(&plume, 64);
    }
}
