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
        let sky_mist = vec3<f32>(0.52, 0.78, 0.99);
        let sunlit_spray = vec3<f32>(1.03, 1.06, 1.10);
        let mist_col = mix(sky_mist, sunlit_spray, clamp(0.35 * sun_lift + 0.65 * vapor, 0.0, 1.0));
        let alpha = clamp(
            sil_feather * u_fade * (0.35 + 0.65 * v_fade) * (0.28 + 0.72 * vapor) * sun_and_bridge.w,
            0.0,
            0.32,
        );
        return vec4<f32>(mist_col, alpha);
    }

    if mode >= 1.5 {
        let n = normalize(in.world_normal);
        let ndotv = abs(dot(n, v_dir));
        let edge_feather = pow(smoothstep(0.02, 0.72, ndotv), 1.15);
        let az = atan2(n.z, n.x);
        let flute = 0.88 + 0.12 * sin(az * 8.0 + tick * 0.075);
        var base_col = vec4<f32>(1.0, 0.94, 0.76, 0.13);
        @if(VERTEX_COLORS) {
            base_col = in.color;
        }
        let glow = vec3<f32>(3.95, 2.88, 0.68) * base_col.rgb * flute;
        let alpha = clamp(base_col.a * edge_feather * sun_and_bridge.w, 0.0, 0.40);
        return vec4<f32>(glow, alpha);
    }

    if mode >= 0.5 {
        var uv = vec2<f32>(0.5, 0.5);
        @if(VERTEX_UVS_A) {
            uv = in.uv;
        }
        let t = tick * 0.062 + sun_and_bridge.z;
        let s1 = fbm2(vec2<f32>(uv.x * 8.0, uv.y * 3.2 - t * 1.45));
        let s2 = fbm2(vec2<f32>(uv.x * 15.5 + 4.1, uv.y * 5.4 - t * 2.15));
        let rib = 0.5 + 0.5 * sin(uv.x * 26.0 + s1 * 3.5);

        let edge_dist = min(uv.x, 1.0 - uv.x);
        let edge_alpha = smoothstep(0.0, 0.17, edge_dist);
        let edge_froth = (1.0 - smoothstep(0.04, 0.25, edge_dist)) * 0.56;
        let lip_foam = smoothstep(0.28, 0.0, uv.y);
        let lower_spray = smoothstep(0.46, 0.92, uv.y) * 0.62;
        let streak_foam = smoothstep(0.42, 0.74, 0.56 * s1 + 0.32 * s2 + 0.12 * rib);
        let foam = clamp(lip_foam * 0.95 + streak_foam * 0.84 + edge_froth + lower_spray, 0.0, 1.0);

        let top_aqua = vec3<f32>(0.055, 0.685, 0.875);
        let deep_cerulean = vec3<f32>(0.115, 0.505, 0.885);
        let water_core = mix(top_aqua, deep_cerulean, smoothstep(0.14, 0.86, uv.y));
        let foam_white = vec3<f32>(0.98, 1.01, 1.05);
        let col = mix(water_core, foam_white, foam);

        let spray_breakup = mix(1.0, 0.35 + 0.65 * s2, smoothstep(0.55, 0.98, uv.y));
        let bottom_fade = smoothstep(1.0, 0.50, uv.y) * spray_breakup;
        let alpha = clamp(edge_alpha * bottom_fade * sun_and_bridge.w * (0.64 + 0.34 * foam), 0.0, 0.96);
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
    let near_pier = (1.0 - smoothstep(0.6, 5.8, bank_dist)) * (1.0 - smoothstep(0.0, 3.2, pier_dist));

    let t = tick * 0.048;
    let w1 = sin(p.x * 0.19 + p.y * 0.14 + t * 1.35);
    let w2 = cos(p.x * 0.13 - p.y * 0.21 - t * 1.08);
    let w3 = sin(r * 0.46 - t * 1.65 + sin(theta * 8.0));
    let nx = 0.062 * (w1 * 0.6 + w2 * 0.4) + 0.040 * w3 * (p.x / max(r, 1.0));
    let nz = 0.062 * (w1 * 0.4 - w2 * 0.6) + 0.040 * w3 * (p.y / max(r, 1.0));
    let n_water = normalize(vec3<f32>(nx, 1.0, nz));

    let wall_depth_t = smoothstep(0.0, 6.2, bank_dist);
    let wall_cobalt = vec3<f32>(0.012, 0.235, 0.640);
    let mid_cerulean = vec3<f32>(0.024, 0.560, 0.855);
    let bright_turquoise = vec3<f32>(0.058, 0.810, 0.935);
    var water_col = mix(wall_cobalt, mix(mid_cerulean, bright_turquoise, wall_depth_t), wall_depth_t);
    water_col = mix(water_col, wall_cobalt * 0.64, under_bridge * 0.74);

    let caust = caustic_lattice(p * 0.135, t);
    let caust_fine = caustic_lattice(p * 0.24 + vec2<f32>(4.2, -3.1), -t * 0.85);
    let caust_total = (caust * 0.86 + caust_fine * 0.48) * (0.38 + 0.62 * wall_depth_t) * (1.0 - 0.80 * under_bridge);
    water_col = water_col + vec3<f32>(0.36, 0.92, 0.98) * caust_total * 0.92;

    let fresnel = pow(1.0 - clamp(dot(n_water, v_dir), 0.0, 1.0), 2.65);
    let sky_reflect = vec3<f32>(0.48, 0.83, 1.06);
    water_col = mix(water_col, sky_reflect, fresnel * 0.66 * (1.0 - 0.55 * under_bridge));

    let sun_dir = normalize(vec3<f32>(-0.58, 0.72, 0.38));
    let half_v = normalize(sun_dir + v_dir);
    let spec_broad = pow(max(dot(n_water, half_v), 0.0), 28.0);
    let spec_sparkle = pow(max(dot(n_water, half_v), 0.0), 125.0);
    let sun_vis = 1.0 - 0.90 * under_bridge;
    water_col = water_col + vec3<f32>(0.52, 0.84, 0.96) * spec_broad * 0.46 * sun_vis;
    water_col = water_col + vec3<f32>(1.28, 1.14, 0.88) * spec_sparkle * 2.45 * sun_vis;

    let foam_n = fbm2(vec2<f32>(theta * 26.0, r * 0.42 - t * 0.85));
    let lip_width = 1.85 + 1.38 * foam_n;
    let bank_foam = (1.0 - smoothstep(lip_width * 0.36, lip_width, bank_dist)) * (1.0 - 0.42 * under_bridge);
    let lap_wave = 3.2 + 1.18 * sin(t * 1.25 + theta * 7.0 + foam_n * 2.4);
    let lap_ring = (1.0 - smoothstep(0.0, 0.62, abs(bank_dist - lap_wave))) * 0.72 * foam_n * (1.0 - 0.60 * under_bridge);
    let pier_foam = near_pier * smoothstep(0.18, 0.68, foam_n) * 1.0;
    let foam = clamp(bank_foam * 1.08 + lap_ring + pier_foam, 0.0, 1.0);

    let foam_col = vec3<f32>(0.98, 1.01, 1.05);
    let final_col = mix(water_col, foam_col, foam);
    let alpha = clamp(0.86 + 0.13 * foam + 0.08 * fresnel + 0.06 * under_bridge, 0.84, 0.99);
    return vec4<f32>(final_col, alpha);
}
