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
    let depth_layer = clamp(mat.params.w, 0.0, 1.0);

    let gem_mask = smoothstep(0.08, 0.24, tip_glow);
    let spec_strength = mix(0.42, 0.92, gem_mask);

    let h = clamp(in.uv.y, 0.0, 1.0);
    let grad = pow(smoothstep(0.16, 0.96, h), 1.40);
    let albedo = mix(mat.base_color.rgb, mat.tip_color.rgb, grad);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_light_dir = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let vortex_pos = vec3<f32>(0.0, -148.0, -405.0);
    let to_vortex = vortex_pos - in.world_position.xyz;
    let vortex_dist = length(to_vortex);
    let vortex_dir = to_vortex / max(vortex_dist, 0.001);
    let vortex_atten = clamp(1.0 - vortex_dist / 1380.0, 0.0, 1.0);

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let key_wrap = clamp((dot(n, key_dir) + 0.16) / 1.16, 0.0, 1.0);
    let rim_ndotl = max(dot(n, rim_light_dir), 0.0);
    let vortex_ndotl = max(dot(n, vortex_dir), 0.0) * vortex_atten * vortex_atten;

    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);
    let key_spec = pow(max(dot(n, key_half), 0.0), mix(52.0, 108.0, gem_mask)) * spec_strength * 1.32;
    let rim_spec = pow(max(dot(n, rim_half), 0.0), mix(36.0, 62.0, gem_mask)) * spec_strength * 0.86;

    let face_u = fract(in.uv.x * 6.0);
    let edge_dist = min(face_u, 1.0 - face_u);
    let facet_ridge = pow(clamp(1.0 - edge_dist * 10.5, 0.0, 1.0), 2.3) * gem_mask;
    let striation_wave = 0.5 + 0.5 * sin(h * 46.0 + floor(in.uv.x * 6.0) * 1.7);
    let striation = pow(striation_wave, 7.0) * smoothstep(0.18, 0.90, h) * gem_mask;
    let refract_axis = normalize(vec3<f32>(0.42, 0.84, -0.34));
    let prism_sheen = pow(max(abs(dot(reflect(-v, n), refract_axis)), 0.0), 10.0) * gem_mask;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, rim_power);
    let tip_factor = pow(smoothstep(0.52, 1.0, h), 1.70);
    let apex_core = pow(smoothstep(0.72, 1.0, h), 1.35);
    let inner_core = pow(ndotv, 1.55) * smoothstep(0.28, 0.96, h) * gem_mask;

    let ambient = mix(vec3<f32>(0.014, 0.012, 0.044), vec3<f32>(0.022, 0.016, 0.070), gem_mask);
    let key_tint = vec3<f32>(0.88, 0.96, 1.0);
    let rim_tint = vec3<f32>(0.98, 0.34, 1.0);
    let vortex_tint = vec3<f32>(0.10, 0.92, 1.0);
    let core_tint = mix(mat.tip_color.rgb, mat.rim_color.rgb, 0.48);

    var color = albedo * (ambient + key_tint * (0.12 * key_wrap + 0.72 * key_ndotl));
    color += albedo * rim_tint * rim_ndotl * 0.48;
    color += albedo * vortex_tint * vortex_ndotl * mix(0.62, 1.12, gem_mask);
    color += core_tint * inner_core * 0.38;
    color += mix(mat.rim_color.rgb, key_tint, 0.38) * facet_ridge * (0.32 + 0.78 * grad);
    color += mat.rim_color.rgb * (striation * 0.18 + prism_sheen * 0.28 * (0.35 + 0.65 * grad));
    color += (key_tint * key_spec + rim_tint * rim_spec) * (0.48 + 0.52 * grad);
    color += mat.rim_color.rgb * fresnel * rim_strength * mix(0.88, 1.52, gem_mask) * (0.36 + 0.76 * grad);
    color += mat.tip_color.rgb * tip_factor * tip_glow * 2.40;
    color += mat.rim_color.rgb * apex_core * tip_glow * 0.88;

    let layer_attenuate = 1.0 - 0.36 * depth_layer;
    color *= layer_attenuate;

    let lum = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(color, vec3<f32>(lum), depth_layer * 0.22);

    color = min(color, vec3<f32>(2.10));

    let dist_mid = smoothstep(500.0, 880.0, dist);
    let dist_far = smoothstep(880.0, 1480.0, dist);
    let fog_t = clamp(depth_layer * 0.50 + dist_mid * 0.10 + dist_far * 0.28, 0.0, 0.66);
    let fog_color = vec3<f32>(0.036, 0.013, 0.128);
    let final_rgb = mix(color, fog_color, fog_t);

    return vec4<f32>(final_rgb, 1.0);
}
