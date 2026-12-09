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

    let t = clamp(in.uv.y, 0.0, 1.0);
    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let edge_soft = pow(ndotv, edge_power);

    let to_mid = smoothstep(0.04, core_end, t);
    let to_tail = smoothstep(core_end, cyan_end, t);
    let base_rgb = mix(mix(mat.core_color.rgb, mat.mid_color.rgb, to_mid), mat.tail_color.rgb, to_tail);

    let root_hot = 1.0 + 1.25 * pow(1.0 - smoothstep(0.0, core_end, t), 1.6);
    let mid_body = 1.0 - smoothstep(0.14, 0.96, t);
    let tip_feather = 1.0 - smoothstep(cyan_end, 1.0, t);
    let axial = mid_body * mid_body * (0.28 + 0.72 * tip_feather);

    let shimmer = 0.90 + 0.10 * sin(in.uv.x * 18.849556 + t * 14.0);
    let rgb = base_rgb * root_hot * axial * edge_soft * shimmer * intensity;
    return vec4<f32>(rgb, 0.0);
}
