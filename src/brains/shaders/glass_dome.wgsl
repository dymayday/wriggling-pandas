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
    @location(5) color: vec4<f32>,
};

struct GlassDomeUniform {
    tint_color: vec4<f32>,
    rim_color: vec4<f32>,
    edge_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: GlassDomeUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let fresnel_power = mat.params.x;
    let edge_width = mat.params.y;
    let base_alpha = mat.params.z;
    let rim_strength = mat.params.w;

    let min_bary = min(in.color.x, min(in.color.y, in.color.z));
    let fw = max(fwidth(min_bary), 0.0035);
    let edge = 1.0 - smoothstep(edge_width * 0.16, edge_width + fw * 1.05, min_bary);
    let inner_bevel = 1.0 - smoothstep(edge_width, edge_width * 1.85 + fw * 1.1, min_bary);

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, fresnel_power);
    let rim_sharp = pow(1.0 - ndotv, fresnel_power * 2.15);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_light_dir = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);

    let key_spec = pow(max(dot(n, key_half), 0.0), 128.0);
    let rim_spec = pow(max(dot(n, rim_half), 0.0), 72.0);
    let broad_sheen = pow(max(dot(n, key_half), 0.0), 28.0) * 0.10
        + pow(max(dot(n, rim_half), 0.0), 22.0) * 0.07;

    let facet_shade = 0.28
        + 0.72 * max(dot(n, key_dir), 0.0)
        + 0.24 * max(dot(n, rim_light_dir), 0.0);

    let key_tint = vec3<f32>(0.90, 0.99, 1.0);
    let rim_tint = vec3<f32>(1.0, 0.56, 0.98);

    var rgb = mat.tint_color.rgb * (base_alpha * facet_shade + broad_sheen * 0.32);
    rgb += mat.tint_color.rgb * inner_bevel * 0.035;
    rgb += mat.rim_color.rgb * (fresnel * rim_strength + rim_sharp * rim_strength * 0.92);
    rgb += mat.edge_color.rgb * edge * (0.36 + 0.64 * fresnel);
    rgb += key_tint * key_spec * 2.25 + rim_tint * rim_spec * 1.45;

    let alpha = clamp(base_alpha + fresnel * 0.14 + edge * 0.14 + key_spec * 0.22, 0.0, 0.54);
    return vec4<f32>(rgb, alpha);
}
