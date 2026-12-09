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
    let n_smooth = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let raw_facet = cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz));
    let facet_len_sq = dot(raw_facet, raw_facet);
    let unit_facet = select(
        n_smooth,
        raw_facet * inverseSqrt(max(facet_len_sq, 1e-12)),
        facet_len_sq > 1e-10,
    );
    let n_facet = select(-unit_facet, unit_facet, dot(unit_facet, n_smooth) >= 0.0);

    let fresnel_power = mat.params.x;
    let edge_width = mat.params.y;
    let base_alpha = mat.params.z;
    let rim_strength = mat.params.w;

    let min_bary = min(in.color.x, min(in.color.y, in.color.z));
    let fw = max(fwidth(min_bary), 0.0025);
    let edge = 1.0 - smoothstep(edge_width * 0.14, edge_width + fw * 0.95, min_bary);

    let ndotv = clamp(abs(dot(n_smooth, v)), 0.0, 1.0);
    let grazing = 1.0 - ndotv;
    let fresnel = pow(grazing, fresnel_power);
    let razor_rim = pow(grazing, 5.5);

    let key_dir = normalize(vec3<f32>(-0.48, 0.76, 0.44));
    let rim_light_dir = normalize(vec3<f32>(0.68, -0.32, -0.66));
    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);

    let n_refl = normalize(mix(n_smooth, n_facet, 0.14));
    let r_dir = reflect(-v, n_refl);
    let sky_up = smoothstep(-0.18, 0.85, r_dir.y);
    let sky_band = pow(clamp(1.0 - abs(r_dir.y - 0.16), 0.0, 1.0), 4.0);
    let env_upper = vec3<f32>(0.54, 0.92, 1.18) * (0.14 + 0.56 * sky_up)
        + vec3<f32>(0.24, 0.68, 1.02) * sky_band * 0.28;
    let env_lower = vec3<f32>(0.66, 0.14, 0.72) * smoothstep(0.06, -0.78, r_dir.y) * 0.34;
    let env_fresnel = 0.002 + 0.998 * pow(grazing, 3.2);
    let env_refl = (env_upper + env_lower) * env_fresnel * 0.34;

    let n_glint = normalize(mix(n_smooth, n_facet, 0.16));
    let clearcoat = pow(max(dot(n_glint, key_half), 0.0), 156.0) * 2.35;
    let rim_glint = pow(max(dot(n_glint, rim_half), 0.0), 124.0) * 0.96;
    let smooth_spec = pow(max(dot(n_smooth, key_half), 0.0), 104.0) * 0.98;

    let shade = 0.38
        + 0.62 * max(dot(n_smooth, key_dir), 0.0)
        + 0.18 * max(dot(n_smooth, rim_light_dir), 0.0);
    let body_weight = base_alpha * 0.12 + pow(grazing, 3.2) * (0.04 + base_alpha * 3.8);

    let edge_atten = 0.05 + 0.78 * pow(grazing, 2.0);
    let key_tint = vec3<f32>(0.90, 0.98, 1.0);
    let rim_tint = vec3<f32>(1.0, 0.56, 0.98);

    var rgb = mat.tint_color.rgb * body_weight * shade;
    rgb += mat.rim_color.rgb * (fresnel * rim_strength * 0.84 + razor_rim * rim_strength * 2.15);
    rgb += env_refl;
    rgb += mat.edge_color.rgb * edge * edge_atten * 0.58;
    rgb += key_tint * (clearcoat + smooth_spec) + rim_tint * rim_glint;

    return vec4<f32>(rgb, 0.0);
}
