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

struct NeuralOrbUniform {
    core_color: vec4<f32>,
    rim_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: NeuralOrbUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let core_boost = mat.params.x;
    let rim_boost = mat.params.y;
    let fresnel_pow = mat.params.z;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, fresnel_pow);

    let far_atten = mix(1.0, 0.62, smoothstep(220.0, 560.0, dist));
    let spec_atten = mix(1.0, 0.55, smoothstep(220.0, 560.0, dist));
    let inner_heart = pow(ndotv, 1.8) * mat.core_color.rgb * core_boost * far_atten;
    let mid_glow = pow(ndotv, 1.4) * mat.rim_color.rgb * 0.32;
    let outer_shell = mix(mat.rim_color.rgb * 0.65, mat.rim_color.rgb * rim_boost, fresnel);

    let key_dir = normalize(vec3<f32>(-0.48, 0.76, 0.44));
    let key_half = normalize(key_dir + v);
    let jewel_spec = pow(max(dot(n, key_half), 0.0), 210.0) * 4.0 * spec_atten;

    let fill_dir = normalize(vec3<f32>(0.60, -0.32, 0.72));
    let fill_half = normalize(fill_dir + v);
    let fill_spec = pow(max(dot(n, fill_half), 0.0), 110.0) * 1.4;

    let rim_norm = mat.rim_color.rgb / max(length(mat.rim_color.rgb), 0.001);
    let color = outer_shell
        + mid_glow
        + inner_heart
        + vec3<f32>(1.0, 0.99, 0.97) * jewel_spec
        + rim_norm * fill_spec;

    return vec4<f32>(color, 1.0);
}
