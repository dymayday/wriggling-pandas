struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct PortalVortexUniform {
    core_color: vec4<f32>,
    outer_color: vec4<f32>,
    accent_color: vec4<f32>,
    params: vec4<f32>,
};

@group(3) @binding(0) var<uniform> mat: PortalVortexUniform;

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p += vec2<f32>(dot(p, p + vec2<f32>(45.32)));
    return fract(p.x * p.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec2<f32>(3.0) - 2.0 * f);

    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));

    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm4(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        sum += amp * noise2(p);
        p = mat2x2<f32>(1.62, 1.22, -1.22, 1.62) * p + vec2<f32>(7.3, 11.7);
        amp *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * 2.0 - vec2<f32>(1.0);
    let r = length(p);
    if r >= 0.995 {
        return vec4<f32>(0.0);
    }

    let time = mat.params.x;
    let arms = mat.params.y;
    let core_boost = mat.params.z;
    let opacity = mat.params.w;

    let theta = atan2(p.y, p.x);
    let log_r = log(max(r, 0.032));

    let twist = 5.4 * (1.0 - r * 0.45) - time * 0.65;
    let ca = cos(twist);
    let sa = sin(twist);
    let rot_p = vec2<f32>(p.x * ca - p.y * sa, p.x * sa + p.y * ca);

    let turb_a = fbm4(rot_p * 3.4 + vec2<f32>(time * 0.18, -time * 0.12));
    let turb_b = fbm4(rot_p * 6.8 - vec2<f32>(time * 0.25, time * 0.16));

    let phase1 = theta * arms + log_r * 6.2 - time * 1.1 + (turb_a - 0.5) * 2.4;
    let phase2 = theta * (arms + 2.0) + log_r * 9.0 - time * 0.72 + (turb_b - 0.5) * 2.0;

    let spiral1 = pow(0.5 + 0.5 * sin(phase1), 2.4);
    let spiral2 = pow(0.5 + 0.5 * sin(phase2), 3.6);
    let filament = pow(max(0.0, 1.0 - abs(turb_b * 2.0 - 1.0)), 3.0);

    let outer_fade = pow(smoothstep(0.985, 0.10, r), 1.45);
    let mid_d = (r - 0.34) * 3.4;
    let mid_ring = exp(-(mid_d * mid_d));
    let inner_eye = exp(-r * r * 19.0);
    let core_spark = exp(-r * r * 72.0);

    let plasma = (spiral1 * 0.68 + spiral2 * 0.44 + filament * 0.36) * (0.35 + 0.65 * turb_a);
    let radial_mix = smoothstep(0.08, 0.86, r);

    var rgb = mix(mat.core_color.rgb, mat.outer_color.rgb, radial_mix) * (0.28 + 1.12 * plasma) * outer_fade;
    rgb += mat.accent_color.rgb * (spiral2 * 0.55 + filament * 0.45) * smoothstep(0.22, 0.82, r) * outer_fade;
    rgb += mat.core_color.rgb * (inner_eye * 0.52 + mid_ring * spiral1 * 0.48) * core_boost;
    rgb += vec3<f32>(0.42, 0.92, 0.98) * core_spark * core_boost * 0.34;

    let final_rgb = min(rgb * opacity, vec3<f32>(0.95, 1.48, 1.65));
    return vec4<f32>(final_rgb, 0.0);
}
