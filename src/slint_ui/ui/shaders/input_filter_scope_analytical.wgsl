struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32
) -> VertexOutput {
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

struct InputFilterScopeUniforms {
    high_l: vec4<f32>,
    low_l: vec4<f32>,
    high_r: vec4<f32>,
    low_r: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> imm: InputFilterScopeUniforms;
const TWO_PI: f32 = 6.283185307179586;

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(
        a.x * b.x - a.y * b.y,
        a.x * b.y + a.y * b.x
    );
}

fn cdiv(num: vec2<f32>, den: vec2<f32>) -> vec2<f32> {
    let denom = dot(den, den);
    return vec2<f32>(
        (num.x * den.x + num.y * den.y) / denom,
        (num.y * den.x - num.x * den.y) / denom
    );
}

fn eval_h(
    freq: f32,
    sample_rate: f32,
    b0: f32, b1: f32, b2: f32,
    a0: f32, a1: f32, a2: f32
) -> vec2<f32> {
    let w = TWO_PI * freq / sample_rate;

    // z^-1 = cos(w) - j*sin(w)
    let z_inv1 = vec2<f32>(cos(w), -sin(w));
    // z^-2 = cos(2w) - j*sin(2w)
    let z_inv2 = cmul(z_inv1, z_inv1);

    let num = vec2<f32>(b0, 0.0) + b1 * z_inv1 + b2 * z_inv2;
    let den = vec2<f32>(a0, 0.0) + a1 * z_inv1 + a2 * z_inv2;

    return cdiv(num, den);
}

fn eval_svf_hp_complex(freq: f32, sample_rate: f32, coeffs: vec4<f32>) -> vec2<f32> {
    let g0 = coeffs.x;
    let g1 = coeffs.y;
    let g2 = coeffs.z;
    let k  = coeffs.w;

    let w = TWO_PI * freq / sample_rate;
    let z_inv = vec2<f32>(cos(w), -sin(w));
    let one = vec2<f32>(1.0, 0.0);

    // delta = 2 * z^-1 / (1 - z^-1)
    let delta = cdiv(2.0 * z_inv, one - z_inv);
    let delta2 = cmul(delta, delta);
    let one_plus_delta = one + delta;

    let alpha = g0 * g0 - g1 * g2;
    let beta = g2 - g1;
    let denom = one + beta * delta + alpha * delta2;

    // H_bp = g0 * (1 + delta) / denom
    let h_bp = cdiv(g0 * one_plus_delta, denom);

    // H_lp = (1 + delta) * (g2 + alpha * delta) / denom
    let h_lp = cdiv(cmul(one_plus_delta, vec2<f32>(g2, 0.0) + alpha * delta), denom);

    // H_hp = 1 - k * H_bp - H_lp
    return one - k * h_bp - h_lp;
}

fn eval_svf_lp_complex(freq: f32, sample_rate: f32, coeffs: vec4<f32>) -> vec2<f32> {
    let g0 = coeffs.x;
    let g1 = coeffs.y;
    let g2 = coeffs.z;

    let w = TWO_PI * freq / sample_rate;
    let z_inv = vec2<f32>(cos(w), -sin(w));
    let one = vec2<f32>(1.0, 0.0);

    // delta = 2 * z^-1 / (1 - z^-1)
    let delta = cdiv(2.0 * z_inv, one - z_inv);
    let delta2 = cmul(delta, delta);
    let one_plus_delta = one + delta;

    let alpha = g0 * g0 - g1 * g2;
    let beta = g2 - g1;
    let denom = one + beta * delta + alpha * delta2;

    // H_lp = (1 + delta) * (g2 + alpha * delta) / denom
    let num = cmul(one_plus_delta, vec2<f32>(g2, 0.0) + alpha * delta);
    return cdiv(num, denom);
}

fn mag_to_db(mag: f32) -> f32 {
    return 20.0 * log2(max(mag, 1e-12)) / log2(10.0);
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let sample_rate = 44100.;
    let f_min = 20.0;
    let f_max = 20000.0;
    let freq = f_min * exp2(uv.x * log2(f_max / f_min));

    let h_hp_l = eval_svf_hp_complex(freq, sample_rate, imm.high_l);
    let db_high_l = mag_to_db(length(h_hp_l));

    let h_low_l = eval_svf_lp_complex(freq, sample_rate, imm.low_l);
    let db_low_l = mag_to_db(length(h_low_l));

    let h_hp_r = eval_svf_hp_complex(freq, sample_rate, imm.high_r);
    let db_high_r = mag_to_db(length(h_hp_r));

    let h_low_r = eval_svf_lp_complex(freq, sample_rate, imm.low_r);
    let db_low_r = mag_to_db(length(h_low_l));

    let y_norm = clamp((db_high_l + 60.0) / 72.0, 0.0, 1.0); 
    let y_norm_low = clamp((db_low_l + 60.0) / 72.0, 0.0, 1.0); 

    let y_norm_combined = min(y_norm, y_norm_low);
    let dist = abs(uv.y - y_norm_combined);
    let line_alpha = 1.0 - smoothstep(0.0, 0.05, dist);
    return vec4<f32>(1.,1.,1., line_alpha);
}
