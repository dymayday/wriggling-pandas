import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

@group(3) @binding(0) var<uniform> sun_params: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(127.1, 311.7));
    q = q + dot(q, q + 34.23);
    return fract(q.x * q.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm_clouds(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var acc = 0.0;
    var amp = 0.52;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    for (var i: i32 = 0; i < 4; i = i + 1) {
        acc = acc + amp * value_noise(p);
        p = rot * p * 2.04 + vec2<f32>(13.7, 7.3);
        amp = amp * 0.50;
    }
    return acc;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let sun_dir = normalize(sun_params.xyz);
    let h = dir.y;

    let deep_zenith = vec3<f32>(0.007, 0.064, 0.455);
    let rich_cerulean = vec3<f32>(0.018, 0.175, 0.745);
    let sunlit_azure = vec3<f32>(0.072, 0.385, 0.895);
    let horizon_sky = vec3<f32>(0.320, 0.640, 0.955);
    let horizon_apricot = vec3<f32>(1.030, 0.725, 0.405);
    let horizon_peach_rose = vec3<f32>(0.965, 0.695, 0.515);
    let lower_sea_mist = vec3<f32>(0.185, 0.445, 0.875);
    let abyss_cobalt = vec3<f32>(0.024, 0.135, 0.585);

    let t_zenith = smoothstep(-0.155, -0.035, h);
    let t_upper = smoothstep(-0.215, -0.105, h);
    let t_horizon = smoothstep(-0.252, -0.142, h);
    let t_below = smoothstep(-0.48, -0.232, h);

    let sun_horiz = normalize(vec2<f32>(sun_dir.x, sun_dir.z));
    let dir_horiz = vec2<f32>(dir.x, dir.z) / max(length(vec2<f32>(dir.x, dir.z)), 1e-5);
    let center_align = max(dot(dir_horiz, sun_horiz), 0.0);
    let broad_warmth = pow(center_align, 2.2);
    let core_warmth = pow(center_align, 9.0);

    let below_col = mix(abyss_cobalt, lower_sea_mist, t_below);
    let warm_horizon_tint = mix(horizon_peach_rose, horizon_apricot, broad_warmth);
    let horizon_col = mix(horizon_sky, warm_horizon_tint, clamp(0.46 + 0.46 * broad_warmth, 0.0, 0.92));
    let sky_stack = mix(
        sunlit_azure,
        mix(rich_cerulean, deep_zenith, t_zenith),
        t_upper
    );
    let above_col = mix(horizon_col, sky_stack, t_horizon);
    var sky = mix(below_col, above_col, smoothstep(-0.278, -0.198, h));

    let hb = (h + 0.198) / 0.052;
    let horizon_band = exp(-hb * hb);
    sky = sky + vec3<f32>(0.34, 0.19, 0.065) * horizon_band * (0.52 + 0.48 * broad_warmth);

    let raw_cos_sun = dot(dir, sun_dir);
    let cos_sun = max(raw_cos_sun, 0.0);
    let sun_front = step(0.0, raw_cos_sun);
    let sun_delta = dir - sun_dir * dot(dir, sun_dir);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), sun_dir));
    let up = cross(sun_dir, right);
    let sx = dot(sun_delta, right);
    let sy = dot(sun_delta, up);
    let ang_dist = length(vec2<f32>(sx * 0.80, sy));
    let ray_angle = atan2(sy, sx);

    let fan_a = 0.5 + 0.5 * cos(ray_angle * 14.0 - 0.35);
    let fan_b = 0.5 + 0.5 * cos(ray_angle * 8.0 + 1.15);
    let fan_c = 0.5 + 0.5 * cos(ray_angle * 22.0 + 0.55);
    let beam_pattern = pow(fan_a, 2.2) * (0.50 + 0.50 * fan_b) + 0.26 * pow(fan_c, 3.2);
    let upward_fan = smoothstep(-0.08, 0.03, sy);
    let beam_falloff = exp(-ang_dist * 6.4) * smoothstep(0.012, 0.052, ang_dist);
    let crepuscular = beam_pattern * beam_falloff * (0.34 + 0.66 * upward_fan) * sun_front;

    let broad_corona = pow(cos_sun, 46.0);
    let inner_corona = pow(cos_sun, 190.0);
    let solar_core = smoothstep(0.046, 0.010, length(vec2<f32>(sx, sy))) * sun_front;

    sky = sky + vec3<f32>(0.36, 0.23, 0.08) * broad_corona;
    sky = sky + vec3<f32>(0.40, 0.27, 0.09) * crepuscular;
    sky = sky + vec3<f32>(0.44, 0.31, 0.11) * inner_corona;
    sky = sky + vec3<f32>(0.36, 0.27, 0.13) * solar_core;

    let az = atan2(dir.x, -dir.z);
    let sun_left_bias = clamp(0.5 - 0.6 * sin(az), 0.0, 1.0);

    let far_a = 0.5 + 0.5 * cos(az * 5.0 - 0.55);
    let far_b = 0.5 + 0.5 * sin(az * 11.0 + 0.85);
    let far_top = -0.156 + 0.024 * pow(far_a, 1.6) + 0.014 * far_b;
    let far_mask = smoothstep(far_top + 0.014, far_top - 0.016, h) * smoothstep(-0.245, -0.190, h);
    if far_mask > 0.01 {
        let far_crest = smoothstep(far_top - 0.026, far_top + 0.004, h);
        let far_body = mix(vec3<f32>(0.28, 0.45, 0.86), vec3<f32>(0.46, 0.54, 0.88), broad_warmth);
        let far_rim = mix(vec3<f32>(0.88, 0.86, 0.96), vec3<f32>(1.04, 0.82, 0.56), 0.45 + 0.55 * max(broad_warmth, sun_left_bias * 0.6));
        sky = mix(sky, mix(far_body, far_rim, far_crest), far_mask * 0.38);
    }

    let dome_a = 0.5 + 0.5 * cos(az * 7.0 + 0.4);
    let dome_b = 0.5 + 0.5 * sin(az * 13.0 - 1.1);
    let dome_c = 0.5 + 0.5 * cos(az * 21.0 + 2.2);
    let sil_top = -0.180 + 0.026 * pow(dome_a, 1.5) + 0.018 * dome_b + 0.010 * dome_c;
    let sil_mask = smoothstep(sil_top + 0.014, sil_top - 0.014, h) * smoothstep(-0.275, -0.215, h);
    if sil_mask > 0.01 {
        let crest_lit = smoothstep(sil_top - 0.030, sil_top + 0.004, h);
        let sil_shadow = mix(vec3<f32>(0.22, 0.39, 0.82), vec3<f32>(0.38, 0.48, 0.84), broad_warmth);
        let sil_rim = mix(vec3<f32>(0.88, 0.90, 0.99), vec3<f32>(1.06, 0.84, 0.58), 0.50 + 0.50 * broad_warmth);
        let sil_col = mix(sil_shadow, sil_rim, crest_lit);
        sky = mix(sky, sil_col, sil_mask * 0.48);
    }

    let low_a = 0.5 + 0.5 * sin(az * 9.0 + 1.7);
    let low_b = 0.5 + 0.5 * cos(az * 17.0 - 0.6);
    let low_top = -0.208 + 0.020 * pow(low_a, 1.4) + 0.012 * low_b;
    let low_mask = smoothstep(low_top + 0.015, low_top - 0.015, h) * smoothstep(-0.310, -0.240, h);
    if low_mask > 0.01 {
        let low_crest = smoothstep(low_top - 0.028, low_top + 0.004, h);
        let low_col = mix(
            vec3<f32>(0.20, 0.36, 0.80),
            mix(vec3<f32>(0.78, 0.84, 0.98), vec3<f32>(1.00, 0.80, 0.58), 0.42 + 0.45 * broad_warmth),
            low_crest,
        );
        sky = mix(sky, low_col, low_mask * 0.44);
    }

    let cb = (h + 0.202) / 0.064;
    let cloud_band = exp(-cb * cb) * smoothstep(-0.32, -0.222, h);
    if cloud_band > 0.01 {
        let uv = vec2<f32>(az * 4.6, (h + 0.24) * 16.5);
        let n_main = fbm_clouds(uv);
        let n_top = fbm_clouds(uv + vec2<f32>(-0.14, 0.36));
        let wisp = smoothstep(0.47, 0.77, n_main) * cloud_band;
        let lit_edge = clamp((n_top - n_main) * 3.8 + 0.58, 0.0, 1.0);
        let wisp_shadow = vec3<f32>(0.22, 0.40, 0.84);
        let wisp_sun = mix(vec3<f32>(0.86, 0.90, 1.00), vec3<f32>(1.05, 0.84, 0.58), 0.45 + 0.55 * max(core_warmth, broad_warmth * 0.7));
        let wisp_col = mix(wisp_shadow, wisp_sun, lit_edge);
        sky = mix(sky, wisp_col, wisp * 0.46);
    }

    sky = min(sky, vec3<f32>(1.06, 1.00, 0.94));
    return vec4<f32>(sky, 1.0);
}
