import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

@group(3) @binding(0) var<uniform> storm_params: vec4<f32>;
@group(3) @binding(1) var<uniform> vortex_params: vec4<f32>;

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

fn fbm_storm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var acc = 0.0;
    var amp = 0.54;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    for (var i: i32 = 0; i < 5; i = i + 1) {
        acc = acc + amp * value_noise(p);
        p = rot * p * 2.03 + vec2<f32>(12.9, 6.1);
        amp = amp * 0.50;
    }
    return acc;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tick = storm_params.x;
    let wind = storm_params.y;
    let gust = storm_params.z;
    let flash = storm_params.w;
    let eye = normalize(vortex_params.xyz);
    let intensity = clamp(vortex_params.w, 0.0, 1.0);

    let dir = normalize(in.world_position.xyz - view.world_position);
    let h = dir.y;

    let below_storm = vec3<f32>(0.048, 0.058, 0.076);
    let horizon_storm = vec3<f32>(0.068, 0.080, 0.102);
    let mid_storm = vec3<f32>(0.064, 0.075, 0.096);
    let zenith_storm = vec3<f32>(0.046, 0.055, 0.074);

    var sky = mix(below_storm, horizon_storm, smoothstep(-0.24, -0.03, h));
    sky = mix(sky, mid_storm, smoothstep(-0.05, 0.38, h));
    sky = mix(sky, zenith_storm, smoothstep(0.30, 0.88, h));

    let dome_uv = dir.xz / (abs(h) + 0.42);
    let drift = vec2<f32>(wind * 0.045 + gust * 0.02, wind * 0.011) * tick;
    let cl0 = dome_uv * 2.1 + vec2<f32>(0.0, h * 0.85);
    let cl_warp = vec2<f32>(fbm_storm(cl0 * 1.2 + drift * 0.5) - 0.5, fbm_storm(cl0 * 1.2 - drift * 0.4 + vec2<f32>(4.3, 1.9)) - 0.5);
    let cl = cl0 + cl_warp * 0.78;
    let n1 = fbm_storm(cl * 2.6 + drift);
    let n2 = fbm_storm(cl * 6.4 - drift * 1.6 + vec2<f32>(3.7, 8.2));
    let n_up = fbm_storm(cl * 2.6 + drift + vec2<f32>(0.0, 0.14));
    let cloud = 0.38 + 0.62 * smoothstep(-0.10, 0.72, 0.58 * n1 + 0.42 * n2);
    let body = smoothstep(0.24, 0.76, n1);
    let cloud_shadow = vec3<f32>(0.048, 0.056, 0.076);
    let cloud_lit = vec3<f32>(0.135, 0.160, 0.220);
    let edge_lit = clamp((n2 - n1) * 2.2 + smoothstep(-0.12, 0.28, n1 - n_up) * 0.65, 0.0, 1.0);
    let rim = pow(edge_lit, 2.4) * vec3<f32>(0.11, 0.14, 0.20);
    let horiz_fade = smoothstep(0.0, 0.15, h);
    sky = mix(sky, mix(cloud_shadow, cloud_lit, body) + rim, cloud * 0.94 * horiz_fade);

    let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(eye.y) > 0.94);
    let right = normalize(cross(eye, up_ref));
    let up = normalize(cross(right, eye));
    let d = dir - eye * dot(dir, eye);
    let radius = length(d);
    let ang = atan2(dot(d, up), dot(d, right));
    let spin = tick * (0.055 + 0.11 * wind);
    let cone = smoothstep(0.46, 0.92, dot(dir, eye));
    let vortex_mask = cone * (0.38 + 0.62 * intensity);

    let rot_a = -log(max(radius, 0.02)) * 3.1 - spin;
    let rot_m = mat2x2<f32>(cos(rot_a), -sin(rot_a), sin(rot_a), cos(rot_a));
    let p_vortex = rot_m * vec2<f32>(dot(d, right), dot(d, up)) * 1.65;
    let warp = fbm_storm(p_vortex * 1.15 + vec2<f32>(spin * 0.35, -spin * 0.25));
    let warped = p_vortex + (warp - 0.5) * 0.92;
    let band_lo = fbm_storm(warped * 3.4);
    let band_hi = fbm_storm(warped * 6.8 + vec2<f32>(2.1, 5.7));
    let band = 0.68 * band_lo + 0.32 * band_hi;
    let ridged = 1.0 - abs(2.0 * band - 1.0);
    let spiral_wave = 0.5 + 0.5 * sin(ang * 3.0 - log(max(radius, 0.018)) * 6.2 - spin * 1.6 + band * 2.8);
    let wisp = fbm_storm(warped * 9.5 + vec2<f32>(spin * 0.5, 3.1));
    let arm_val = clamp(spiral_wave * 0.48 + ridged * 0.42 + wisp * 0.24 - 0.14, 0.0, 1.0);

    let eye_core = smoothstep(0.068, 0.0, radius) * cone * (0.45 + 0.55 * intensity);
    let eye_white = vec3<f32>(0.90, 1.25, 1.75);
    sky = mix(sky, eye_white, clamp(eye_core * (0.72 + 0.28 * arm_val), 0.0, 1.0));

    let eyewall = smoothstep(0.42, 0.12, radius) * smoothstep(0.038, 0.11, radius);
    sky = mix(sky, vec3<f32>(0.050, 0.062, 0.084), eyewall * (1.0 - arm_val * 0.65) * vortex_mask * 0.36);

    let arm_reach = smoothstep(0.56, 0.02, radius) * smoothstep(0.015, 0.06, radius) * vortex_mask * horiz_fade;
    let spiral_col = mix(vec3<f32>(0.055, 0.068, 0.092), vec3<f32>(0.38, 0.46, 0.60), smoothstep(0.32, 0.82, arm_val));
    sky = mix(sky, spiral_col, arm_reach * 0.72);

    let break_dir = normalize(eye - right * 0.12 - up * 0.14);
    let break_align = max(dot(dir, break_dir), 0.0);
    let break_glow = pow(break_align, 520.0) * (1.0 - cloud * 0.55);
    sky = sky + vec3<f32>(2.40, 1.72, 0.72) * break_glow * (0.60 + 0.40 * intensity);

    let bd = dir - break_dir * dot(dir, break_dir);
    let ray_radius = length(bd);
    let ray_ang = atan2(dot(bd, up), dot(bd, right));
    let ra_vec = vec2<f32>(cos(ray_ang), sin(ray_ang));
    let r1 = fbm_storm(ra_vec * 6.5 + vec2<f32>(ray_radius * 0.9, 1.4));
    let r2 = fbm_storm(ra_vec * 13.5 - vec2<f32>(ray_radius * 1.6, 2.7));
    let rays = pow(clamp(r1 * 0.62 + r2 * 0.52 - 0.14, 0.0, 1.0), 2.8);
    let ray_fall = exp(-ray_radius * 2.5) * smoothstep(0.025, 0.13, ray_radius);
    let down_left = normalize(-up - right * 0.46);
    let down_mask = smoothstep(0.64, 0.94, dot(normalize(bd + vec3<f32>(1e-5)), down_left)) * smoothstep(-0.01, 0.05, h);
    let god_ray = vec3<f32>(2.55, 1.82, 0.74);
    sky = sky + god_ray * rays * ray_fall * down_mask * (0.65 + 0.35 * wind);

    let flash_shape = 0.30 + 0.70 * smoothstep(0.32, 0.88, fbm_storm(cl * 4.6 + vec2<f32>(tick * 0.22, 1.3)));
    sky = sky + vec3<f32>(0.33, 0.29, 0.52) * flash * flash_shape * (0.30 + 0.70 * cloud);

    sky = mix(horizon_storm * (1.0 + 0.30 * flash), sky, smoothstep(-0.02, 0.12, h));

    sky = min(sky, vec3<f32>(2.4, 2.6, 3.0));
    return vec4<f32>(sky, 1.0);
}
