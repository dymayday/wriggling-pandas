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
        let edge_feather = pow(smoothstep(0.03, 0.68, ndotv), 1.18);
        let core_window = 1.0 - 0.34 * smoothstep(0.70, 1.0, ndotv);
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        var base_col = vec4<f32>(1.0, 1.0, 1.0, 0.24);
        @if(VERTEX_COLORS) {
            base_col = in.color;
        }
        let t = tick * 0.135 + sun_and_bridge.z;
        let az = uv.x * 6.2831853;
        let crackle = fbm2(vec2<f32>(uv.x * 13.0 + sin(uv.y * 6.5 - t), uv.y * 4.8 + t * 1.55));
        let rib_a = pow(0.5 + 0.5 * sin(az * 9.0 + crackle * 3.6 - t * 0.75), 1.9);
        let rib_b = pow(0.5 + 0.5 * cos(az * 17.0 - crackle * 2.8 + t * 1.15), 2.9);
        let v_top = smoothstep(0.68, 0.95, uv.y) * smoothstep(1.0, 0.96, uv.y);
        let v_ground = smoothstep(0.32, 0.02, uv.y);
        let deep_crimson_magenta = vec3<f32>(5.4, 0.04, 0.24);
        let blazing_scarlet = vec3<f32>(9.6, 0.12, 0.28);
        let hot_core_vein = vec3<f32>(11.5, 0.55, 0.75);
        var funnel_col = mix(
            deep_crimson_magenta,
            blazing_scarlet,
            clamp(0.58 * rib_b + 0.36 * rib_a + 0.34 * v_ground, 0.0, 1.0),
        );
        funnel_col = mix(funnel_col, hot_core_vein, pow(rib_b, 3.0) * 0.28);
        let v_gate = smoothstep(0.0, 0.025, uv.y) * smoothstep(1.0, 0.96, uv.y);
        let intensity_band = 0.76 + 0.48 * v_ground + 0.48 * v_top;
        let alpha = clamp(
            base_col.a * edge_feather * core_window * v_gate * intensity_band
                * (0.56 + 0.58 * rib_a + 0.46 * rib_b) * sun_and_bridge.w,
            0.0,
            0.54,
        );
        return vec4<f32>(funnel_col * base_col.rgb, alpha);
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
        let edge_feather = pow(smoothstep(0.02, 0.62, ndotv), 1.12);
        let center_clear = 1.0 - 0.38 * smoothstep(0.68, 1.0, ndotv);
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        let az = uv.x * 6.2831853 + sun_and_bridge.z;
        let ray_broad = pow(0.5 + 0.5 * sin(az * 9.0 + tick * 0.055), 1.65);
        let ray_crisp = pow(0.5 + 0.5 * cos(az * 18.0 - tick * 0.082), 2.75);
        let cascade_wave = 0.78 + 0.22 * fbm2(vec2<f32>(uv.x * 10.0, uv.y * 4.0 + tick * 0.105));
        var base_col = vec4<f32>(1.0, 0.94, 0.76, 0.16);
        @if(VERTEX_COLORS) {
            base_col = in.color;
        }
        let warm_sun_gold = vec3<f32>(4.6, 2.45, 0.12);
        let radiant_white_gold = vec3<f32>(6.8, 3.85, 0.26);
        let ray_tint = mix(
            warm_sun_gold,
            radiant_white_gold,
            clamp(0.55 * ray_crisp + 0.25 * ray_broad, 0.0, 1.0),
        );
        let curtain = (0.44 + 0.56 * ray_broad + 0.50 * ray_crisp) * cascade_wave;
        let glow = ray_tint * base_col.rgb * curtain;
        let alpha = clamp(
            base_col.a * edge_feather * center_clear * (0.48 + 0.48 * ray_broad + 0.38 * ray_crisp)
                * sun_and_bridge.w,
            0.0,
            0.34,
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
    let pier_dist = abs(across_dist - bridge_hw);
    let near_pier = (1.0 - smoothstep(0.4, 7.2, bank_dist)) * (1.0 - smoothstep(0.0, 3.8, pier_dist));
    let pier_collar = (1.0 - smoothstep(0.0, 4.6, bank_dist)) * (1.0 - smoothstep(bridge_hw - 0.6, bridge_hw + 2.8, across_dist));

    let t = tick * 0.048;
    let w1 = sin(p.x * 0.19 + p.y * 0.14 + t * 1.35);
    let w2 = cos(p.x * 0.13 - p.y * 0.21 - t * 1.08);
    let w3 = sin(r * 0.46 - t * 1.65 + sin(theta * 8.0));
    let nx = 0.068 * (w1 * 0.6 + w2 * 0.4) + 0.044 * w3 * (p.x / max(r, 1.0));
    let nz = 0.068 * (w1 * 0.4 - w2 * 0.6) + 0.044 * w3 * (p.y / max(r, 1.0));
    let n_water = normalize(vec3<f32>(nx, 1.0, nz));

    let wall_depth_t = smoothstep(0.0, 6.4, bank_dist);
    let wall_cobalt = vec3<f32>(0.010, 0.205, 0.660);
    let mid_cerulean = vec3<f32>(0.018, 0.565, 0.875);
    let bright_turquoise = vec3<f32>(0.052, 0.835, 0.955);
    var water_col = mix(wall_cobalt, mix(mid_cerulean, bright_turquoise, wall_depth_t), wall_depth_t);
    water_col = mix(water_col, wall_cobalt * 0.58, under_bridge * 0.78);

    let caust = caustic_lattice(p * 0.135, t);
    let caust_fine = caustic_lattice(p * 0.24 + vec2<f32>(4.2, -3.1), -t * 0.85);
    let caust_total = (caust * 0.90 + caust_fine * 0.52) * (0.36 + 0.64 * wall_depth_t) * (1.0 - 0.82 * under_bridge);
    water_col = water_col + vec3<f32>(0.34, 0.94, 1.00) * caust_total * 0.96;

    let fresnel = pow(1.0 - clamp(dot(n_water, v_dir), 0.0, 1.0), 2.35);
    let sky_reflect = vec3<f32>(0.54, 0.88, 1.14);
    water_col = mix(water_col, sky_reflect, fresnel * 0.74 * (1.0 - 0.55 * under_bridge));

    let sun_dir = normalize(vec3<f32>(-0.58, 0.72, 0.38));
    let half_v = normalize(sun_dir + v_dir);
    let spec_broad = pow(max(dot(n_water, half_v), 0.0), 32.0);
    let spec_sparkle = pow(max(dot(n_water, half_v), 0.0), 140.0);
    let sun_vis = 1.0 - 0.90 * under_bridge;
    water_col = water_col + vec3<f32>(0.56, 0.88, 1.00) * spec_broad * 0.54 * sun_vis;
    water_col = water_col + vec3<f32>(1.55, 1.36, 0.96) * spec_sparkle * 3.10 * sun_vis;

    let foam_n = fbm2(vec2<f32>(theta * 28.0, r * 0.44 - t * 0.85));
    let lip_width = 2.15 + 1.45 * foam_n;
    let bank_foam = (1.0 - smoothstep(lip_width * 0.42, lip_width, bank_dist)) * (1.0 - 0.38 * under_bridge);
    let lap_wave = 3.6 + 1.15 * sin(t * 1.25 + theta * 7.0 + foam_n * 2.4);
    let lap_ring = (1.0 - smoothstep(0.0, 0.68, abs(bank_dist - lap_wave))) * 0.78 * foam_n * (1.0 - 0.58 * under_bridge);
    let pier_foam = max(near_pier * smoothstep(0.14, 0.62, foam_n) * 1.15, pier_collar * 0.82 * (1.0 - smoothstep(0.0, 2.2, bank_dist)));
    let foam = clamp(bank_foam * 1.16 + lap_ring + pier_foam, 0.0, 1.0);

    let foam_col = vec3<f32>(0.96, 0.99, 1.02);
    let final_col = mix(water_col, foam_col, foam);
    let alpha = clamp(0.88 + 0.11 * foam + 0.08 * fresnel + 0.05 * under_bridge, 0.86, 0.99);
    return vec4<f32>(final_col, alpha);
}
