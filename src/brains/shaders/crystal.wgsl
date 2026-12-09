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
    let rock_mask = 1.0 - gem_mask;
    let spec_strength = mix(0.14, 1.18, gem_mask);

    let h = clamp(in.uv.y, 0.0, 1.0);
    let grad = pow(smoothstep(0.24, 0.98, h), 1.85);
    let albedo = mix(mat.base_color.rgb, mat.tip_color.rgb * mix(0.22, 0.13, gem_mask), grad);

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
    let facet_glint = facet_ridge * (0.55 + 0.85 * key_wrap + 0.65 * rim_ndotl);
    let wp = in.world_position.xyz * 0.017;
    let warp_a = sin(dot(wp, vec3<f32>(1.73, 0.89, -1.41))) * 1.45
        + cos(dot(wp, vec3<f32>(-1.12, 2.31, 0.77))) * 0.85;
    let warp_b = cos(dot(wp, vec3<f32>(0.94, -1.67, 2.09))) * 1.35
        + sin(dot(wp, vec3<f32>(2.41, 0.53, 1.29))) * 0.70;
    let cleavage_coord = dot(wp, vec3<f32>(1.18, 2.63, -0.97)) + warp_a * 0.65;
    let cleavage_ridge = 1.0 - abs(sin(cleavage_coord * 1.37 + cos(cleavage_coord * 0.61) * 1.1));
    let cleavage_secondary = 1.0 - abs(sin(dot(wp, vec3<f32>(-2.05, 1.44, 1.79)) + warp_b * 0.75));
    let striation = pow(cleavage_ridge, 7.0)
        * (0.45 + 0.55 * cleavage_secondary)
        * smoothstep(0.18, 0.92, h)
        * gem_mask;
    let fracture_a = 1.0 - abs(sin(dot(wp, vec3<f32>(1.53, -1.19, 1.87)) + warp_b * 0.92));
    let fracture_b = 1.0 - abs(sin(dot(wp, vec3<f32>(-0.83, 2.11, -1.63)) + warp_a * 0.84));
    let mineral_mask = smoothstep(
        0.25,
        0.85,
        0.5 + 0.5 * sin(dot(wp, vec3<f32>(0.47, 0.31, -0.59))),
    );
    let internal_vein = pow(fracture_a * fracture_b, 5.5)
        * (0.35 + 0.65 * mineral_mask)
        * smoothstep(0.14, 0.94, h)
        * gem_mask;
    let refract_axis = normalize(vec3<f32>(0.42, 0.84, -0.34));
    let prism_sheen = pow(max(abs(dot(reflect(-v, n), refract_axis)), 0.0), 12.0) * gem_mask;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, rim_power);
    let tip_factor = pow(smoothstep(0.58, 1.0, h), 1.85);
    let apex_core = pow(smoothstep(0.74, 1.0, h), 1.45);
    let inner_core = pow(ndotv, 2.2) * smoothstep(0.32, 0.96, h) * gem_mask;

    let ambient = mix(vec3<f32>(0.010, 0.004, 0.032), vec3<f32>(0.012, 0.009, 0.044), gem_mask);
    let key_tint = vec3<f32>(0.84, 0.96, 1.0);
    let rock_spec_tint = mix(vec3<f32>(0.34, 0.16, 0.82), key_tint, gem_mask);
    let rim_tint = vec3<f32>(0.98, 0.28, 1.0);
    let vortex_tint = vec3<f32>(0.06, 0.88, 1.0);
    let core_tint = mix(mat.tip_color.rgb, mat.rim_color.rgb, 0.45);
    let vein_tint = mix(vec3<f32>(0.10, 0.86, 1.28), mat.rim_color.rgb, 0.48);

    let rock_u = fract(in.uv.x * 9.0);
    let rock_edge_dist = min(rock_u, 1.0 - rock_u);
    let rock_edge = pow(clamp(1.0 - rock_edge_dist * 12.0, 0.0, 1.0), 2.4) * rock_mask;
    let rock_band = pow(clamp(1.0 - abs(fract(h * 4.0) - 0.5) * 10.5, 0.0, 1.0), 2.3) * rock_mask;
    let rock_mineral = 0.5 + 0.5 * sin(dot(wp, vec3<f32>(1.35, 0.72, -1.18)) + warp_a * 0.45);
    let rock_rim_tint = mix(
        vec3<f32>(0.42, 0.16, 1.04),
        vec3<f32>(0.12, 0.80, 1.18),
        clamp(vortex_atten * 0.75 + 0.22 * (0.5 + 0.5 * n.x), 0.0, 1.0),
    );
    let rock_facet_rim = (rock_edge * 0.52 + rock_band * 0.20)
        * (0.24 + 0.85 * fresnel + 0.36 * rim_ndotl);
    let rock_bounce = rock_mask * (
        vec3<f32>(0.015, 0.005, 0.046)
            * (0.45 + 0.55 * rock_mineral)
            * (0.45 + 0.55 * max(n.y, 0.0))
        + vec3<f32>(0.014, 0.095, 0.18)
            * vortex_atten
            * (0.25 + 0.75 * max(dot(n, vortex_dir), 0.0))
    );

    let glow_gate = mix(0.46, 1.0, near_weight);
    let clearcoat_gate = mix(0.42, 1.0, smoothstep(0.10, 0.92, near_weight));
    let far_mask = smoothstep(0.45, 1.0, depth_layer);

    var color = albedo * (ambient + mix(vec3<f32>(0.36, 0.22, 0.84), key_tint, gem_mask) * (0.06 * key_wrap + 0.46 * key_ndotl));
    color += albedo * rim_tint * rim_ndotl * mix(0.62, 0.40, gem_mask);
    color += albedo * vortex_tint * vortex_ndotl * mix(0.75, 0.92, gem_mask);
    color += rock_bounce * glow_gate;
    color += rock_rim_tint * rock_facet_rim * (0.32 + 0.68 * grad) * glow_gate;
    color += core_tint * inner_core * 0.30 * glow_gate;
    color += vein_tint * internal_vein * mix(0.24, 0.56, depth_layer);
    color += mat.rim_color.rgb * facet_glint * (1.28 + 2.25 * grad) * glow_gate;
    color += mat.rim_color.rgb * (striation * 0.28 + prism_sheen * 0.46 * (0.30 + 0.70 * grad)) * glow_gate;
    color += (rock_spec_tint * key_spec + rim_tint * rim_spec) * (0.35 + 0.65 * grad) * mix(0.46, 1.0, near_weight);
    color += (key_tint * key_clearcoat + rim_tint * rim_clearcoat) * (0.45 + 0.55 * grad) * clearcoat_gate;
    color += mat.rim_color.rgb * fresnel * rim_strength * mix(0.78, 2.85, gem_mask) * (0.45 + 0.95 * grad) * glow_gate;
    color += mat.tip_color.rgb * tip_factor * tip_glow * 3.85 * glow_gate;
    color += mat.rim_color.rgb * apex_core * tip_glow * 2.55 * glow_gate;

    let layer_attenuate = 1.0 - 0.42 * depth_layer;
    color *= layer_attenuate;

    let lum = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(color, vec3<f32>(lum), depth_layer * 0.24);

    let max_hdr = mix(5.20, 1.35, depth_layer);
    color = min(color, vec3<f32>(max_hdr));

    let dist_mid = smoothstep(460.0, 860.0, dist);
    let dist_far = smoothstep(860.0, 1460.0, dist);
    let fog_t = clamp(depth_layer * 0.58 + dist_mid * 0.05 + dist_far * 0.14, 0.0, 0.72);
    let fog_color = mix(
        vec3<f32>(0.020, 0.011, 0.088),
        vec3<f32>(0.052, 0.024, 0.172),
        smoothstep(0.18, 0.96, h),
    );
    let far_shimmer = far_mask * gem_mask * (
        mat.rim_color.rgb * (fresnel * 0.42 + facet_glint * 0.34) * (0.36 + 0.64 * grad)
        + mat.tip_color.rgb * tip_factor * tip_glow * 0.44
        + vein_tint * internal_vein * 0.22
        + key_tint * key_clearcoat * 0.12
    );
    let final_rgb = mix(color, fog_color, fog_t) + far_shimmer;

    return vec4<f32>(final_rgb, 1.0);
}
