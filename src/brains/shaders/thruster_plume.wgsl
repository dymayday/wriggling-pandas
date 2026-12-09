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

struct ThrusterPlumeUniform {
    core_color: vec4<f32>,
    mid_color: vec4<f32>,
    tail_color: vec4<f32>,
    params: vec4<f32>,
    flow: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: ThrusterPlumeUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let intensity = mat.params.x;
    let edge_power = mat.params.y;
    let core_end = mat.params.z;
    let cyan_end = mat.params.w;

    let time = mat.flow.x;
    let wisp_strength = mat.flow.y;

    let t = clamp(in.uv.y, 0.0, 1.0);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let edge_soft = pow(ndotv, edge_power);

    let to_mid = smoothstep(0.03, core_end, t);
    let to_tail = smoothstep(core_end, cyan_end, t);
    let base_rgb = mix(mix(mat.core_color.rgb, mat.mid_color.rgb, to_mid), mat.tail_color.rgb, to_tail);

    let root_in = smoothstep(0.0, 0.10, t);
    let axial_taper = pow(1.0 - t, 2.3) * exp(-1.55 * t);

    let angle = in.uv.x * 6.2831853;
    let scroll = time * 2.6;
    let w1 = sin(angle * 3.0 - t * 12.0 + scroll) * cos(angle * 2.0 + t * 8.0 - scroll * 0.72);
    let w2 = sin(angle * 5.0 + t * 21.0 - scroll * 1.48) * 0.55;
    let w3 = cos(angle * 7.0 - t * 31.0 + scroll * 2.15) * 0.30;
    let turb = clamp(0.62 + 0.30 * w1 + 0.16 * w2 + 0.10 * w3, 0.22, 1.24);
    let shock = 0.90 + 0.14 * sin(t * 26.0 - scroll * 1.4) * (1.0 - t);
    let wisp = mix(1.0, turb, wisp_strength * smoothstep(0.06, 0.34, t)) * shock;

    let rgb = base_rgb * root_in * axial_taper * edge_soft * wisp * intensity;
    return vec4<f32>(rgb, 0.0);
}
