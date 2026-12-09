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

fn hash31(p_in: vec3<f32>) -> f32 {
    var p = fract(p_in * 0.1031);
    p += vec3<f32>(dot(p, p.zyx + vec3<f32>(31.32)));
    return fract((p.x + p.y) * p.z);
}

fn value_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec3<f32>(3.0) - 2.0 * f);

    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);

    return mix(mix(nx00, nx10, u.y), mix(nx01, nx11, u.y), u.z);
}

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
    let vortex_pos = vec3<f32>(0.0, -185.0, -445.0);
    let to_vortex = vortex_pos - in.world_position.xyz;
    let vortex_dist = length(to_vortex);
    let vortex_dir = to_vortex / max(vortex_dist, 0.001);
    let vortex_atten = clamp(1.0 - vortex_dist / 1380.0, 0.0, 1.0);

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let key_wrap = clamp((dot(n, key_dir) + 0.24) / 1.24, 0.0, 1.0);
    let rim_ndotl = max(dot(n, rim_light_dir), 0.0);
    let vortex_ndotl = max(dot(n, vortex_dir), 0.0) * vortex_atten * vortex_atten;

    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_light_dir + v);
    let key_spec = pow(max(dot(n, key_half), 0.0), 56.0) * spec_strength;
    let rim_spec = pow(max(dot(n, rim_half), 0.0), 32.0) * spec_strength * 0.62;

    let vein_sample = value_noise3(in.world_position.xyz * 0.048 + vec3<f32>(0.0, h * 3.8, 0.0));
    let vein = pow(max(0.0, 1.0 - abs(vein_sample * 2.0 - 1.0)), 4.8);

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, rim_power);

    let ambient = vec3<f32>(0.055, 0.050, 0.14);
    let key_tint = vec3<f32>(0.88, 0.95, 1.0);
    let rim_tint = vec3<f32>(0.98, 0.36, 1.0);
    let vortex_tint = vec3<f32>(0.14, 0.90, 1.0);

    var color = albedo * (ambient + key_tint * (0.24 * key_wrap + 0.90 * key_ndotl));
    color += albedo * rim_tint * rim_ndotl * 0.64;
    color += albedo * vortex_tint * vortex_ndotl * 1.18;
    color += mat.tip_color.rgb * (vein * 0.28 * (0.26 + 0.74 * grad));
    color += (key_tint * key_spec + rim_tint * rim_spec) * (0.54 + 0.46 * grad);
    color += mat.rim_color.rgb * fresnel * rim_strength * 1.22 * (0.40 + 0.60 * grad);
    color += mat.tip_color.rgb * pow(smoothstep(0.50, 1.0, h), 1.8) * tip_glow * 1.24;

    color = min(color, vec3<f32>(1.46));

    let fog_t = clamp((dist - 680.0) / (2350.0 - 680.0), 0.0, 1.0);
    let fog_color = vec3<f32>(0.0024, 0.0016, 0.0112);
    let final_rgb = mix(color, fog_color, fog_t * 0.92);

    return vec4<f32>(final_rgb, 1.0);
}
