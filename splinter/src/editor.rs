use baseview::dpi::PhysicalSize;
use crossbeam::atomic::AtomicCell;
use nice_plug::params::persist::PersistentField;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Messages travelling from the Slint UI thread towards the plugin host.
///
/// Produced by `ParamBus` callbacks and drained by
/// [`SlintHost::on_event`](crate::plug::host::SlintHost::on_event).
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    ParamChanged {
        id: String,
        value: f32,
    },
}

/// Persisted editor window state, owned by the plugin's parameter set so the
/// host restores the geometry across sessions.
#[derive(Deserialize, Serialize)]
pub struct EditorState {
    #[serde(with = "nice_plug::params::persist::serialize_atomic_cell")]
    pub editor_size: AtomicCell<(u32, u32)>,
    pub title: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            editor_size: AtomicCell::new((550, 350)),
            title: String::from("Audio Plugin"),
        }
    }
}

impl EditorState {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            editor_size: AtomicCell::new((width, height)),
            title: String::from("Audio Plugin"),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.editor_size.load()
    }

    pub fn physical_size(&self) -> PhysicalSize<u32> {
        let (w, h) = self.size();
        PhysicalSize::new(w, h)
    }
}

impl<'a> PersistentField<'a, EditorState> for Arc<EditorState> {
    fn set(&self, new_value: EditorState) {
        self.editor_size.store(new_value.editor_size.load())
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&EditorState) -> R,
    {
        f(self)
    }
}
