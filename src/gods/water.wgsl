import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

@group(3) @binding(0) var<uniform> water_params: vec4<f32>;
@group(3) @binding(1) var<uniform> sun_and_bridge: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(127.1, 311.7));
    q = q + dot(q, q + 34.23);
    return fract(q.x * q.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var acc = 0.0;
    var amp = 0.54;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    for (var i: i32 = 0; i < 3; i = i + 1) {
        acc = acc + amp * noise2(p);
        p = rot * p * 2.07 + vec2<f32>(11.3, 5.9);
        amp = amp * 0.48;
    }
    return acc;
}

fn caustic_lattice(p: vec2<f32>, t: f32) -> f32 {
    let a = sin(p.x * 1.35 + sin(p.y * 1.15 + t)) + cos(p.y * 1.42 - cos(p.x * 1.08 - t * 0.85));
    let q = mat2x2<f32>(0.62, -0.78, 0.78, 0.62) * p * 1.48;
    let b = sin(q.x * 1.28 - sin(q.y * 1.22 - t * 1.12)) + cos(q.y * 1.32 + cos(q.x * 1.18 + t * 0.92));
    let ridge_a = 1.0 - clamp(abs(a) * 0.55, 0.0, 1.0);
    let ridge_b = 1.0 - clamp(abs(b) * 0.55, 0.0, 1.0);
    return pow(ridge_a * ridge_b, 2.2);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tick = water_params.x;
    let mode = water_params.y;
    let v_dir = normalize(view.world_position - in.world_position.xyz);

    if mode >= 3.5 {
        let n = normalize(in.world_normal);
        let ndotv = abs(dot(n, v_dir));
        let edge_feather = pow(smoothstep(0.08, 0.72, ndotv), 1.35);
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        var base_col = vec4<f32>(1.0, 0.02, 0.004, 0.10);
        @if(VERTEX_COLORS) {
            base_col = in.color;
        }
        let t = tick * 0.14 + sun_and_bridge.z;
        let az = uv.x * 6.2831853;
        let crackle = fbm2(vec2<f32>(uv.x * 12.0 + sin(uv.y * 6.0 - t), uv.y * 5.2 + t * 1.5));
        let rib = pow(0.5 + 0.5 * cos(az * 11.0 - crackle * 2.6 + t * 1.1), 2.8);
        let v_ground = smoothstep(0.75, 0.02, uv.y) * smoothstep(0.0, 0.03, uv.y);
        let deep_blood = vec3<f32>(2.05, 0.008, 0.0);
        let hot_crimson = vec3<f32>(3.05, 0.015, 0.0);
        let flare_col = mix(deep_blood, hot_crimson, clamp(0.65 * rib + 0.35 * v_ground, 0.0, 1.0));
        let alpha = clamp(
            base_col.a * edge_feather * v_ground * (0.45 + 0.75 * rib) * sun_and_bridge.w,
            0.0,
            0.11,
        );
        return vec4<f32>(flare_col * base_col.rgb, alpha);
    }

    if mode >= 2.5 {
        let n = normalize(in.world_normal);
        let ndotv = abs(dot(n, v_dir));
        let sil_feather = pow(smoothstep(0.10, 0.90, ndotv), 1.95);
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        let t = tick * 0.046 + sun_and_bridge.z;
        let w1 = fbm2(vec2<f32>(uv.x * 5.4 + t * 0.34, uv.y * 4.2 - t * 0.86));
        let w2 = fbm2(vec2<f32>(uv.x * 10.6 - t * 0.52, uv.y * 7.8 - t * 1.42));
        let vapor = smoothstep(0.22, 0.84, 0.60 * w1 + 0.40 * w2);
        let u_fade = smoothstep(0.0, 0.22, min(uv.x, 1.0 - uv.x));
        let v_fade = smoothstep(0.0, 0.30, uv.y) * smoothstep(1.0, 0.18, uv.y);
        let sun_lift = clamp(0.55 + 0.45 * n.y, 0.0, 1.0);
        let sky_mist = vec3<f32>(0.50, 0.76, 0.98);
        let sunlit_spray = vec3<f32>(0.96, 0.99, 1.02);
        let mist_col = mix(sky_mist, sunlit_spray, clamp(0.35 * sun_lift + 0.65 * vapor, 0.0, 1.0));
        let alpha = clamp(
            sil_feather * u_fade * (0.35 + 0.65 * v_fade) * (0.28 + 0.72 * vapor) * sun_and_bridge.w,
            0.0,
            0.30,
        );
        return vec4<f32>(mist_col, alpha);
    }

    if mode >= 1.5 {
        let n = normalize(in.world_normal);
        let ndotv = abs(dot(n, v_dir));
        let edge_feather = pow(smoothstep(0.06, 0.72, ndotv), 1.32);
        let center_clear = 1.0 - 0.48 * smoothstep(0.64, 1.0, ndotv);
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        let az = uv.x * 6.2831853 + sun_and_bridge.z;
        let ray_broad = pow(0.5 + 0.5 * sin(az * 8.0 + tick * 0.052), 2.8);
        let ray_crisp = pow(0.5 + 0.5 * cos(az * 17.0 - tick * 0.078), 4.6);
        let ray_fine = pow(0.5 + 0.5 * sin(az * 26.0 + tick * 0.064), 5.8);
        let cascade_wave = 0.80 + 0.20 * fbm2(vec2<f32>(uv.x * 11.0, uv.y * 4.2 + tick * 0.105));
        var base_col = vec4<f32>(1.0, 0.86, 0.48, 0.075);
        @if(VERTEX_COLORS) {
            base_col = in.color;
        }
        let rich_amber_gold = vec3<f32>(6.2, 3.45, 0.14);
        let hot_sun_gold = vec3<f32>(9.6, 5.85, 0.34);
        let ray_mix = clamp(0.60 * ray_crisp + 0.45 * ray_fine + 0.24 * ray_broad, 0.0, 1.0);
        let ray_tint = mix(rich_amber_gold, hot_sun_gold, ray_mix);
        let shafts = 0.44 + 0.66 * ray_broad + 0.82 * ray_crisp + 0.56 * ray_fine;
        let low_fade = smoothstep(0.015, 0.28, uv.y);
        let low_soften = low_fade * sqrt(low_fade);
        let glow = ray_tint * base_col.rgb * shafts * cascade_wave;
        let peak_cap = 0.170 * clamp(sun_and_bridge.w, 0.015, 1.0);
        let alpha = clamp(
            base_col.a * low_soften * edge_feather * center_clear * shafts * sun_and_bridge.w,
            0.0,
            peak_cap,
        );
        return vec4<f32>(glow, alpha);
    }

    if mode >= 0.5 {
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        let t = tick * 0.062 + sun_and_bridge.z;
        let s1 = fbm2(vec2<f32>(uv.x * 8.5, uv.y * 3.4 - t * 1.45));
        let s2 = fbm2(vec2<f32>(uv.x * 16.0 + 4.1, uv.y * 5.8 - t * 2.15));
        let rib = 0.5 + 0.5 * sin(uv.x * 28.0 + s1 * 3.5);

        let edge_dist = min(uv.x, 1.0 - uv.x);
        let edge_alpha = smoothstep(0.0, 0.20, edge_dist);
        let edge_froth = (1.0 - smoothstep(0.05, 0.26, edge_dist)) * 0.48;
        let lip_feather = smoothstep(0.0, 0.08, uv.y) * smoothstep(0.32, 0.05, uv.y) * (0.45 + 0.55 * s1);
        let lower_spray = smoothstep(0.46, 0.92, uv.y) * 0.62;
        let streak_foam = smoothstep(0.40, 0.72, 0.54 * s1 + 0.34 * s2 + 0.12 * rib);
        let foam = clamp(lip_feather * 0.88 + streak_foam * 0.86 + edge_froth + lower_spray, 0.0, 1.0);

        let top_aqua = vec3<f32>(0.045, 0.675, 0.885);
        let deep_cerulean = vec3<f32>(0.095, 0.485, 0.885);
        let water_core = mix(top_aqua, deep_cerulean, smoothstep(0.12, 0.86, uv.y));
        let foam_white = vec3<f32>(0.94, 0.97, 1.00);
        let col = mix(water_core, foam_white, foam);

        let top_soft = smoothstep(0.0, 0.05, uv.y);
        let spray_breakup = mix(1.0, 0.35 + 0.65 * s2, smoothstep(0.55, 0.98, uv.y));
        let bottom_fade = smoothstep(1.0, 0.50, uv.y) * spray_breakup;
        let alpha = clamp(top_soft * edge_alpha * bottom_fade * sun_and_bridge.w * (0.64 + 0.34 * foam), 0.0, 0.95);
        return vec4<f32>(col, alpha);
    }

    let p = in.world_position.xz;
    let r = length(p);
    let raw_theta = atan2(-p.y, p.x);
    let theta = select(raw_theta, raw_theta + 6.2831853, raw_theta < 0.0);

    let inner_r = water_params.z;
    let outer_r = water_params.w;
    let d_inner = max(r - inner_r, 0.0);
    let d_outer = max(outer_r - r, 0.0);
    let bank_dist = min(d_inner, d_outer);

    let d_count = max(sun_and_bridge.x, 1.0);
    let bridge_hw = sun_and_bridge.y;
    let sector = 6.2831853 / d_count;
    let wrapped = fract(theta / sector + 0.5) - 0.5;
    let rel_ang = abs(wrapped) * sector;
    let across_dist = r * sin(min(rel_ang, 1.5707963));
    let under_bridge = 1.0 - smoothstep(bridge_hw - 1.0, bridge_hw + 3.4, across_dist);
    let pier_dist = abs(across_dist - (bridge_hw + 0.45));
    let pier_flank = (1.0 - smoothstep(0.0, 8.4, bank_dist))
        * (1.0 - smoothstep(0.2, 3.4, pier_dist));
    let pier_arch_foot = (1.0 - smoothstep(3.2, 7.0, bank_dist))
        * smoothstep(0.6, 2.4, bank_dist)
        * (1.0 - smoothstep(bridge_hw - 0.6, bridge_hw + 2.6, across_dist));

    let t = tick * 0.052;
    let w1 = sin(p.x * 0.22 + p.y * 0.16 + t * 1.42);
    let w2 = cos(p.x * 0.17 - p.y * 0.24 - t * 1.16);
    let w3 = sin(r * 0.54 - t * 1.72 + sin(theta * 10.0));
    let w4 = cos(theta * 36.0 + r * 0.38 + t * 1.95);
    let rad_dir = p / max(r, 1.0);
    let tang_dir = vec2<f32>(-rad_dir.y, rad_dir.x);
    let nx = 0.095 * (w1 * 0.58 + w2 * 0.42) + 0.062 * w3 * rad_dir.x + 0.048 * w4 * tang_dir.x;
    let nz = 0.095 * (w1 * 0.42 - w2 * 0.58) + 0.062 * w3 * rad_dir.y + 0.048 * w4 * tang_dir.y;
    let n_water = normalize(vec3<f32>(nx, 1.0, nz));

    let depth_t = smoothstep(0.4, 11.8, bank_dist);
    let trench_core = smoothstep(6.8, 13.6, bank_dist);
    let shallow_aqua = vec3<f32>(0.035, 0.985, 0.935);
    let mid_turquoise = vec3<f32>(0.014, 0.545, 0.885);
    let deep_sapphire = vec3<f32>(0.002, 0.042, 0.345);
    let shelf_col = mix(shallow_aqua, mid_turquoise, smoothstep(0.0, 0.46, depth_t));
    var water_col = mix(shelf_col, deep_sapphire, smoothstep(0.28, 0.94, depth_t));
    water_col = mix(water_col, vec3<f32>(0.001, 0.024, 0.195), trench_core * 0.46);
    water_col = mix(water_col, vec3<f32>(0.002, 0.035, 0.220), under_bridge * 0.86);

    let caust = caustic_lattice(p * 0.145, t);
    let caust_fine = caustic_lattice(p * 0.26 + vec2<f32>(4.2, -3.1), -t * 0.90);
    let shallow_focus = pow(1.0 - 0.78 * depth_t, 1.25);
    let caust_total = (caust * 1.05 + caust_fine * 0.64) * shallow_focus * (1.0 - 0.85 * under_bridge);
    water_col = water_col + vec3<f32>(0.36, 1.06, 1.04) * caust_total * 0.96;

    let fresnel = pow(1.0 - clamp(dot(n_water, v_dir), 0.0, 1.0), 2.85);
    let sky_reflect = mix(vec3<f32>(0.34, 0.72, 1.04), vec3<f32>(0.84, 0.84, 0.96), 0.24);
    let fresnel_weight = (0.30 - 0.18 * trench_core) * (1.0 - 0.65 * under_bridge);
    water_col = mix(water_col, sky_reflect, fresnel * fresnel_weight);

    let sun_dir = normalize(vec3<f32>(-0.58, 0.72, 0.38));
    let half_v = normalize(sun_dir + v_dir);
    let ndoth = max(dot(n_water, half_v), 0.0);
    let spec_broad = pow(ndoth, 22.0);
    let spec_band = pow(ndoth, 64.0);
    let glint_cell = caustic_lattice(p * 0.29 + vec2<f32>(t * 0.62, -t * 0.48), t * 1.45);
    let glint_spark = pow(ndoth, 11.0) * smoothstep(0.20, 0.56, glint_cell);
    let sun_vis = 1.0 - 0.92 * under_bridge;
    water_col = water_col + vec3<f32>(0.50, 0.88, 1.04) * spec_broad * 0.56 * sun_vis;
    water_col = water_col + vec3<f32>(2.55, 2.22, 1.52) * (spec_band * 2.8 + glint_spark * 2.05) * sun_vis;

    let foam_n = fbm2(vec2<f32>(theta * 32.0 + t * 0.28, r * 0.45 - t * 0.92));
    let scallop = 0.5 + 0.5 * sin(theta * 44.0 + t * 1.45 + foam_n * 3.0);
    let lip_width = 3.65 + 1.35 * foam_n + 0.58 * scallop;
    let bank_foam = (1.0 - smoothstep(lip_width * 0.64, lip_width, bank_dist))
        * (1.0 - 0.24 * under_bridge);
    let lap_wave = 6.1 + 1.10 * sin(t * 1.32 + theta * 9.0 + foam_n * 2.3);
    let lap_ring = (1.0 - smoothstep(0.0, 1.08, abs(bank_dist - lap_wave)))
        * (0.62 + 0.54 * foam_n)
        * (1.0 - 0.50 * under_bridge);
    let pier_rip = (1.0 - smoothstep(0.0, 1.05, abs(pier_dist - (2.9 + 0.78 * sin(t * 1.65 + r * 0.45)))))
        * (1.0 - smoothstep(1.5, 9.6, bank_dist))
        * 0.92;
    let pier_collar = max(
        pier_flank * (0.96 + 0.44 * foam_n),
        max(pier_arch_foot * (0.96 + 0.38 * scallop), pier_rip),
    );
    let foam = clamp(bank_foam * 1.48 + lap_ring * 1.15 + pier_collar * 1.42, 0.0, 1.0);

    let foam_col = vec3<f32>(1.04, 1.06, 1.10);
    let final_col = mix(water_col, foam_col, foam);
    let alpha = clamp(0.92 + 0.08 * foam + 0.05 * fresnel + 0.04 * under_bridge, 0.90, 0.996);
    return vec4<f32>(final_col, alpha);
}
