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

struct PlasmaBeamUniform {
    core_color: vec4<f32>,
    sheath_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: PlasmaBeamUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let intensity = mat.params.x;
    let core_power = mat.params.y;
    let halo_power = mat.params.z;
    let time = mat.params.w;

    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let core = pow(ndotv, core_power);
    let halo = pow(ndotv, halo_power);

    let crackle = 0.86
        + 0.10 * sin(in.uv.y * 36.0 - time * 7.5)
        + 0.06 * cos(in.uv.y * 62.0 + time * 11.2);

    let rgb = (mat.core_color.rgb * core + mat.sheath_color.rgb * halo) * crackle * intensity;
    return vec4<f32>(rgb, 0.0);
}
