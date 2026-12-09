struct ViewUniform {
    clip_from_world: mat4x4<f32>,
    unjittered_clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    world_from_view: mat4x4<f32>,
    view_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    view_from_clip: mat4x4<f32>,
    world_position: vec3<f32>,
    exposure: f32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct SmokePuffUniform {
    smoke_color: vec4<f32>,
    ember_tint: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: SmokePuffUniform;

fn hash31(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let d = dot(q, q.yzx + vec3<f32>(33.33));
    return fract((q.x + q.y) * q.z + d);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec3<f32>(3.0) - 2.0 * f);

    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);

    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm_smoke(p: vec3<f32>) -> f32 {
    var acc = 0.0;
    var amp = 0.56;
    var pos = p;
    for (var i = 0; i < 3; i = i + 1) {
        acc += amp * value_noise_3d(pos);
        pos = pos * 2.07 + vec3<f32>(13.7, -7.3, 19.1);
        amp *= 0.48;
    }
    return clamp(acc / 0.96, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let opacity = mat.params.x;
    let noise_scale = mat.params.y;
    let edge_power = mat.params.z;
    let ember_glow = mat.params.w;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let radial = pow(ndotv, edge_power);

    let billow = fbm_smoke(in.world_position.xyz * noise_scale);
    let noise_mod = mix(0.55, 1.25, billow);
    let wisp = smoothstep(0.05, 0.34, radial * noise_mod);
    let alpha = clamp(radial * noise_mod * wisp * opacity, 0.0, 0.92);

    let under_lit = pow(clamp(-n.y * 0.58 + 0.42, 0.0, 1.0), 1.45);
    let core_heat = pow(ndotv, 1.35) * (0.35 + 0.65 * billow);
    let soot = mat.smoke_color.rgb * (0.55 + 0.55 * (1.0 - billow));
    let ember = mat.ember_tint.rgb * (under_lit * 0.68 + core_heat * 0.32) * ember_glow;

    let rgb = soot + ember;
    return vec4<f32>(rgb, alpha);
}
