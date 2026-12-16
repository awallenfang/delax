use crate::delay_engine::jump_builder::{Jump, JumpSegment, Portal};
use crate::filters::simper::SimperSinCoeffs;
use crate::slint_ui::channels::{Channels, Heads};
use crate::slint_ui::transport::FRAME_STORE;

pub use crate::slint_ui::channels::BufferChannel;

pub const UI_BUFFER_SIZE: usize = 128;
pub const EDITOR_VIS_SIZE: usize = UI_BUFFER_SIZE * 4;
pub const WAVE_DECIM: u32 = 256;
pub const SPEC_DECIM: u32 = 8;
pub const EDITOR_CHUNK_SAMPLES: usize = 64;
pub const SPECTRUM_RAW_SIZE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputFilterCoeffs {
    pub high_l: SimperSinCoeffs,
    pub low_l: SimperSinCoeffs,
    pub high_r: SimperSinCoeffs,
    pub low_r: SimperSinCoeffs,
}

/// Cutoffs (Hz) and resonance peaks (dB) of the input high/low pass filters.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputFilterCutoffs {
    pub high_l: f32,
    pub low_l: f32,
    pub high_r: f32,
    pub low_r: f32,
    pub res_high_l: f32,
    pub res_low_l: f32,
    pub res_high_r: f32,
    pub res_low_r: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiFrame {
    pub meters_in: Channels<f32>,
    pub meters_out: Channels<f32>,
    pub heads: Channels<Heads>,
    pub feedback: Channels<f32>,
    pub decay: Channels<f32>,
    pub bpm: f32,
    pub clamped: Channels<bool>,
    pub active_len: Channels<usize>,
    pub input_filter_coeffs: InputFilterCoeffs,
    pub input_filter_cutoffs: InputFilterCutoffs,
}

impl Default for UiFrame {
    fn default() -> Self {
        Self {
            meters_in: Channels::default(),
            meters_out: Channels::default(),
            heads: Channels::default(),
            feedback: Channels::default(),
            decay: Channels::default(),
            bpm: 120.,
            clamped: Channels::default(),
            active_len: Channels::default(),
            input_filter_coeffs: InputFilterCoeffs::default(),
            input_filter_cutoffs: InputFilterCutoffs::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct JumpChannelState {
    pub read: Vec<Jump>,
    pub write: Vec<Jump>,
    pub read_segments: Vec<JumpSegment>,
    pub write_segments: Vec<JumpSegment>,
    pub read_portals: Vec<Option<Portal>>,
}

#[derive(Debug, Clone, Default)]
pub struct JumpSnapshot {
    pub channels: Channels<JumpChannelState>,
    pub version: u64,
}

#[derive(Debug, Clone)]
pub struct WaveSnapshot {
    pub dry: [f32; UI_BUFFER_SIZE],
    pub wet: [f32; UI_BUFFER_SIZE],
}

impl Default for WaveSnapshot {
    fn default() -> Self {
        Self {
            dry: [0.; UI_BUFFER_SIZE],
            wet: [0.; UI_BUFFER_SIZE],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpectrumRaw {
    pub samples: [f32; SPECTRUM_RAW_SIZE],
}

impl Default for SpectrumRaw {
    fn default() -> Self {
        Self {
            samples: [0.; SPECTRUM_RAW_SIZE],
        }
    }
}

#[derive(Debug, Clone)]
pub struct EditorSnapshot {
    pub levels_l: [f32; EDITOR_VIS_SIZE],
    pub levels_r: [f32; EDITOR_VIS_SIZE],
}

impl Default for EditorSnapshot {
    fn default() -> Self {
        Self {
            levels_l: [0.; EDITOR_VIS_SIZE],
            levels_r: [0.; EDITOR_VIS_SIZE],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FrameReads {
    pub frame: UiFrame,
    pub wave: WaveSnapshot,
    pub spectrum_raw: Option<SpectrumRaw>,
    pub editor: EditorSnapshot,
    pub jumps: Option<JumpSnapshot>,
}

impl FrameReads {
    pub fn read() -> Self {
        FRAME_STORE.with_store(|map| {
            macro_rules! take {
                ($t:ty) => {
                    map.get_mut::<triple_buffer::Output<$t>>()
                        .map(|output| output.read().clone())
                };
            }
            Self {
                frame: take!(UiFrame).unwrap_or_default(),
                wave: take!(WaveSnapshot).unwrap_or_default(),
                spectrum_raw: take!(SpectrumRaw),
                editor: take!(EditorSnapshot).unwrap_or_default(),
                jumps: take!(JumpSnapshot),
            }
        })
    }
}
