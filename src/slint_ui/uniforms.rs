use crate::slint_ui::elements::EditorChannel;
use crate::slint_ui::frames::{
    EDITOR_VIS_SIZE, InputFilterCoeffs, InputFilterCutoffs, UI_BUFFER_SIZE,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SpectrumUniforms {
    pub levels: [f32; 32],
    pub primary_col: [f32; 4],
}
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct DoubleBufferUniforms {
    pub levels_dry: [[f32; 4]; UI_BUFFER_SIZE / 4],
    pub levels_wet: [[f32; 4]; UI_BUFFER_SIZE / 4],
    pub primary_col: [f32; 4],
    pub secondary_col: [f32; 4],
    pub params: [f32; 4],
}
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BufferUniforms {
    pub levels: [[f32; 4]; EDITOR_VIS_SIZE / 4],
    pub col: [f32; 4],
    pub params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct DecayUniforms {
    pub feedback: [f32; 2],
    pub time_s: [f32; 2],
    pub flags: [f32; 4],
    pub color_primary: [f32; 4],
    pub color_secondary: [f32; 4],
    pub grid: [f32; 4],
}

/// Uniform layout of `input_filter_scope_nice.wgsl`.
///
/// Field order must match `FakeFilterUniforms` in the shader exactly.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct InputFilterScopeUniforms {
    pub f_hp_l: f32,
    pub f_lp_l: f32,
    pub f_hp_r: f32,
    pub f_lp_r: f32,
    pub res_lp_db_l: f32,
    pub res_hp_db_l: f32,
    pub res_lp_db_r: f32,
    pub res_hp_db_r: f32,
}

/// Uniform layout of `input_filter_scope_analytical.wgsl`.
///
/// Kept for when the analytical filter visualization is hooked up again.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct AnalyticalInputFilterScopeUniforms {
    pub high_l: [f32; 4],
    pub low_l: [f32; 4],
    pub high_r: [f32; 4],
    pub low_r: [f32; 4],
}

pub fn input_filter_scope_uniform(cutoffs: &InputFilterCutoffs) -> InputFilterScopeUniforms {
    InputFilterScopeUniforms {
        f_hp_l: cutoffs.high_l,
        f_lp_l: cutoffs.low_l,
        f_hp_r: cutoffs.high_r,
        f_lp_r: cutoffs.low_r,
        res_lp_db_l: cutoffs.res_low_l,
        res_hp_db_l: cutoffs.res_high_l,
        res_lp_db_r: cutoffs.res_low_r,
        res_hp_db_r: cutoffs.res_high_r,
    }
}

#[allow(dead_code)]
pub fn analytical_input_filter_scope_uniform(
    coeffs: &InputFilterCoeffs,
) -> AnalyticalInputFilterScopeUniforms {
    AnalyticalInputFilterScopeUniforms {
        high_l: coeffs.high_l.as_array(),
        low_l: coeffs.low_l.as_array(),
        high_r: coeffs.high_r.as_array(),
        low_r: coeffs.low_r.as_array(),
    }
}

pub fn spectrum_uniform(levels: [f32; 32]) -> SpectrumUniforms {
    SpectrumUniforms {
        levels,
        primary_col: [1.0, 0.6724, 0.003, 1.0],
    }
}

pub fn buffer_uniform(
    dry: &[f32; UI_BUFFER_SIZE],
    wet: &[f32; UI_BUFFER_SIZE],
    wetness: f32,
) -> DoubleBufferUniforms {
    let mut levels_dry = [[0.0f32; 4]; UI_BUFFER_SIZE / 4];
    let mut levels_wet = [[0.0f32; 4]; UI_BUFFER_SIZE / 4];
    for i in 0..UI_BUFFER_SIZE / 4 {
        levels_dry[i] = [dry[i * 4], dry[i * 4 + 1], dry[i * 4 + 2], dry[i * 4 + 3]];
        levels_wet[i] = [wet[i * 4], wet[i * 4 + 1], wet[i * 4 + 2], wet[i * 4 + 3]];
    }
    DoubleBufferUniforms {
        levels_dry,
        levels_wet,
        primary_col: [1.0, 214. / 255., 10. / 256., 0.5],
        secondary_col: [0.0, 143. / 256., 186. / 256., 0.5],
        params: [wetness, 0., 0., 0.],
    }
}

pub fn editor_buffer_uniform(
    src: &[f32; EDITOR_VIS_SIZE],
    channel: EditorChannel,
) -> BufferUniforms {
    let col = match channel {
        EditorChannel::Left => [1.0, 214. / 255., 10. / 256., 0.5],
        EditorChannel::Right => [0.0, 143. / 255., 186. / 256., 0.5],
    };
    let mut levels = [[0.0f32; 4]; EDITOR_VIS_SIZE / 4];
    for i in 0..EDITOR_VIS_SIZE / 4 {
        levels[i] = [src[i * 4], src[i * 4 + 1], src[i * 4 + 2], src[i * 4 + 3]];
    }
    BufferUniforms {
        levels,
        col,
        params: [0.5, 0., 0., 0.],
    }
}

pub fn decay_uniform(
    feedback: [f32; 2],
    time_s: [f32; 2],
    bpm: f32,
    flags: [f32; 4],
) -> DecayUniforms {
    DecayUniforms {
        feedback,
        time_s,
        flags,
        color_primary: [1.0, 214. / 255., 10. / 255., 0.5],
        color_secondary: [0.0, 143. / 255., 186. / 255., 0.5],
        grid: [240.0 / bpm.max(1.0), 0.0, 0.0, 0.0],
    }
}
