struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var output: VertexOutput;
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0,  3.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0)
    );
    let pos = positions[vertex_index];
    output.position = vec4<f32>(pos, 0.0, 1.0);
    output.uv = pos * 0.5 + vec2<f32>(0.5);
    return output;
}

struct FakeFilterUniforms {
    f_hp_l: f32,
    f_lp_l: f32,
    f_hp_r: f32,
    f_lp_r: f32,
    res_lp_db_l: f32,
    res_hp_db_l: f32,
    res_lp_db_r: f32,
    res_hp_db_r: f32,
};

@group(0) @binding(0)
var<uniform> u: FakeFilterUniforms;
fn smooth_neg(x: f32, knee: f32) -> f32 {
    let k = max(knee, 1e-4);
    if (x <= -k) {
        return x;
    }
    if (x >= k) {
        return 0.0;
    }
    let t = x - k;
    return -(t * t) / (4.0 * k);
}

fn smin_db(a: f32, b: f32, smoothness_db: f32) -> f32 {
    let k = max(smoothness_db, 1e-4);
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - 0.25 * k * h * h;
}

fn bell_db(octaves_from_cutoff: f32, peak_db: f32, width_oct: f32) -> f32 {
    let x = octaves_from_cutoff / max(width_oct, 0.05);
    return peak_db * exp(-0.5 * x * x);
}

fn fake_hp_db(freq: f32, cutoff: f32, slope_db_per_oct: f32, res_db: f32, knee_oct: f32) -> f32 {
    let oct = log2(max(freq, 1.0) / max(cutoff, 1.0));
    let rolloff = smooth_neg(slope_db_per_oct * oct, slope_db_per_oct * knee_oct);
    let bump = bell_db(oct, res_db, 0.45);
    return rolloff + bump;
}

fn fake_lp_db(freq: f32, cutoff: f32, slope_db_per_oct: f32, res_db: f32, knee_oct: f32) -> f32 {
    let oct = log2(max(freq, 1.0) / max(cutoff, 1.0));
    let rolloff = smooth_neg(-slope_db_per_oct * oct, slope_db_per_oct * knee_oct);
    let bump = bell_db(oct, res_db, 0.45);
    return rolloff + bump;
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let f_min = 20.0;
    let f_max = 20000.0;
    let freq = f_min * exp2(uv.x * log2(f_max / f_min));

    let knee_oct = 0.35;
    let db_hp_l = fake_hp_db(freq, u.f_hp_l, 12.0, u.res_hp_db_l, knee_oct);
    let db_lp_l = fake_lp_db(freq, u.f_lp_l, 12.0, u.res_lp_db_l, knee_oct);
    
    let db_combined_l = smin_db(db_hp_l, db_lp_l, 4.0);
    
    let db_hp_r = fake_hp_db(freq, u.f_hp_r, 12.0, u.res_hp_db_r, knee_oct);
    let db_lp_r = fake_lp_db(freq, u.f_lp_r, 12.0, u.res_lp_db_r, knee_oct);

    let db_combined_r = smin_db(db_hp_r, db_lp_r, 4.0);

    let y_norm_l = clamp((db_combined_l + 60.0) / 72.0, 0.0, 1.0);
    let y_norm_r = clamp((db_combined_r + 60.0) / 72.0, 0.0, 1.0);

    let diff_l = uv.y - y_norm_l;
    let px_dist_l = abs(diff_l) / max(fwidth(diff_l), 1e-5);
    let line_alpha_l = 1.0 - smoothstep(0.5, 1.5, px_dist_l);

    let diff_r = uv.y - y_norm_r;
    let px_dist_r = abs(diff_r) / max(fwidth(diff_r), 1e-5);
    let line_alpha_r = 1.0 - smoothstep(0.5, 1.5, px_dist_r);

    let col_l = vec3<f32>(1.0, 214.0 / 255.0, 10.0 / 255.0);
    let col_r = vec3<f32>(0.0, 143.0 / 255.0, 186.0 / 255.0);

    let out_a = max(line_alpha_l, line_alpha_r);
    let denom = max(line_alpha_l + line_alpha_r, 1e-5);
    let out_rgb = (col_l * line_alpha_l + col_r * line_alpha_r) / denom;

    return vec4<f32>(out_rgb, out_a);
}