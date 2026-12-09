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

struct BrassUniform {
    base_metal: vec4<f32>,
    highlight_metal: vec4<f32>,
    rim_tint: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: BrassUniform;

fn sample_cosmic_env(r: vec3<f32>, roughness: f32) -> vec3<f32> {
    let ry = clamp(r.y, -1.0, 1.0);
    let az = atan2(r.z, r.x);
    let az_wave = 0.5 + 0.5 * sin(az * 2.0 + 0.65);
    let az_fine = 0.5 + 0.5 * cos(az * 3.0 - 1.1);

    let shadow_trough = vec3<f32>(0.014, 0.012, 0.044);
    let cyan_horizon = vec3<f32>(0.18, 1.05, 1.32);
    let violet_upper = vec3<f32>(0.76, 0.20, 1.12);
    let warm_glint = vec3<f32>(1.18, 0.96, 0.72);

    let band_sharp = mix(12.0, 2.8, roughness);
    let horizon_band = exp(-pow((ry - 0.02) * band_sharp, 2.0)) * (0.58 + 0.42 * az_wave);
    let upper_band = smoothstep(0.08, 0.72, ry) * (0.48 + 0.52 * az_fine);
    let zenith_streak = exp(-pow((ry - 0.44) * mix(9.0, 2.6, roughness), 2.0)) * (0.45 + 0.55 * az_wave);
    let lower_bounce = exp(-pow((ry + 0.55) * 3.8, 2.0)) * 0.22;

    var env = shadow_trough;
    env += cyan_horizon * horizon_band * 1.18;
    env += violet_upper * upper_band * 0.74;
    env += warm_glint * zenith_streak * 0.88;
    env += vec3<f32>(0.08, 0.54, 0.76) * lower_bounce;

    let key_ref = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_ref = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let key_spot = pow(max(dot(r, key_ref), 0.0), mix(42.0, 8.0, roughness));
    let rim_spot = pow(max(dot(r, rim_ref), 0.0), mix(28.0, 6.0, roughness));
    env += vec3<f32>(1.05, 1.12, 1.18) * key_spot * 1.35;
    env += vec3<f32>(1.15, 0.34, 1.08) * rim_spot * 0.95;

    return env;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 0.0001);

    let roughness = clamp(mat.params.x, 0.06, 0.92);
    let spec_strength = mat.params.y;
    let env_strength = mat.params.z;
    let rim_strength = mat.params.w;

    let ndotv = clamp(abs(dot(n, v)), 0.001, 1.0);
    let grazing = 1.0 - ndotv;
    let fresnel = pow(grazing, 4.2);
    let rim_edge = pow(grazing, 2.8);

    let brushed = 0.92 + 0.08 * sin(in.uv.y * 62.83185 + in.uv.x * 12.56637);
    let eff_rough = clamp(roughness * (1.06 - 0.12 * brushed), 0.06, 0.92);

    let refl = reflect(-v, n);
    let env_raw = sample_cosmic_env(refl, eff_rough);
    let conductor_tint = mix(mat.base_metal.rgb, mat.highlight_metal.rgb, 0.24 + 0.76 * fresnel);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let rim_dir = normalize(vec3<f32>(0.70, -0.35, -0.60));
    let vortex_pos = vec3<f32>(0.0, -148.0, -405.0);
    let to_vortex = vortex_pos - in.world_position.xyz;
    let vortex_dist = length(to_vortex);
    let vortex_dir = to_vortex / max(vortex_dist, 0.001);
    let vortex_atten = clamp(1.0 - vortex_dist / 1380.0, 0.0, 1.0);

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let rim_ndotl = max(dot(n, rim_dir), 0.0);
    let vortex_ndotl = max(dot(n, vortex_dir), 0.0) * vortex_atten * vortex_atten;

    let key_half = normalize(key_dir + v);
    let rim_half = normalize(rim_dir + v);
    let vortex_half = normalize(vortex_dir + v);

    let tight_exp = mix(148.0, 20.0, eff_rough);
    let broad_exp = mix(26.0, 6.0, eff_rough);

    let key_spec_tight = pow(max(dot(n, key_half), 0.0), tight_exp);
    let key_spec_broad = pow(max(dot(n, key_half), 0.0), broad_exp);
    let rim_spec_tight = pow(max(dot(n, rim_half), 0.0), tight_exp * 0.65);
    let rim_spec_broad = pow(max(dot(n, rim_half), 0.0), broad_exp * 0.75);
    let vortex_spec = pow(max(dot(n, vortex_half), 0.0), broad_exp) * vortex_atten;

    let crevice_ao = 0.28 + 0.72 * clamp(ndotv * 0.55 + key_ndotl * 0.65 + 0.15, 0.0, 1.0);
    let base_diffuse = mat.base_metal.rgb * (0.045 + 0.12 * key_ndotl + 0.05 * rim_ndotl) * crevice_ao;

    let env_term = env_raw * conductor_tint * env_strength * brushed * (0.42 + 0.58 * crevice_ao);

    let key_tint = mix(mat.highlight_metal.rgb, vec3<f32>(0.96, 0.99, 1.0), 0.32);
    let mag_tint = mix(mat.highlight_metal.rgb, vec3<f32>(1.0, 0.36, 0.96), 0.52);
    let cyan_tint = mix(mat.highlight_metal.rgb, vec3<f32>(0.18, 0.94, 1.0), 0.48);

    var spec = key_tint * (key_spec_tight * 1.48 + key_spec_broad * 0.42);
    spec += mag_tint * (rim_spec_tight * 0.96 + rim_spec_broad * 0.30);
    spec += cyan_tint * (vortex_spec * 0.46 + vortex_ndotl * 0.22);
    spec *= spec_strength * brushed;

    let rim_highlight = mix(mat.highlight_metal.rgb, mat.rim_tint.rgb, 0.42) * rim_edge * rim_strength;

    var color = base_diffuse + env_term + spec + rim_highlight;
    color = min(color, vec3<f32>(1.85));

    let fog_t = clamp((dist - 760.0) / (2100.0 - 760.0), 0.0, 1.0);
    let fog_color = vec3<f32>(0.024, 0.012, 0.088);
    let final_rgb = mix(color, fog_color, fog_t * 0.72);

    return vec4<f32>(final_rgb, 1.0);
}
