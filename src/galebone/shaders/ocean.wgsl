import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

@group(3) @binding(0) var<uniform> ocean_params: vec4<f32>;
@group(3) @binding(1) var<uniform> wave_params: vec4<f32>;

const SWELL_DIRS = array<vec2<f32>, 5>(
    vec2<f32>(0.951, 0.309),
    vec2<f32>(-0.544, 0.839),
    vec2<f32>(0.899, -0.438),
    vec2<f32>(0.148, 0.989),
    vec2<f32>(-0.970, 0.243),
);
const SWELL_K = array<f32, 5>(0.121, 0.203, 0.370, 0.661, 1.208);
const SWELL_A = array<f32, 5>(0.62, 0.34, 0.18, 0.085, 0.04);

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

fn fbm2(p: vec2<f32>) -> f32 {
    var acc = 0.0;
    var amp = 0.55;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    var q = p;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        acc = acc + amp * value_noise(q);
        q = rot * q * 2.07 + vec2<f32>(9.2, 4.7);
        amp = amp * 0.5;
    }
    return acc;
}

fn sea_field(p: vec2<f32>, t: f32, wind: f32, gust: f32, wdir: vec2<f32>, dist: f32) -> vec4<f32> {
    let q = p - wdir * t * (0.9 + 2.2 * wind);
    var h = 0.0;
    var gx = 0.0;
    var gz = 0.0;
    let gain = (0.30 + 0.85 * wind) * (1.0 + 0.45 * gust);
    for (var i: i32 = 0; i < 5; i = i + 1) {
        let d = SWELL_DIRS[i];
        let k = SWELL_K[i];
        let a = SWELL_A[i] * gain;
        let atten = 1.0 / (1.0 + dist * k * 0.028);
        let omega = sqrt(9.81 * k) * (0.55 + 0.75 * wind);
        let ph = dot(d, q) * k - t * omega + f32(i) * 1.7;
        h = h + a * sin(ph);
        let dc = a * k * cos(ph) * atten;
        gx = gx + dc * d.x;
        gz = gz + dc * d.y;
    }
    let crest = smoothstep(0.26, 0.92, h);
    return vec4<f32>(h, gx, gz, crest);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = ocean_params.x;
    let wind = ocean_params.y;
    let gust = ocean_params.z;
    let flash = ocean_params.w;
    let wdir = normalize(wave_params.xy + vec2<f32>(1e-5, 0.0));
    let p = in.world_position.xz;
    let dist = length(in.world_position.xyz - view.world_position);

    let field = sea_field(p, t, wind, gust, wdir, dist);
    let h = field.x;
    let n = normalize(vec3<f32>(-field.y, 1.0, -field.z));
    let crest = field.w;

    let v = normalize(view.world_position - in.world_position.xyz);
    let facing = max(dot(n, v), 0.0);
    let fresnel = min(0.02 + 0.98 * pow(1.0 - facing, 5.0), 0.62);

    let r = reflect(-v, n);
    let eye_dir = normalize(vec3<f32>(0.45, 0.21, -0.87));
    let eye_amt = max(dot(r, eye_dir), 0.0);

    let cloud = fbm2(r.xz * 2.6 + vec2<f32>(t * 0.03, 0.0));
    var sky_ref = mix(vec3<f32>(0.055, 0.080, 0.140), vec3<f32>(0.030, 0.040, 0.078), cloud * 0.6);
    sky_ref = mix(sky_ref, vec3<f32>(1.05, 0.72, 0.34), pow(eye_amt, 36.0) * 0.32);

    let trough = vec3<f32>(0.012, 0.032, 0.068);
    let teal = vec3<f32>(0.024, 0.155, 0.185);
    let base = mix(trough, teal, clamp(crest * 0.85 + smoothstep(-0.5, 0.7, h) * 0.2, 0.0, 1.0));

    let sss = vec3<f32>(0.04, 0.34, 0.32) * crest * (1.0 - fresnel);

    let along = dot(p, wdir);
    let across = dot(p, vec2<f32>(-wdir.y, wdir.x));
    let fq = vec2<f32>(along * 0.16, across * 0.85) + vec2<f32>(t * (0.4 + 0.8 * wind), 0.0);
    let streak = fbm2(fq * 1.4);
    let foam = smoothstep(0.56, 0.80, streak) * crest * (0.40 + 0.55 * gust + 0.30 * wind);
    let spray = pow(smoothstep(0.60, 0.90, fbm2(fq * 3.3 + vec2<f32>(t * 0.7, 2.7))), 3.0) * crest;
    let foam_col = vec3<f32>(0.95, 1.02, 1.10);

    let spec = pow(eye_amt, 180.0) * (0.45 + 0.75 * wind);
    let glow = pow(eye_amt, 42.0) * 0.12;

    let glint_shape = 0.35 + 0.65 * fbm2(p * 0.02 + vec2<f32>(t * 0.3, 0.0));
    let broad_flash = flash * 0.20 * glint_shape;
    let sharp_flash = flash * pow(eye_amt, 240.0) * 4.5;

    var col = base * (1.0 - fresnel) + sky_ref * fresnel + sss;
    col = col + foam_col * (foam * 1.15 + spray * 0.9);
    col = col + vec3<f32>(1.5, 0.95, 0.40) * spec + vec3<f32>(0.50, 0.32, 0.12) * glow;
    col = col + vec3<f32>(0.45, 0.42, 0.62) * broad_flash + vec3<f32>(0.75, 0.70, 1.0) * sharp_flash;

    let dir = normalize(in.world_position.xyz - view.world_position);
    let haze = clamp(smoothstep(220.0, 1350.0, dist) * 0.85 + (1.0 - smoothstep(0.02, 0.16, abs(dir.y))) * 0.35, 0.0, 1.0);
    col = mix(col, vec3<f32>(0.085, 0.110, 0.175) * (0.8 + 0.5 * flash), haze * 0.75);

    col = min(col, vec3<f32>(3.2, 3.4, 3.8));
    return vec4<f32>(col, 1.0);
}
