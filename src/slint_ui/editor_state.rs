use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, atomic::AtomicU64};

use nice_plug::params::persist::PersistentField;
use splinter::data::channels::BufferChannel;

use crate::delay_engine::jump_builder::{Jump, SegmentEditor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Validate {
    Always,
    Never,
}

#[derive(Clone, Debug, Default)]
pub struct DerivedJumps {
    pub version: u64,
    pub table: Vec<Jump>,
    pub cycle: Vec<usize>,
}

pub struct BufferEditorState {
    pub version_l: AtomicU64,
    pub version_r: AtomicU64,
    pub editor_l: Mutex<SegmentEditor>,
    pub editor_r: Mutex<SegmentEditor>,
    pub derived_l: Mutex<Option<DerivedJumps>>,
    pub derived_r: Mutex<Option<DerivedJumps>>,
}

impl Default for BufferEditorState {
    fn default() -> Self {
        let init = SegmentEditor::single(8);
        Self {
            version_l: Default::default(),
            version_r: Default::default(),
            editor_l: Mutex::new(init.clone()),
            editor_r: Mutex::new(init),
            derived_l: Default::default(),
            derived_r: Default::default(),
        }
    }
}

impl BufferEditorState {
    fn fallback_editor() -> SegmentEditor {
        SegmentEditor::single(8)
    }

    fn editor_snapshot(&self, channel: BufferChannel) -> (SegmentEditor, u64) {
        match channel {
            BufferChannel::Left => (
                self.editor_l
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| Self::fallback_editor()),
                self.version_l.load(Ordering::Relaxed),
            ),
            BufferChannel::Right => (
                self.editor_r
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| Self::fallback_editor()),
                self.version_r.load(Ordering::Relaxed),
            ),
        }
    }

    pub fn snapshot_jumps(&self) -> ((Vec<Jump>, usize), (Vec<Jump>, usize)) {
        let (el, _) = self.editor_snapshot(BufferChannel::Left);
        let (er, _) = self.editor_snapshot(BufferChannel::Right);
        ((el.build_jumps(), el.size()), (er.build_jumps(), er.size()))
    }

    pub fn snapshot_for(&self, channel: BufferChannel) -> (Vec<Jump>, usize) {
        let (editor, _) = self.editor_snapshot(channel);
        (editor.build_jumps(), editor.size())
    }

    pub fn editor_for(&self, channel: BufferChannel, active_len: usize) -> SegmentEditor {
        let (editor, _) = self.editor_snapshot(channel);
        if editor.size() == active_len {
            editor
        } else {
            editor.scaled(active_len)
        }
    }

    pub fn store_editor(&self, channel: BufferChannel, editor: SegmentEditor) -> bool {
        self.store_editor_with(channel, editor, Validate::Always)
    }

    pub fn store_editor_with(
        &self,
        channel: BufferChannel,
        editor: SegmentEditor,
        validate: Validate,
    ) -> bool {
        if validate == Validate::Always && !editor.validate_cycle() {
            return false;
        }
        let (slot, derived, ver) = match channel {
            BufferChannel::Left => (&self.editor_l, &self.derived_l, &self.version_l),
            BufferChannel::Right => (&self.editor_r, &self.derived_r, &self.version_r),
        };
        let version = ver.load(Ordering::Relaxed) + 1;
        if let Ok(mut g) = derived.lock() {
            *g = Some(DerivedJumps {
                version,
                table: editor.build_jumps(),
                cycle: editor.visit_cycle(),
            });
        }
        if let Ok(mut g) = slot.lock() {
            *g = editor;
        }
        ver.store(version, Ordering::Relaxed);
        true
    }

    pub fn derived_for(&self, channel: BufferChannel) -> Option<DerivedJumps> {
        let (derived, ver) = match channel {
            BufferChannel::Left => (&self.derived_l, &self.version_l),
            BufferChannel::Right => (&self.derived_r, &self.version_r),
        };
        let current = ver.load(Ordering::Relaxed);
        let g = derived.lock().ok()?;
        if g.as_ref()?.version != current {
            return None;
        }
        g.clone()
    }
}

impl Serialize for BufferEditorState {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::ser::Serializer,
    {
        let (el, _) = self.editor_snapshot(BufferChannel::Left);
        let (er, _) = self.editor_snapshot(BufferChannel::Right);
        let mut state = serializer.serialize_struct("BufferEditorState", 2)?;
        state.serialize_field("editor_l", &el)?;
        state.serialize_field("editor_r", &er)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for BufferEditorState {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::de::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            editor_l: Option<SegmentEditor>,
            #[serde(default)]
            editor_r: Option<SegmentEditor>,
            #[serde(default)]
            jumps_l: Vec<Jump>,
            #[serde(default)]
            size_l: usize,
            #[serde(default)]
            jumps_r: Vec<Jump>,
            #[serde(default)]
            size_r: usize,
        }

        fn legacy(size: usize, jumps: &[Jump]) -> SegmentEditor {
            if size == 0 || jumps.is_empty() {
                return SegmentEditor::split_evenly(8, 8);
            }
            SegmentEditor::from_jumps(size, jumps)
        }

        let raw = Raw::deserialize(deserializer)?;
        Ok(Self {
            version_l: AtomicU64::new(0),
            version_r: AtomicU64::new(0),
            editor_l: Mutex::new(
                raw.editor_l
                    .unwrap_or_else(|| legacy(raw.size_l, &raw.jumps_l)),
            ),
            editor_r: Mutex::new(
                raw.editor_r
                    .unwrap_or_else(|| legacy(raw.size_r, &raw.jumps_r)),
            ),
            derived_l: Default::default(),
            derived_r: Default::default(),
        })
    }
}

impl<'a> PersistentField<'a, BufferEditorState> for Arc<BufferEditorState> {
    fn set(&self, new_value: BufferEditorState) {
        let (el, _) = new_value.editor_snapshot(BufferChannel::Left);
        let (er, _) = new_value.editor_snapshot(BufferChannel::Right);
        self.store_editor(BufferChannel::Left, el);
        self.store_editor(BufferChannel::Right, er);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&BufferEditorState) -> R,
    {
        f(self)
    }
}