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

    let below_storm = vec3<f32>(0.018, 0.030, 0.058);
    let horizon_storm = vec3<f32>(0.028, 0.046, 0.088);
    let mid_storm = vec3<f32>(0.026, 0.040, 0.082);
    let zenith_storm = vec3<f32>(0.010, 0.016, 0.038);

    var sky = mix(below_storm, horizon_storm, smoothstep(-0.24, -0.03, h));
    sky = mix(sky, mid_storm, smoothstep(-0.05, 0.38, h));
    sky = mix(sky, zenith_storm, smoothstep(0.30, 0.88, h));

    let dome_uv = dir.xz / (abs(h) + 0.42);
    let cl = dome_uv * 2.1 + vec2<f32>(0.0, h * 0.9);
    let drift = vec2<f32>(wind * 0.045 + gust * 0.02, wind * 0.011) * tick;
    let n1 = fbm_storm(cl * 2.6 + drift);
    let n2 = fbm_storm(cl * 6.4 - drift * 1.6 + vec2<f32>(3.7, 8.2));
    let n_up = fbm_storm(cl * 2.6 + drift + vec2<f32>(0.0, 0.14));
    let cloud = smoothstep(0.34, 0.78, 0.62 * n1 + 0.38 * n2);
    let cloud_shadow = vec3<f32>(0.014, 0.022, 0.048);
    let cloud_lit = vec3<f32>(0.20, 0.25, 0.35);
    let edge_lit = clamp((n2 - n1) * 2.2 + smoothstep(-0.12, 0.28, n1 - n_up) * 0.65, 0.0, 1.0);
    sky = mix(sky, mix(cloud_shadow, cloud_lit, edge_lit), cloud * 0.86);

    let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(eye.y) > 0.94);
    let right = normalize(cross(up_ref, eye));
    let up = normalize(cross(eye, right));
    let d = dir - eye * dot(dir, eye);
    let radius = length(d);
    let ang = atan2(dot(d, up), dot(d, right));
    let spin = tick * (0.055 + 0.11 * wind);
    let cone = smoothstep(0.76, 0.94, dot(dir, eye));
    let vortex_mask = cone * intensity;

    let rot_a = log(max(radius, 0.025)) * 2.8 + spin;
    let rot_m = mat2x2<f32>(cos(rot_a), -sin(rot_a), sin(rot_a), cos(rot_a));
    let p_vortex = rot_m * vec2<f32>(dot(d, right), dot(d, up)) * 1.45;
    let warp = fbm_storm(p_vortex * 1.1 + vec2<f32>(spin * 0.35, -spin * 0.22));
    let warped = p_vortex + (warp - 0.5) * 0.95;
    let band = fbm_storm(warped * 2.4);
    let ridged = 1.0 - abs(2.0 * band - 1.0);
    let spiral_wave = 0.5 + 0.5 * sin(ang * 3.0 + log(max(radius, 0.02)) * 5.6 + spin * 1.5 + band * 2.4);
    let arm_val = clamp(spiral_wave * 0.55 + ridged * 0.55 - 0.12, 0.0, 1.0);

    let eye_core = smoothstep(0.068, 0.012, radius) * cone * (0.35 + 0.65 * intensity);
    let eye_white = vec3<f32>(0.80, 1.08, 1.55);
    sky = mix(sky, eye_white, clamp(eye_core * (0.90 + 0.30 * band), 0.0, 1.0));

    let eyewall = smoothstep(0.46, 0.15, radius) * smoothstep(0.05, 0.14, radius);
    sky = mix(sky, vec3<f32>(0.012, 0.018, 0.040), eyewall * (1.0 - arm_val * 0.68) * vortex_mask * 0.76);

    let arms = smoothstep(0.38, 0.86, arm_val) * smoothstep(0.58, 0.09, radius) * vortex_mask;
    sky = sky + vec3<f32>(0.24, 0.31, 0.44) * arms;

    let break_dir = normalize(vec3<f32>(eye.x - 0.10, max(eye.y - 0.14, 0.09), eye.z));
    let break_glow = pow(max(dot(dir, break_dir), 0.0), 110.0);
    sky = sky + vec3<f32>(1.05, 0.56, 0.12) * break_glow * (0.50 + 0.50 * intensity);

    let bd = dir - break_dir * dot(dir, break_dir);
    let ray_radius = length(bd);
    let ray_ang = atan2(dot(bd, up), dot(bd, right));
    let fan_a = 0.5 + 0.5 * cos(ray_ang * 9.0 + 0.55);
    let fan_b = 0.5 + 0.5 * cos(ray_ang * 17.0 - 0.95);
    let fan_c = 0.5 + 0.5 * cos(ray_ang * 27.0 + 2.1);
    let rays = pow(max(fan_a * fan_b, 0.0), 3.6) + 0.35 * pow(fan_c, 4.2);
    let ray_fall = exp(-ray_radius * 4.6) * smoothstep(0.025, 0.14, ray_radius);
    let down_left = normalize(-up - right * 0.42);
    let down_mask = smoothstep(-0.02, 0.35, dot(normalize(bd + vec3<f32>(1e-5)), down_left)) * smoothstep(-0.01, 0.05, h);
    let ray_noise = 0.35 + 0.65 * fbm_storm(dome_uv * 3.2 + vec2<f32>(tick * 0.03, 1.7));
    let god_ray = vec3<f32>(1.40, 0.90, 0.34);
    sky = sky + god_ray * rays * ray_fall * down_mask * ray_noise * (0.50 + 0.50 * wind);

    let flash_shape = 0.30 + 0.70 * smoothstep(0.32, 0.88, fbm_storm(cl * 4.6 + vec2<f32>(tick * 0.22, 1.3)));
    sky = sky + vec3<f32>(0.33, 0.29, 0.52) * flash * flash_shape * (0.30 + 0.70 * cloud);

    sky = min(sky, vec3<f32>(2.4, 2.6, 3.0));
    return vec4<f32>(sky, 1.0);
}