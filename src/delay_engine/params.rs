use nice_plug::prelude::*;

use crate::delay_engine::{delay_time_from_bpm_and_16th, engine::MAX_DELAY_SECS};

#[derive(Enum, PartialEq)]
pub enum DelayMode {
    Mono,
    Stereo,
    PingPong,
}

#[derive(Enum, PartialEq, Clone, Copy)]
pub enum NoteDiv {
    Sixteenth,
    Eighth,
    Quarter,
    Half,
}
#[derive(Enum, PartialEq, Clone, Copy)]
pub enum HeadSync {
    Off,
    Song,
}

impl NoteDiv {
    pub fn factor(self) -> f32 {
        match self {
            NoteDiv::Sixteenth => 1.0,
            NoteDiv::Eighth => 2.0,
            NoteDiv::Quarter => 4.0,
            NoteDiv::Half => 8.0,
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            NoteDiv::Sixteenth => "16th",
            NoteDiv::Eighth => "8th",
            NoteDiv::Quarter => "1/4",
            NoteDiv::Half => "1/2",
        }
    }
    pub fn from_factor(f: f32) -> Self {
        if f < 1.5 {
            NoteDiv::Sixteenth
        } else if f < 3.0 {
            NoteDiv::Eighth
        } else if f < 6.0 {
            NoteDiv::Quarter
        } else {
            NoteDiv::Half
        }
    }
    pub fn from_norm(norm: f32) -> Self {
        if norm < 0.166 {
            NoteDiv::Sixteenth
        } else if norm < 0.5 {
            NoteDiv::Eighth
        } else if norm < 0.833 {
            NoteDiv::Quarter
        } else {
            NoteDiv::Half
        }
    }
    pub fn to_norm(self) -> f32 {
        match self {
            NoteDiv::Sixteenth => 0.0,
            NoteDiv::Eighth => 0.333_333_34,
            NoteDiv::Quarter => 0.666_666_7,
            NoteDiv::Half => 1.0,
        }
    }
    pub fn to_norm_factor(f: f32) -> f32 {
        Self::from_factor(f).to_norm()
    }
}

fn note_param(name: &'static str, default: f32, max: f32, step: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0., max })
        .with_step_size(step)
        .with_smoother(SmoothingStyle::Linear(50.0))
        .with_unit(" 16th")
        .with_value_to_string(formatters::v2s_f32_rounded(0))
}

fn delay_len_param(name: &'static str) -> FloatParam {
    FloatParam::new(
        name,
        500.,
        FloatRange::Skewed {
            min: 0.,
            max: 5000.,
            factor: 0.5,
        },
    )
    .with_smoother(SmoothingStyle::Linear(50.0))
    .with_unit(" ms")
    .with_value_to_string(formatters::v2s_f32_rounded(1))
}

fn buffer_len_param(name: &'static str) -> FloatParam {
    FloatParam::new(
        name,
        5.,
        FloatRange::Linear {
            min: crate::MIN_BUFFER_SECS,
            max: MAX_DELAY_SECS,
        },
    )
    .with_unit(" s")
    .with_value_to_string(formatters::v2s_f32_rounded(1))
}

pub struct BpmSyncIds {
    pub len: &'static str,
    pub note: &'static str,
    pub bound: &'static str,
    pub div: &'static str,
}

pub struct BpmSyncTime {
    pub len: FloatParam,
    pub note: FloatParam,
    pub bound: BoolParam,
    pub div: EnumParam<NoteDiv>,
    ids: BpmSyncIds,
}

impl BpmSyncTime {
    pub fn new(ids: BpmSyncIds, len: FloatParam) -> Self {
        Self {
            len,
            note: note_param("Note", 2., 8., 0.5),
            bound: BoolParam::new("BPM Bound", false),
            div: EnumParam::new("Div", NoteDiv::Sixteenth),
            ids,
        }
    }

    pub fn with_note(mut self, note: FloatParam) -> Self {
        self.note = note;
        self
    }

    pub fn with_bound(mut self, bound: BoolParam) -> Self {
        self.bound = bound;
        self
    }

    pub fn with_div(mut self, div: EnumParam<NoteDiv>) -> Self {
        self.div = div;
        self
    }

    pub fn effective_ms(&self, bpm: f32) -> f32 {
        let len_ms = self.len.smoothed.next();
        let note_count = self.note.smoothed.next();
        if self.bound.value() {
            delay_time_from_bpm_and_16th(note_count * self.div.value().factor(), bpm)
        } else {
            len_ms
        }
    }

    /// Effective duration in seconds
    pub fn effective_secs(&self, bpm: f32) -> f32 {
        if self.bound.value() {
            let note_count = self.note.value();
            delay_time_from_bpm_and_16th(note_count * self.div.value().factor(), bpm) / 1000.0
        } else {
            self.len.value()
        }
    }
}

unsafe impl Params for BpmSyncTime {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        vec![
            (self.ids.len.to_string(), self.len.as_ptr(), String::new()),
            (self.ids.note.to_string(), self.note.as_ptr(), String::new()),
            (
                self.ids.bound.to_string(),
                self.bound.as_ptr(),
                String::new(),
            ),
            (self.ids.div.to_string(), self.div.as_ptr(), String::new()),
        ]
    }
}

#[derive(Params)]
pub struct EngineParams {
    #[nested]
    pub delay_l: BpmSyncTime,
    #[nested]
    pub delay_r: BpmSyncTime,
    #[nested]
    pub buffer_l: BpmSyncTime,
    #[nested]
    pub buffer_r: BpmSyncTime,
    #[id = "feedback_l"]
    pub feedback_l: FloatParam,
    #[id = "feedback_r"]
    pub feedback_r: FloatParam,
    #[id = "stereo"]
    pub stereo_delay: EnumParam<DelayMode>,
    #[id = "head_sync"]
    pub head_sync: EnumParam<HeadSync>,
}

impl Default for EngineParams {
    fn default() -> Self {
        Self {
            delay_l: BpmSyncTime::new(
                BpmSyncIds {
                    len: "delay_l",
                    note: "delay_note_l",
                    bound: "bpm_bound_l",
                    div: "delay_div_l",
                },
                delay_len_param("Delay"),
            )
            .with_note(note_param("Delay Note L", 2., 8., 0.5))
            .with_bound(BoolParam::new("BPM Bound", false))
            .with_div(EnumParam::new("Div L", NoteDiv::Sixteenth)),

            delay_r: BpmSyncTime::new(
                BpmSyncIds {
                    len: "delay_r",
                    note: "delay_note_r",
                    bound: "bpm_bound_r",
                    div: "delay_div_r",
                },
                delay_len_param("Delay Channel 2"),
            )
            .with_note(note_param("Delay Note R", 2., 8., 0.5))
            .with_bound(BoolParam::new("BPM Bound Channel 2", false))
            .with_div(EnumParam::new("Div R", NoteDiv::Sixteenth)),

            buffer_l: BpmSyncTime::new(
                BpmSyncIds {
                    len: "buffer_len_l",
                    note: "buffer_note_l",
                    bound: "buffer_bpm_bound_l",
                    div: "buffer_div_l",
                },
                buffer_len_param("Buffer Len L"),
            )
            .with_note(note_param("Buffer Note L", 16., 32., 1.0))
            .with_bound(BoolParam::new("Buffer BPM Bound L", false))
            .with_div(EnumParam::new("Buffer Div L", NoteDiv::Sixteenth)),

            buffer_r: BpmSyncTime::new(
                BpmSyncIds {
                    len: "buffer_len_r",
                    note: "buffer_note_r",
                    bound: "buffer_bpm_bound_r",
                    div: "buffer_div_r",
                },
                buffer_len_param("Buffer Len R"),
            )
            .with_note(note_param("Buffer Note R", 16., 32., 1.0))
            .with_bound(BoolParam::new("Buffer BPM Bound R", false))
            .with_div(EnumParam::new("Buffer Div R", NoteDiv::Sixteenth)),

            feedback_l: FloatParam::new("Feedback", 0.5, FloatRange::Linear { min: 0., max: 1. })
                .with_smoother(SmoothingStyle::Linear(50.0))
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            feedback_r: FloatParam::new(
                "Feedback Channel 2",
                0.5,
                FloatRange::Linear { min: 0., max: 1. },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            stereo_delay: EnumParam::new("Seperate Delay", DelayMode::Mono),
            head_sync: EnumParam::new("Head Sync", HeadSync::Song),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ptr: ParamPtr, normalized: f32) {
        unsafe {
            ptr._internal_set_normalized_value(normalized);
        }
    }

    #[test]
    fn buffer_bpm_bound_responds_to_note() {
        let p = EngineParams::default();
        assert!((p.buffer_l.effective_secs(120.0) - 5.0).abs() < 1e-3);

        set(p.buffer_l.bound.as_ptr(), 1.0);
        let note = p.buffer_l.note.as_ptr();
        set(note, p.buffer_l.note.range().normalize(16.0));
        let secs16 = p.buffer_l.effective_secs(120.0);
        set(note, p.buffer_l.note.range().normalize(32.0));
        let secs32 = p.buffer_l.effective_secs(120.0);

        assert!((secs16 - 2.0).abs() < 1e-2, "secs16={secs16}");
        assert!((secs32 - 4.0).abs() < 1e-2, "secs32={secs32}");
    }

    #[test]
    fn param_ids_are_registered() {
        let p = EngineParams::default();
        let ids: Vec<String> = p.param_map().into_iter().map(|(id, _, _)| id).collect();
        for want in [
            "delay_l",
            "delay_note_l",
            "bpm_bound_l",
            "delay_div_l",
            "delay_r",
            "delay_note_r",
            "bpm_bound_r",
            "delay_div_r",
            "buffer_len_l",
            "buffer_note_l",
            "buffer_bpm_bound_l",
            "buffer_div_l",
            "buffer_len_r",
            "buffer_note_r",
            "buffer_bpm_bound_r",
            "buffer_div_r",
        ] {
            assert!(ids.iter().any(|id| id == want), "missing {want} in {ids:?}");
        }
    }
}
