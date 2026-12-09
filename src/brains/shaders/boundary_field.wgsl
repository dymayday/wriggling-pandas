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

struct BoundaryFieldUniform {
    cool_color: vec4<f32>,
    hot_color: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: ViewUniform;
@group(3) @binding(0) var<uniform> mat: BoundaryFieldUniform;

fn hex_edge_distance(uv: vec2<f32>) -> f32 {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = uv - r * floor(uv / r) - h;
    let b = (uv - h) - r * floor((uv - h) / r) - h;
    let gv = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(gv);
    let d = max(dot(q, normalize(r)), q.x);
    return 0.5 - d;
}

fn triplanar_hex_lines(unit_pos: vec3<f32>, scale: f32) -> f32 {
    let w_raw = pow(abs(unit_pos), vec3<f32>(5.0));
    let w = w_raw / max(w_raw.x + w_raw.y + w_raw.z, 0.0001);

    let dx = hex_edge_distance(unit_pos.yz * scale);
    let dy = hex_edge_distance(unit_pos.xz * scale);
    let dz = hex_edge_distance(unit_pos.xy * scale);

    let lx = smoothstep(0.058, 0.012, dx);
    let ly = smoothstep(0.058, 0.012, dy);
    let lz = smoothstep(0.058, 0.012, dz);

    return lx * w.x + ly * w.y + lz * w.z;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);

    let shrink_progress = clamp(mat.params.x, 0.0, 1.0);
    let time = mat.params.y;
    let hex_scale = mat.params.z;
    let rim_opacity = mat.params.w;

    let ndotv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let grazing = 1.0 - ndotv;
    let fresnel = pow(grazing, 5.8);
    let edge_sharp = pow(grazing, 11.0);
    let rim_mask = smoothstep(0.58, 0.88, grazing);

    let unit_pos = normalize(in.world_position.xyz);
    let hex_line = triplanar_hex_lines(unit_pos, hex_scale * 0.55);

    let scan = pow(0.5 + 0.5 * sin(unit_pos.y * 18.0 - time * 1.4), 8.0);
    let equator = exp(-unit_pos.y * unit_pos.y * 64.0) * 0.04;

    let field_color = mix(mat.cool_color.rgb, mat.hot_color.rgb, shrink_progress);
    let lattice = fresnel * rim_mask * (0.82 * hex_line + 0.10 * scan + equator);
    let silhouette = edge_sharp * 0.68;

    let rgb = field_color * (lattice + silhouette) * rim_opacity;
    return vec4<f32>(rgb, 0.0);
}
