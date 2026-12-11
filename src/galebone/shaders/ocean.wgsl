import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@group(3) @binding(0) var<uniform> ocean_params: vec4<f32>;
@group(3) @binding(1) var<uniform> wave_params: vec4<f32>;
@group(3) @binding(2) var<uniform> vortex_params: vec4<f32>;
@group(3) @binding(3) var<uniform> fog_params: vec4<f32>;

const SWELL_DIRS = array<vec2<f32>, 5>(
    vec2<f32>(0.951, 0.309),
    vec2<f32>(-0.544, 0.839),
    vec2<f32>(0.899, -0.438),
    vec2<f32>(0.148, 0.989),
    vec2<f32>(-0.970, 0.243),
);
const SWELL_K = array<f32, 5>(0.121, 0.203, 0.370, 0.661, 1.208);
const SWELL_A = array<f32, 5>(0.62, 0.34, 0.18, 0.085, 0.04);
const WAVE_AMP: f32 = 3.6;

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

fn sea_field(
    p: vec2<f32>,
    t: f32,
    wind: f32,
    gust: f32,
    wdir: vec2<f32>,
    dist: f32,
    fw_p: f32,
) -> vec4<f32> {
    let q = p - wdir * t * (0.9 + 2.2 * wind);
    var h = 0.0;
    var gx = 0.0;
    var gz = 0.0;
    let gain = (0.30 + 0.85 * wind) * (1.0 + 0.45 * gust);
    for (var i: i32 = 0; i < 5; i = i + 1) {
        let d = SWELL_DIRS[i];
        let k = SWELL_K[i];
        let a = SWELL_A[i] * gain * WAVE_AMP;
        let atten = 1.0 / (1.0 + dist * k * 0.028);
        let lod = 1.0 - smoothstep(0.32, 1.15, fw_p * k);
        let omega = sqrt(9.81 * k) * (0.55 + 0.75 * wind);
        let ph = dot(d, q) * k - t * omega + f32(i) * 1.7;
        h = h + a * sin(ph) * lod;
        let dc = a * k * cos(ph) * atten * lod;
        gx = gx + dc * d.x;
        gz = gz + dc * d.y;
    }
    let crest = smoothstep(0.26, 0.92, h);
    return vec4<f32>(h, gx, gz, crest);
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = get_world_from_local(vertex_in.instance_index);
    var wp = mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    let t = ocean_params.x;
    let wind = ocean_params.y;
    let gust = ocean_params.z;
    let wdir = normalize(wave_params.xy + vec2<f32>(1e-5, 0.0));
    let q = wp.xz - wdir * t * (0.9 + 2.2 * wind);
    let gain = (0.30 + 0.85 * wind) * (1.0 + 0.45 * gust);
    let dist = length(view.world_position - wp.xyz);
    let vfade = 1.0 - smoothstep(260.0, 920.0, dist);
    var disp_y = 0.0;
    var disp_xz = vec2<f32>(0.0);
    for (var i: i32 = 0; i < 2; i = i + 1) {
        let d = SWELL_DIRS[i];
        let k = SWELL_K[i];
        let a = SWELL_A[i] * gain * WAVE_AMP;
        let atten = 1.0 / (1.0 + dist * k * 0.012);
        let omega = sqrt(9.81 * k) * (0.55 + 0.75 * wind);
        let ph = dot(d, q) * k - t * omega + f32(i) * 1.7;
        disp_y += a * sin(ph) * atten;
        let horiz = (0.48 * a / max(k * 4.0, 1.0)) * cos(ph) * atten;
        disp_xz += d * horiz;
    }
    wp.y += disp_y * vfade;
    wp.x += disp_xz.x * vfade;
    wp.z += disp_xz.y * vfade;
    out.world_position = wp;
    out.position = position_world_to_clip(wp.xyz);
    @if(VERTEX_NORMALS) {
        out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    }
    @if(VERTEX_UVS_A) {
        out.uv = vertex.uv;
    }
    @if(VERTEX_COLORS) {
        out.color = vertex.color;
    }
    return out;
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
    let fw_p = length(fwidth(p));

    let field = sea_field(p, t, wind, gust, wdir, dist, fw_p);
    let h = field.x;
    let gain = (0.30 + 0.85 * wind) * (1.0 + 0.45 * gust);
    let hn = h / max(gain * WAVE_AMP * 1.15, 0.4);
    let crest = pow(smoothstep(0.22, 0.84, hn), 1.35) * (1.0 / (1.0 + dist * 0.005));
    let g = vec2<f32>(field.y, field.z);
    let gl = length(g);
    let gc = g * min(1.0, 0.56 / max(gl, 1e-4));
    let n = normalize(vec3<f32>(-gc.x, 1.0, -gc.y));

    let v = normalize(view.world_position - in.world_position.xyz);
    let facing = max(dot(n, v), 0.0);
    let fresnel = min(0.02 + 0.98 * pow(1.0 - facing, 5.0), 0.62);

    var r = reflect(-v, n);
    r.y = max(r.y, 0.02);
    r = normalize(r);
    let eye_dir = normalize(vortex_params.xyz);
    let eye_amt = max(dot(r, eye_dir), 0.0);

    let cloud = fbm2(r.xz * 2.6 + vec2<f32>(t * 0.03, 0.0));
    var sky_ref = mix(vec3<f32>(0.055, 0.080, 0.140), vec3<f32>(0.030, 0.040, 0.078), cloud * 0.6);
    sky_ref = mix(sky_ref, vec3<f32>(1.05, 0.72, 0.34), pow(eye_amt, 80.0) * 0.22);

    let trough = vec3<f32>(0.007, 0.018, 0.040);
    let teal = vec3<f32>(0.020, 0.155, 0.185);
    let base = mix(trough, teal, clamp(crest * 0.78 + smoothstep(-0.35, 0.65, hn) * 0.26, 0.0, 1.0));

    let sss = vec3<f32>(0.048, 0.31, 0.29) * crest * (1.0 - fresnel);

    let along = dot(p, wdir);
    let across = dot(p, vec2<f32>(-wdir.y, wdir.x));
    let fq = vec2<f32>(along * 0.16, across * 0.85) + vec2<f32>(t * (0.4 + 0.8 * wind), 0.0);
    let streak = fbm2(fq * 1.4);
    let foam = smoothstep(0.46, 0.78, streak) * smoothstep(0.14, 0.62, hn) * (0.55 + 0.55 * gust + 0.35 * wind);
    let spray = pow(smoothstep(0.52, 0.86, fbm2(fq * 3.1 + vec2<f32>(t * 0.7, 2.7))), 2.4) * crest;
    let wind_foam = smoothstep(0.56, 0.86, streak) * 0.24 * (0.35 + 0.65 * wind) * (1.0 - smoothstep(140.0, 520.0, dist));
    let foam_col = vec3<f32>(0.95, 1.02, 1.10);

    let spec = pow(eye_amt, 360.0) * (0.65 + 0.75 * wind);
    let glow = pow(eye_amt, 90.0) * 0.05;

    let glint_shape = 0.35 + 0.65 * fbm2(p * 0.02 + vec2<f32>(t * 0.3, 0.0));
    let broad_flash = flash * 0.20 * glint_shape;
    let sharp_flash = flash * pow(eye_amt, 240.0) * 4.5;

    var col = base * (1.0 - fresnel) + sky_ref * fresnel + sss;
    let far_fade = 1.0 / (1.0 + dist * 0.0028);
    col = col + foam_col * (foam * 1.05 + spray * 0.80 + wind_foam) * far_fade;
    col = col + vec3<f32>(1.5, 0.95, 0.40) * spec + vec3<f32>(0.26, 0.34, 0.48) * glow;
    col = col + vec3<f32>(0.45, 0.42, 0.62) * broad_flash + vec3<f32>(0.75, 0.70, 1.0) * sharp_flash;

    let dir = normalize(in.world_position.xyz - view.world_position);
    let dist_haze = smoothstep(125.0, max(fog_params.w, 600.0), dist);
    let horiz_mist = (1.0 - smoothstep(0.0, 0.095, abs(dir.y))) * smoothstep(110.0, 340.0, dist);
    let haze = clamp(max(dist_haze, horiz_mist * 0.92), 0.0, 1.0);
    col = mix(col, fog_params.xyz * (1.0 + 0.30 * flash), haze);

    col = min(col, vec3<f32>(3.2, 3.4, 3.8));
    return vec4<f32>(col, 1.0);
}