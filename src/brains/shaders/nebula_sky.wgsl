struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
};

struct NebulaSkyUniform {
    deep_color: vec4<f32>,
    nebula_violet: vec4<f32>,
    nebula_cyan: vec4<f32>,
    nebula_magenta: vec4<f32>,
    params: vec4<f32>,
};

@group(3) @binding(0) var<uniform> mat: NebulaSkyUniform;

fn hash31(p_in: vec3<f32>) -> f32 {
    var p = fract(p_in * 0.1031);
    p += vec3<f32>(dot(p, p.zyx + vec3<f32>(31.32)));
    return fract((p.x + p.y) * p.z);
}

fn hash33(p_in: vec3<f32>) -> vec3<f32> {
    var p = fract(p_in * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += vec3<f32>(dot(p, p.yxz + vec3<f32>(33.33)));
    return fract((p.xxy + p.yxx) * p.zyx);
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

    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);

    return mix(nxy0, nxy1, u.z);
}

fn fbm4(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        sum += amp * value_noise3(p);
        p = p * 2.03 + vec3<f32>(13.7, 7.3, 19.1);
        amp *= 0.5;
    }
    return sum;
}

fn fbm5(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 5; i = i + 1) {
        sum += amp * value_noise3(p);
        p = p * 2.04 + vec3<f32>(9.2, 17.4, 5.8);
        amp *= 0.5;
    }
    return sum;
}

fn star_tint(selector: f32) -> vec3<f32> {
    if selector < 0.35 {
        return vec3<f32>(0.92, 0.96, 1.0);
    }
    if selector < 0.65 {
        return vec3<f32>(0.58, 0.88, 1.0);
    }
    if selector < 0.85 {
        return vec3<f32>(1.0, 0.90, 0.68);
    }
    return vec3<f32>(0.84, 0.66, 1.0);
}

fn star_layer(dir: vec3<f32>, scale: f32, threshold: f32, radius: f32, peak: f32) -> vec3<f32> {
    let p = dir * scale;
    let cell = floor(p);
    let f = fract(p);

    let rnd = hash31(cell + vec3<f32>(17.3, 41.7, 9.1));
    if rnd <= threshold {
        return vec3<f32>(0.0);
    }

    let h = hash33(cell);
    let center = vec3<f32>(0.22) + h * 0.56;
    let dist = length(f - center);
    let falloff = smoothstep(radius, 0.0, dist);
    let pinpoint = falloff * falloff * falloff;
    let rank = (rnd - threshold) / (1.0 - threshold);
    let brightness = mix(0.32, peak, rank * rank);
    return star_tint(h.z) * pinpoint * brightness;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz);
    let star_intensity = mat.params.x;
    let nebula_contrast = mat.params.y;
    let vortex_glow = mat.params.z;
    let phase = mat.params.w;

    let warp_a = fbm4(dir * 2.2 + vec3<f32>(phase * 0.05, 0.0, 0.0));
    let warp_b = fbm4(dir * 2.2 + vec3<f32>(5.2, 1.3, 2.8));
    let warp_c = fbm4(dir * 2.2 + vec3<f32>(1.7, 9.2, 4.1));
    let warp = vec3<f32>(warp_a, warp_b, warp_c);

    let cloud_base = fbm5(dir * 2.7 + warp * 1.32);
    let cloud_detail = fbm5(dir * 6.2 - warp * 1.05);
    let fine_filaments = fbm4(dir * 11.4 + warp * 0.9);
    let ridge = pow(max(0.0, 1.0 - abs(cloud_detail * 2.0 - 1.0)), 2.8);
    let fine_ridge = pow(max(0.0, 1.0 - abs(fine_filaments * 2.0 - 1.0)), 3.4);

    let band_normal = normalize(vec3<f32>(0.34, 0.86, 0.38));
    let band_offset = abs(dot(dir, band_normal) + (warp.x - 0.5) * 0.30);
    let galactic_band = exp(-band_offset * band_offset * 7.8);

    let violet_mask = pow(smoothstep(0.32, 0.86, cloud_base), nebula_contrast)
        * (0.28 + 0.72 * galactic_band)
        * (0.72 + 0.48 * ridge);
    let sapphire_cloud = pow(
        smoothstep(0.38, 0.84, fbm5(dir * 3.4 - warp * 1.1 + vec3<f32>(2.4, -1.8, 3.3))),
        1.75,
    ) * (0.30 + 0.70 * galactic_band);
    let magenta_mask = (ridge * 0.75 + fine_ridge * 0.45)
        * smoothstep(0.42, 0.84, cloud_base)
        * (0.24 + 0.76 * galactic_band);
    let ambient_cyan_mask = (ridge * 0.65 + fine_ridge * 0.35)
        * smoothstep(0.54, 0.88, fbm4(dir * 4.2 + vec3<f32>(3.1, -2.4, 1.9)))
        * (0.14 + 0.56 * galactic_band);

    let vortex_dir = normalize(vec3<f32>(0.0, -0.36, -0.933));
    let vortex_up = vec3<f32>(0.0, 1.0, 0.0);
    let vx = normalize(cross(vortex_up, vortex_dir));
    let vy = cross(vortex_dir, vx);
    let angle = atan2(dot(dir, vy), dot(dir, vx));
    let radial = acos(clamp(dot(dir, vortex_dir), -1.0, 1.0));
    let spiral_phase = angle * 2.0 + radial * 12.0;
    let spiral_arms = 0.5 + 0.5 * sin(spiral_phase + (warp.x - 0.5) * 2.8);
    let swirl_coord = vec3<f32>(
        cos(angle + radial * 5.5) * 2.0,
        sin(angle + radial * 5.5) * 2.0,
        radial * 4.0,
    );
    let swirl = fbm4(swirl_coord + warp * 0.35);
    let vortex_halo = exp(-radial * radial * 11.0) * (0.32 + 0.68 * swirl * (0.60 + 0.40 * spiral_arms));
    let cyan_vortex = vortex_halo * 0.48 * vortex_glow;

    let dust_macro = smoothstep(0.38, 0.70, fbm5(dir * 5.2 + warp * 0.85));
    let dust_crisp = smoothstep(0.44, 0.72, fbm5(dir * 9.8 - warp * 0.95));
    let dust_lane = clamp(
        (dust_macro * 0.58 + dust_crisp * 0.42) * (0.30 + 0.70 * galactic_band),
        0.0,
        0.88,
    );

    let view_focus = clamp(dot(dir, vortex_dir), -1.0, 1.0);
    let sky_vignette = mix(0.68, 1.12, smoothstep(-0.25, 0.82, view_focus));

    let sapphire_tint = vec3<f32>(0.010, 0.044, 0.21);
    var cloud_rgb = mat.deep_color.rgb;
    cloud_rgb += mat.nebula_violet.rgb * violet_mask * 1.38;
    cloud_rgb += sapphire_tint * sapphire_cloud * 1.28;
    cloud_rgb += mat.nebula_magenta.rgb * magenta_mask * 1.32;
    cloud_rgb += mat.nebula_cyan.rgb * (ambient_cyan_mask * 0.44 + cyan_vortex * 1.12);
    cloud_rgb *= (1.0 - dust_lane) * sky_vignette;

    let floor_band = smoothstep(-0.15, -0.58, dir.y);
    let floor_wisps = fbm4(dir * 3.8 + warp * 0.75 + vec3<f32>(1.4, -2.2, 0.9));
    let floor_filaments = fbm4(dir * 7.4 - warp * 0.55 + vec3<f32>(4.1, 0.8, 2.7));
    let floor_mist_density = floor_band
        * (0.45 + 0.55 * smoothstep(0.26, 0.82, floor_wisps))
        * (0.70 + 0.30 * floor_filaments);
    let floor_indigo = vec3<f32>(0.018, 0.024, 0.092);
    let floor_teal = vec3<f32>(0.012, 0.078, 0.132);
    let floor_mist_color = mix(floor_indigo, floor_teal, smoothstep(0.32, 0.76, floor_filaments));
    cloud_rgb += floor_mist_color * floor_mist_density * 1.18;

    cloud_rgb = min(cloud_rgb, vec3<f32>(0.64));

    let hero_stars = star_layer(dir, 145.0, 0.962, 0.19, 1.52);
    let mid_stars = star_layer(dir, 300.0, 0.945, 0.17, 1.12);
    let band_stars = star_layer(dir, 460.0, 0.930, 0.15, 0.82) * (0.28 + 0.72 * galactic_band);
    let stars = (hero_stars + mid_stars + band_stars) * star_intensity;

    let color = cloud_rgb + min(stars, vec3<f32>(1.52));
    return vec4<f32>(color, 1.0);
}
