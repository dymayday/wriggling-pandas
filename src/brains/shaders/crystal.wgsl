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
    let near_weight = 1.0 - depth_layer;

    let gem_mask = smoothstep(0.08, 0.24, tip_glow);
    let spec_strength = mix(0.32, 1.18, gem_mask);

    let h = clamp(in.uv.y, 0.0, 1.0);
    let grad = pow(smoothstep(0.24, 0.98, h), 1.85);
    let albedo = mix(mat.base_color.rgb, mat.tip_color.rgb * 0.13, grad);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_light_dir = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let vortex_pos = vec3<f32>(0.0, -148.0, -405.0);
    let to_vortex = vortex_pos - in.world_position.xyz;
    let vortex_dist = length(to_vortex);
    let vortex_dir = to_vortex / max(vortex_dist, 0.001);
    let vortex_atten = clamp(1.0 - vortex_dist / 1380.0, 0.0, 1.0);

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let key_wrap = clamp((dot(n, key_dir) + 0.12) / 1.12, 0.0, 1.0);
    let rim_ndotl = max(dot(n, rim_light_dir), 0.0);
    let vortex_ndotl = max(dot(n, vortex_dir), 0.0) * vortex_atten * vortex_atten;

    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);
    let key_spec = pow(max(dot(n, key_half), 0.0), mix(64.0, 120.0, gem_mask)) * spec_strength * 1.45;
    let rim_spec = pow(max(dot(n, rim_half), 0.0), mix(44.0, 72.0, gem_mask)) * spec_strength * 0.95;
    let key_clearcoat = pow(max(dot(n, key_half), 0.0), 120.0) * 3.0 * gem_mask;
    let rim_clearcoat = pow(max(dot(n, rim_half), 0.0), 72.0) * 1.8 * gem_mask;

    let face_u = fract(in.uv.x * 6.0);
    let edge_dist = min(face_u, 1.0 - face_u);
    let facet_ridge = pow(clamp(1.0 - edge_dist * 13.5, 0.0, 1.0), 2.4) * gem_mask;
    let striation_wave = 0.5 + 0.5 * sin(h * 46.0 + floor(in.uv.x * 6.0) * 1.7);
    let striation = pow(striation_wave, 8.0) * smoothstep(0.22, 0.92, h) * gem_mask;
    let refract_axis = normalize(vec3<f32>(0.42, 0.84, -0.34));
    let prism_sheen = pow(max(abs(dot(reflect(-v, n), refract_axis)), 0.0), 12.0) * gem_mask;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, rim_power);
    let tip_factor = pow(smoothstep(0.58, 1.0, h), 1.85);
    let apex_core = pow(smoothstep(0.74, 1.0, h), 1.45);
    let inner_core = pow(ndotv, 2.2) * smoothstep(0.32, 0.96, h) * gem_mask;

    let ambient = mix(vec3<f32>(0.008, 0.006, 0.026), vec3<f32>(0.010, 0.007, 0.036), gem_mask);
    let key_tint = vec3<f32>(0.84, 0.96, 1.0);
    let rim_tint = vec3<f32>(0.98, 0.28, 1.0);
    let vortex_tint = vec3<f32>(0.06, 0.88, 1.0);
    let core_tint = mix(mat.tip_color.rgb, mat.rim_color.rgb, 0.45);

    let glow_gate = mix(0.12, 1.0, near_weight);
    let clearcoat_gate = smoothstep(0.15, 0.95, near_weight);

    var color = albedo * (ambient + key_tint * (0.06 * key_wrap + 0.44 * key_ndotl));
    color += albedo * rim_tint * rim_ndotl * 0.36;
    color += albedo * vortex_tint * vortex_ndotl * mix(0.45, 0.92, gem_mask);
    color += core_tint * inner_core * 0.28 * glow_gate;
    color += mat.rim_color.rgb * facet_ridge * (1.25 + 2.20 * grad) * glow_gate;
    color += mat.rim_color.rgb * (striation * 0.28 + prism_sheen * 0.45 * (0.30 + 0.70 * grad)) * glow_gate;
    color += (key_tint * key_spec + rim_tint * rim_spec) * (0.35 + 0.65 * grad) * mix(0.24, 1.0, near_weight);
    color += (key_tint * key_clearcoat + rim_tint * rim_clearcoat) * (0.45 + 0.55 * grad) * clearcoat_gate;
    color += mat.rim_color.rgb * fresnel * rim_strength * mix(0.65, 2.85, gem_mask) * (0.45 + 0.95 * grad) * glow_gate;
    color += mat.tip_color.rgb * tip_factor * tip_glow * 3.85 * glow_gate;
    color += mat.rim_color.rgb * apex_core * tip_glow * 2.55 * glow_gate;

    let layer_attenuate = 1.0 - 0.58 * depth_layer;
    color *= layer_attenuate;

    let lum = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(color, vec3<f32>(lum), depth_layer * 0.44);

    let max_hdr = mix(5.20, 0.80, depth_layer);
    color = min(color, vec3<f32>(max_hdr));

    let dist_mid = smoothstep(460.0, 860.0, dist);
    let dist_far = smoothstep(860.0, 1460.0, dist);
    let fog_t = clamp(depth_layer * 0.76 + dist_mid * 0.06 + dist_far * 0.14, 0.0, 0.84);
    let fog_color = vec3<f32>(0.042, 0.015, 0.145);
    let final_rgb = mix(color, fog_color, fog_t);

    return vec4<f32>(final_rgb, 1.0);
}
