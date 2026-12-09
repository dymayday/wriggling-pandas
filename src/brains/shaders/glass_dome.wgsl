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
    let fw = max(fwidth(min_bary), 0.0025);
    let edge = 1.0 - smoothstep(edge_width * 0.14, edge_width + fw * 0.95, min_bary);

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let grazing = 1.0 - ndotv;
    let rim_gate = smoothstep(0.24, 0.94, grazing);
    let fresnel = pow(grazing, fresnel_power) * rim_gate;
    let rim_sharp = pow(grazing, fresnel_power * 2.4);

    let key_dir = normalize(vec3<f32>(-0.48, 0.76, 0.44));
    let rim_light_dir = normalize(vec3<f32>(0.68, -0.32, -0.66));
    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);

    let clearcoat = pow(max(dot(n, key_half), 0.0), 56.0) * 1.45;
    let broad_sheen = pow(max(dot(n, key_half), 0.0), 18.0) * 0.22
        + pow(max(dot(n, rim_half), 0.0), 20.0) * 0.10;
    let rim_spec = pow(max(dot(n, rim_half), 0.0), 64.0) * 0.85;

    let facet_shade = 0.22
        + 0.78 * max(dot(n, key_dir), 0.0)
        + 0.20 * max(dot(n, rim_light_dir), 0.0);

    let key_tint = vec3<f32>(0.92, 0.99, 1.0);
    let rim_tint = vec3<f32>(1.0, 0.62, 0.98);

    var rgb = mat.tint_color.rgb * (base_alpha * facet_shade + broad_sheen * 0.28);
    rgb += mat.rim_color.rgb * (fresnel * rim_strength * 0.68 + rim_sharp * rim_strength * 1.25);
    rgb += mat.edge_color.rgb * (edge * 0.22) * (0.28 + 0.72 * fresnel);
    rgb += key_tint * (clearcoat + broad_sheen * 0.26) + rim_tint * rim_spec;

    let alpha = clamp(base_alpha + fresnel * 0.08 + edge * 0.032 + clearcoat * 0.12, 0.0, 0.36);
    return vec4<f32>(rgb, alpha);
}
