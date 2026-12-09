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

fn sample_cosmic_env(r: vec3<f32>, roughness: f32, warmth: f32) -> vec3<f32> {
    let ry = clamp(r.y, -1.0, 1.0);
    let az = atan2(r.z, r.x);
    let az_wave = 0.5 + 0.5 * sin(az * 2.0 + 0.65);
    let az_fine = 0.5 + 0.5 * cos(az * 3.0 - 1.1);

    let shadow_trough = mix(
        vec3<f32>(0.025, 0.032, 0.052),
        vec3<f32>(0.04, 0.025, 0.012),
        warmth,
    );
    let mid_band_col = mix(
        vec3<f32>(0.82, 0.90, 1.06),
        vec3<f32>(1.15, 0.78, 0.24),
        warmth,
    );
    let gleam_band_col = mix(
        vec3<f32>(1.38, 1.48, 1.66),
        vec3<f32>(1.65, 1.32, 0.68),
        warmth,
    );
    let key_spot_col = mix(
        vec3<f32>(1.88, 1.96, 2.12),
        vec3<f32>(2.10, 1.85, 1.25),
        warmth,
    );

    let band_sharp = mix(11.0, 2.8, roughness);
    let horizon_d = (ry - 0.04) * band_sharp;
    let horizon_band = exp(-(horizon_d * horizon_d)) * (0.56 + 0.44 * az_wave);
    let upper_band = smoothstep(0.06, 0.68, ry) * (0.46 + 0.54 * az_fine);
    let zenith_d = (ry - 0.42) * mix(9.5, 2.8, roughness);
    let zenith_streak = exp(-(zenith_d * zenith_d)) * (0.48 + 0.52 * az_wave);
    let lower_d = (ry + 0.52) * 3.6;
    let lower_bounce = exp(-(lower_d * lower_d)) * 0.28;

    var env = shadow_trough;
    env += mid_band_col * horizon_band * 1.10;
    env += mid_band_col * upper_band * 0.46;
    env += gleam_band_col * zenith_streak * 0.92;
    env += mix(vec3<f32>(0.18, 0.22, 0.30), vec3<f32>(0.36, 0.22, 0.06), warmth) * lower_bounce;

    let key_ref = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let fill_ref = normalize(vec3<f32>(0.62, 0.28, -0.58));
    let key_spot = pow(max(dot(r, key_ref), 0.0), mix(44.0, 8.0, roughness));
    let fill_spot = pow(max(dot(r, fill_ref), 0.0), mix(26.0, 6.0, roughness));
    env += key_spot_col * key_spot * 1.15;
    env += gleam_band_col * fill_spot * 0.55;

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

    let warmth = clamp((mat.base_metal.r - mat.base_metal.b) * 2.5, 0.0, 1.0);

    let ndotv = clamp(abs(dot(n, v)), 0.001, 1.0);
    let grazing = 1.0 - ndotv;
    let fresnel = pow(grazing, 4.0);
    let rim_edge = pow(grazing, 2.8);

    let brushed = 0.93 + 0.07 * sin(in.uv.y * 62.83185 + in.uv.x * 12.56637);
    let eff_rough = clamp(roughness * (1.06 - 0.12 * brushed), 0.06, 0.92);

    let refl = reflect(-v, n);
    let env_raw = sample_cosmic_env(refl, eff_rough, warmth);
    let conductor_tint = mix(mat.base_metal.rgb, mat.highlight_metal.rgb, 0.28 + 0.72 * fresnel);

    let key_dir = normalize(vec3<f32>(-0.55, 0.70, 0.45));
    let back_dir = normalize(vec3<f32>(0.68, 0.18, -0.71));

    let key_ndotl = max(dot(n, key_dir), 0.0);
    let back_ndotl = max(dot(n, back_dir), 0.0);

    let key_half = normalize(key_dir + v);
    let back_half = normalize(back_dir + v);

    let tight_exp = mix(156.0, 22.0, eff_rough);
    let broad_exp = mix(28.0, 6.0, eff_rough);

    let key_spec_tight = pow(max(dot(n, key_half), 0.0), tight_exp);
    let key_spec_broad = pow(max(dot(n, key_half), 0.0), broad_exp);
    let back_spec_tight = pow(max(dot(n, back_half), 0.0), tight_exp * 0.70);
    let back_spec_broad = pow(max(dot(n, back_half), 0.0), broad_exp * 0.75);

    let crevice_ao = 0.24 + 0.76 * clamp(ndotv * 0.55 + key_ndotl * 0.65 + 0.12, 0.0, 1.0);
    let base_diffuse = mat.base_metal.rgb * (0.045 + 0.14 * key_ndotl + 0.05 * back_ndotl) * crevice_ao;

    let env_term = env_raw * conductor_tint * env_strength * brushed * (0.40 + 0.60 * crevice_ao);

    let white_gold = mix(
        vec3<f32>(1.88, 1.96, 2.10),
        vec3<f32>(2.10, 1.85, 1.25),
        warmth,
    );
    let champagne = mix(
        vec3<f32>(1.20, 1.32, 1.50),
        vec3<f32>(1.65, 1.32, 0.68),
        warmth,
    );

    var spec = white_gold * (key_spec_tight * 1.15 + key_spec_broad * 0.32);
    spec += champagne * (back_spec_tight * 0.58 + back_spec_broad * 0.20);
    spec *= spec_strength * brushed;

    let rim_highlight = mix(mat.highlight_metal.rgb, mat.rim_tint.rgb, 0.35) * rim_edge * rim_strength;
    let cool_back_whisper = vec3<f32>(0.42, 0.68, 0.96) * pow(grazing, 3.6) * back_ndotl * 0.08;

    var color = base_diffuse + env_term + spec + rim_highlight + cool_back_whisper;
    color = min(color, vec3<f32>(2.15));

    let fog_t = clamp((dist - 760.0) / (2100.0 - 760.0), 0.0, 1.0);
    let fog_color = vec3<f32>(0.024, 0.012, 0.088);
    let final_rgb = mix(color, fog_color, fog_t * 0.72);

    return vec4<f32>(final_rgb, 1.0);
}
