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

    let below_storm = vec3<f32>(0.026, 0.046, 0.066);
    let horizon_storm = vec3<f32>(0.128, 0.208, 0.238);
    let mid_storm = vec3<f32>(0.052, 0.068, 0.126);
    let zenith_storm = vec3<f32>(0.010, 0.014, 0.042);

    var sky = mix(below_storm, horizon_storm, smoothstep(-0.24, -0.03, h));
    sky = mix(sky, mid_storm, smoothstep(-0.05, 0.38, h));
    sky = mix(sky, zenith_storm, smoothstep(0.30, 0.88, h));

    let az = atan2(dir.x, -dir.z);
    let cl = vec2<f32>(az * 2.3, (h + 0.34) * 3.6);
    let drift = vec2<f32>(wind * 0.045 + gust * 0.02, wind * 0.011) * tick;
    let n1 = fbm_storm(cl * 2.6 + drift);
    let n2 = fbm_storm(cl * 6.4 - drift * 1.6 + vec2<f32>(3.7, 8.2));
    let cloud = smoothstep(0.40, 0.76, 0.60 * n1 + 0.40 * n2);
    let cloud_shadow = vec3<f32>(0.028, 0.038, 0.072);
    let cloud_lit = vec3<f32>(0.150, 0.180, 0.255);
    let edge_lit = clamp((n2 - n1) * 2.4 + 0.46, 0.0, 1.0);
    sky = mix(sky, mix(cloud_shadow, cloud_lit, edge_lit), cloud * 0.86);

    let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(eye.y) > 0.94);
    let right = normalize(cross(up_ref, eye));
    let up = normalize(cross(eye, right));
    let d = dir - eye * dot(dir, eye);
    let radius = length(d);
    let ang = atan2(dot(d, up), dot(d, right));
    let spin = tick * (0.055 + 0.11 * wind);
    let spiral = ang + log(max(radius, 0.02)) * 4.8 + spin;
    let band = fbm_storm(vec2<f32>(spiral * 1.7, radius * 7.5 - tick * 0.04));
    let vortex_mask = smoothstep(0.82, 0.96, dot(dir, eye)) * intensity;

    let eye_core = smoothstep(0.155, 0.035, radius) * vortex_mask;
    let eyewall = smoothstep(0.42, 0.17, radius) * smoothstep(0.06, 0.16, radius);
    let wall_dark = eyewall * (0.45 + 0.55 * band) * vortex_mask;
    sky = mix(sky, cloud_shadow * 0.62, wall_dark * 0.85);

    let eye_white = vec3<f32>(0.88, 1.06, 1.32);
    sky = mix(sky, eye_white, eye_core * (0.62 + 0.30 * band));

    let arms = smoothstep(0.58, 0.92, band) * smoothstep(0.52, 0.16, radius) * vortex_mask;
    sky = sky + vec3<f32>(0.09, 0.12, 0.17) * arms;

    let break_dir = normalize(eye - up * 0.62);
    let bd = dir - break_dir * dot(dir, break_dir);
    let ray_radius = length(bd);
    let ray_ang = atan2(dot(bd, up), dot(bd, right));
    let fan_a = 0.5 + 0.5 * cos(ray_ang * 9.0 + 0.55);
    let fan_b = 0.5 + 0.5 * cos(ray_ang * 17.0 - 0.95);
    let fan_c = 0.5 + 0.5 * cos(ray_ang * 27.0 + 2.1);
    let rays = pow(fan_a, 2.3) * (0.42 + 0.58 * fan_b) + 0.30 * pow(fan_c, 3.4);
    let ray_fall = exp(-ray_radius * 3.4) * smoothstep(0.04, 0.20, ray_radius);
    let below_break = smoothstep(0.16, -0.10, dot(dir, up));
    let god_ray = vec3<f32>(1.15, 0.78, 0.32);
    sky = sky + god_ray * rays * ray_fall * below_break * (0.5 + 0.5 * wind);

    let flash_shape = 0.30 + 0.70 * smoothstep(0.32, 0.88, fbm_storm(cl * 4.6 + vec2<f32>(tick * 0.22, 1.3)));
    sky = sky + vec3<f32>(0.33, 0.29, 0.52) * flash * flash_shape * (0.30 + 0.70 * cloud);

    sky = min(sky, vec3<f32>(2.4, 2.6, 3.0));
    return vec4<f32>(sky, 1.0);
}