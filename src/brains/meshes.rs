use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

type Vertex = (Vec3, [f32; 2]);

struct FlatMeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
}

impl FlatMeshBuilder {
    fn with_triangle_capacity(triangles: usize) -> Self {
        let verts = triangles * 3;
        Self {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
        }
    }

    fn push_tri(&mut self, verts: [Vertex; 3], outward: Vec3) {
        let [(a, uv_a), (b, uv_b), (c, uv_c)] = verts;
        let raw_n = (b - a).cross(c - a);
        let (p1, p2, u1, u2, n) = if raw_n.dot(outward) >= 0.0 {
            (b, c, uv_b, uv_c, raw_n.normalize_or_zero())
        } else {
            (c, b, uv_c, uv_b, (-raw_n).normalize_or_zero())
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
    }

    fn push_quad(&mut self, verts: [Vertex; 4], outward: Vec3) {
        let [a, b, c, d] = verts;
        self.push_tri([a, b, c], outward);
        self.push_tri([a, c, d], outward);
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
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

    #[test]
    fn procedural_crystal_and_portal_meshes_have_valid_flat_normals_and_uvs() {
        let shard = crystal_shard_mesh();
        assert_valid_flat_mesh(&shard, 30);

        let rock = crystal_rock_base_mesh();
        assert_valid_flat_mesh(&rock, 45);

        let ring = portal_ring_mesh(48, 205.0, 22.0, 18.0);
        assert_valid_flat_mesh(&ring, 48 * 16);
    }
}
