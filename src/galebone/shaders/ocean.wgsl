import bevy_pbr::render::forward_io::VertexOutput;

@group(3) @binding(0) var<uniform> ocean_params: vec4<f32>;
@group(3) @binding(1) var<uniform> wave_params: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let glow = 0.02 * sin(in.world_position.x * 0.05 + ocean_params.x) + wave_params.x * 0.0;
    return vec4<f32>(0.04 + glow, 0.10 + glow, 0.16 + glow, 1.0);
}
