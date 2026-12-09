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

struct CrystalUniform {
    base_color: vec4<f32>,
    tip_color: vec4<f32>,
    rim_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: CrystalUniform;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let rim_power = mat.params.x;
    let rim_strength = mat.params.y;
    let tip_glow = mat.params.z;
    let spec_strength = mat.params.w;

    let h = clamp(in.uv.y, 0.0, 1.0);
    let grad = smoothstep(0.14, 0.94, h);
    let albedo = mix(mat.base_color.rgb, mat.tip_color.rgb, grad);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_light_dir = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let vortex_pos = vec3<f32>(0.0, -148.0, -405.0);
    let to_vortex = vortex_pos - in.world_position.xyz;
    let vortex_dist = length(to_vortex);
    let vortex_dir = to_vortex / max(vortex_dist, 0.001);
    let vortex_atten = clamp(1.0 - vortex_dist / 1380.0, 0.0, 1.0);

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let key_wrap = clamp((dot(n, key_dir) + 0.22) / 1.22, 0.0, 1.0);
    let rim_ndotl = max(dot(n, rim_light_dir), 0.0);
    let vortex_ndotl = max(dot(n, vortex_dir), 0.0) * vortex_atten * vortex_atten;

    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);
    let key_spec = pow(max(dot(n, key_half), 0.0), 96.0) * spec_strength * 1.25;
    let rim_spec = pow(max(dot(n, rim_half), 0.0), 52.0) * spec_strength * 0.78;

    let gem_mask = smoothstep(0.12, 0.28, tip_glow);
    let face_u = fract(in.uv.x * 6.0);
    let edge_dist = min(face_u, 1.0 - face_u);
    let facet_ridge = pow(clamp(1.0 - edge_dist * 10.0, 0.0, 1.0), 2.4) * gem_mask;
    let striation_wave = 0.5 + 0.5 * sin(h * 46.0 + floor(in.uv.x * 6.0) * 1.7);
    let striation = pow(striation_wave, 7.0) * smoothstep(0.14, 0.88, h) * gem_mask;
    let refract_axis = normalize(vec3<f32>(0.42, 0.84, -0.34));
    let prism_sheen = pow(max(abs(dot(reflect(-v, n), refract_axis)), 0.0), 10.0) * gem_mask;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, rim_power);
    let inner_core = pow(ndotv, 1.7) * smoothstep(0.16, 0.92, h) * (1.0 - 0.30 * h) * gem_mask;

    let ambient = vec3<f32>(0.052, 0.048, 0.135);
    let key_tint = vec3<f32>(0.90, 0.97, 1.0);
    let rim_tint = vec3<f32>(0.98, 0.38, 1.0);
    let vortex_tint = vec3<f32>(0.14, 0.90, 1.0);
    let core_tint = mix(mat.tip_color.rgb, mat.rim_color.rgb, 0.45);

    var color = albedo * (ambient + key_tint * (0.22 * key_wrap + 0.92 * key_ndotl));
    color += albedo * rim_tint * rim_ndotl * 0.62;
    color += albedo * vortex_tint * vortex_ndotl * 1.15;
    color += core_tint * inner_core * 0.34;
    color += mix(mat.rim_color.rgb, key_tint, 0.45) * facet_ridge * (0.24 + 0.36 * grad);
    color += mat.rim_color.rgb * (striation * 0.16 + prism_sheen * 0.22 * (0.35 + 0.65 * grad));
    color += (key_tint * key_spec + rim_tint * rim_spec) * (0.58 + 0.42 * grad);
    color += mat.rim_color.rgb * fresnel * rim_strength * 1.24 * (0.42 + 0.58 * grad);
    color += mat.tip_color.rgb * pow(smoothstep(0.52, 1.0, h), 1.9) * tip_glow * 1.20;

    color = min(color, vec3<f32>(1.48));

    let fog_t = clamp((dist - 620.0) / (2100.0 - 620.0), 0.0, 1.0);
    let fog_color = vec3<f32>(0.0016, 0.0011, 0.0082);
    let final_rgb = mix(color, fog_color, fog_t * 0.94);

    return vec4<f32>(final_rgb, 1.0);
}
