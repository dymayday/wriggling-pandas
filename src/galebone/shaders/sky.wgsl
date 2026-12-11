import bevy_pbr::render::forward_io::VertexOutput;

@group(3) @binding(0) var<uniform> storm_params: vec4<f32>;
@group(3) @binding(1) var<uniform> vortex_params: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = clamp(in.world_position.y * 0.0005 + 0.5, 0.0, 1.0);
    let col = mix(vec3<f32>(0.04, 0.08, 0.14), vec3<f32>(0.10, 0.16, 0.26), t);
    return vec4<f32>(col + storm_params.w * 0.01 + vortex_params.w * 0.0, 1.0);
}
