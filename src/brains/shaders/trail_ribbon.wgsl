struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct TrailRibbonUniform {
    head_color: vec4<f32>,
    tail_color: vec4<f32>,
    params: vec4<f32>,
};

@group(3) @binding(0) var<uniform> mat: TrailRibbonUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let intensity = mat.params.x;
    let core_power = mat.params.y;
    let halo_power = mat.params.z;
    let head_fade = mat.params.w;

    let u = clamp(in.uv.x, 0.0, 1.0);
    let v = clamp(in.uv.y, 0.0, 1.0);

    let across = clamp(sin(v * 3.14159265), 0.0, 1.0);
    let profile = pow(across, core_power) * 1.15 + pow(across, halo_power) * 0.48;
    let axial = smoothstep(0.0, max(head_fade, 0.001), u) * pow(1.0 - u, 1.85);

    let base_rgb = mix(mat.head_color.rgb, mat.tail_color.rgb, smoothstep(0.0, 0.85, u));
    let rgb = base_rgb * profile * axial * intensity;
    return vec4<f32>(rgb, 0.0);
}
