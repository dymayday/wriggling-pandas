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

    let deep_zenith = vec3<f32>(0.018, 0.135, 0.640);
    let rich_cerulean = vec3<f32>(0.036, 0.235, 0.790);
    let sunlit_azure = vec3<f32>(0.095, 0.415, 0.910);
    let horizon_sky = vec3<f32>(0.320, 0.650, 0.965);
    let horizon_peach = vec3<f32>(0.920, 0.790, 0.580);
    let lower_sea_mist = vec3<f32>(0.195, 0.485, 0.895);
    let abyss_cobalt = vec3<f32>(0.055, 0.225, 0.680);

    let t_zenith = smoothstep(-0.13, 0.04, h);
    let t_upper = smoothstep(-0.19, -0.09, h);
    let t_horizon = smoothstep(-0.235, -0.155, h);
    let t_below = smoothstep(-0.48, -0.225, h);

    let sun_horiz = normalize(vec2<f32>(sun_dir.x, sun_dir.z));
    let dir_horiz = normalize(vec2<f32>(dir.x, dir.z));
    let center_align = max(dot(dir_horiz, sun_horiz), 0.0);
    let center_warmth = pow(center_align, 14.0);

    let below_col = mix(abyss_cobalt, lower_sea_mist, t_below);
    let horizon_col = mix(horizon_sky, horizon_peach, 0.62 * center_warmth);
    let sky_stack = mix(
        sunlit_azure,
        mix(rich_cerulean, deep_zenith, t_zenith),
        t_upper
    );
    let above_col = mix(horizon_col, sky_stack, t_horizon);
    var sky = mix(below_col, above_col, smoothstep(-0.26, -0.195, h));

    let horizon_rim = exp(-pow((h + 0.215) / 0.036, 2.0));
    sky = sky + vec3<f32>(0.18, 0.16, 0.10) * horizon_rim * (0.25 + 0.75 * center_warmth);

    let cos_sun = max(dot(dir, sun_dir), 0.0);
    let sun_delta = dir - sun_dir * dot(dir, sun_dir);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), sun_dir));
    let up = cross(sun_dir, right);
    let sx = dot(sun_delta, right);
    let sy = dot(sun_delta, up);
    let ang_dist = length(vec2<f32>(sx * 0.82, sy));
    let ray_angle = atan2(sy, sx);

    let fan_a = 0.5 + 0.5 * cos(ray_angle * 14.0 - 0.35);
    let fan_b = 0.5 + 0.5 * cos(ray_angle * 8.0 + 1.15);
    let fan_c = 0.5 + 0.5 * cos(ray_angle * 22.0 + 0.55);
    let beam_pattern = pow(fan_a, 2.1) * (0.50 + 0.50 * fan_b) + 0.28 * pow(fan_c, 3.2);
    let upward_fan = smoothstep(-0.10, 0.02, sy);
    let beam_falloff = exp(-ang_dist * 6.4) * smoothstep(0.012, 0.055, ang_dist);
    let crepuscular = beam_pattern * beam_falloff * (0.35 + 0.65 * upward_fan) * step(0.0, cos_sun);

    let broad_corona = pow(cos_sun, 52.0);
    let inner_corona = pow(cos_sun, 210.0);
    let solar_core = smoothstep(0.048, 0.010, length(vec2<f32>(sx, sy)));

    sky = sky + vec3<f32>(0.30, 0.21, 0.08) * broad_corona;
    sky = sky + vec3<f32>(0.34, 0.25, 0.10) * crepuscular;
    sky = sky + vec3<f32>(0.38, 0.28, 0.12) * inner_corona;
    sky = sky + vec3<f32>(0.30, 0.24, 0.14) * solar_core;

    let cloud_band = exp(-pow((h + 0.185) / 0.068, 2.0)) * smoothstep(-0.30, -0.21, h);
    if cloud_band > 0.01 {
        let uv = vec2<f32>(atan2(dir.x, -dir.z) * 4.4, (h + 0.22) * 18.0);
        let n_main = fbm_clouds(uv);
        let n_top = fbm_clouds(uv + vec2<f32>(0.0, 0.34));
        let wisp = smoothstep(0.54, 0.80, n_main) * cloud_band;
        let lit_edge = clamp((n_top - n_main) * 3.4 + 0.58, 0.0, 1.0);
        let wisp_shadow = vec3<f32>(0.24, 0.50, 0.88);
        let wisp_sun = mix(vec3<f32>(0.94, 0.96, 1.0), vec3<f32>(1.0, 0.92, 0.76), center_warmth);
        let wisp_col = mix(wisp_shadow, wisp_sun, lit_edge);
        sky = mix(sky, wisp_col, wisp * 0.42);
    }

    sky = min(sky, vec3<f32>(1.08, 1.03, 0.95));
    return vec4<f32>(sky, 1.0);
}
