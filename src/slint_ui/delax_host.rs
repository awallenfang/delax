use crate::params::DelaxParams;
use crate::slint_ui;
use crate::slint_ui::bind;
use crate::slint_ui::derived::{JumpCursor, SpectrumState, ratio_to_sample};
use crate::slint_ui::editor_state::Validate;
use crate::slint_ui::events::UiEvent;
use crate::slint_ui::frames::{BufferChannel, FrameReads};
use crate::slint_ui::param_component::ParamComponent;
use crate::slint_ui::param_store;
use crate::slint_ui::render;
use crate::slint_ui::transport::active_len_for;
use crossbeam::channel::{Receiver, Sender, unbounded};
use nice_plug::context::gui::GuiContext;
use nice_plug::params::Params;
use nice_plug::prelude::ParamPtr;
use slint::private_unstable_api::re_exports::ApproxEq;
use slint::{PlatformError, SharedString};
use splinter::gpu::registry::GpuRegistry;
use splinter::plug::host::SlintHost;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub struct UiConnection {
    spectrum: SpectrumState,
    jumps: JumpCursor,
}

pub struct DelaxSlintHost {
    params: Arc<DelaxParams>,
    ui: std::sync::Mutex<UiConnection>,
    event_tx: Sender<UiEvent>,
    event_rx: Receiver<UiEvent>,
    param_index: HashMap<String, ParamPtr>,
    effect_order: Arc<std::sync::RwLock<Vec<String>>>,
}

impl DelaxSlintHost {
    pub fn new(
        params: Arc<DelaxParams>,
        effect_order: Arc<std::sync::RwLock<Vec<String>>>,
    ) -> Self {
        let (event_tx, event_rx) = unbounded();
        let param_index = params
            .param_map()
            .into_iter()
            .map(|(id, ptr, _)| (id, ptr))
            .collect();

        // Build param cache once on creation
        for (p_id, param_ptr, _) in params.param_map().iter() {
            let val = unsafe { param_ptr.unmodulated_normalized_value() };
            let display_val =
                unsafe { SharedString::from(param_ptr.normalized_value_to_string(val, true)) };

            param_store()
                .write()
                .unwrap()
                .insert(p_id.clone(), (val, display_val));
        }
        Self {
            params,
            ui: std::sync::Mutex::new(UiConnection {
                spectrum: SpectrumState::default(),
                jumps: JumpCursor::default(),
            }),
            event_tx,
            event_rx,
            param_index,
            effect_order,
        }
    }

    fn sync_params_to_ui(&self, app: &slint_ui::AppWindow) {
        use slint_ui::param_component::ParamComponent;

        for (p_id, param_ptr) in self.param_index.iter() {
            let val = unsafe { param_ptr.unmodulated_normalized_value() };

            // Check the cache before doing string stuff, set_param_from_host updates the cache
            let cached = param_store().read().unwrap().get(p_id).cloned();
            let display_val = match cached {
                Some((cache_val, cache_display)) if cache_val.approx_eq(&val) => cache_display,
                _ => unsafe { SharedString::from(param_ptr.normalized_value_to_string(val, true)) },
            };
            <slint_ui::AppWindow as ParamComponent<DelaxParams>>::set_param_from_host(
                app,
                p_id,
                val,
                display_val,
            );
        }

        // TODO: Very dirty way of generating the labels. This should be done together somewhere with the params
        let count_l = self.params.delay_params.delay_note_l.value();
        let div_l = self.params.delay_params.delay_div_l.value();
        let factor_l = div_l.factor();
        let suffix_l = div_l.suffix();
        let display_l = {
            let c = (count_l * 10.0).round() / 10.0;
            if c.fract().abs() < 0.0005 {
                format!("{} {}", c as i32, suffix_l)
            } else {
                format!("{:.1} {}", c, suffix_l)
            }
        };
        app.set_timing_display_l(display_l.into());
        app.set_timing_factor_l(factor_l);
        let count_r = self.params.delay_params.delay_note_r.value();
        let div_r = self.params.delay_params.delay_div_r.value();
        let factor_r = div_r.factor();
        let suffix_r = div_r.suffix();
        let display_r = {
            let c = (count_r * 10.0).round() / 10.0;
            if c.fract().abs() < 0.0005 {
                format!("{} {}", c as i32, suffix_r)
            } else {
                format!("{:.1} {}", c, suffix_r)
            }
        };
        app.set_timing_display_r(display_r.into());
        app.set_timing_factor_r(factor_r);
    }

    fn render_vis(
        &self,
        app: &<DelaxSlintHost as SlintHost>::Component,
        gpu: &RefCell<GpuRegistry>,
    ) {
        let Ok(mut ui) = self.ui.lock() else { return };
        let frames = FrameReads::read();
        let UiConnection { spectrum, jumps } = &mut *ui;
        bind::sync_slint(app, &frames, &mut *spectrum, &mut *jumps);
        let mut registry = gpu.borrow_mut();
        render::render_textures(app, &mut registry, &frames, spectrum);
    }

    /// Update segment editor scales if it was changed
    fn poll_scaled_editors(&self) {
        for ch in [BufferChannel::Left, BufferChannel::Right] {
            let len = active_len_for(ch);
            if len == 0 {
                continue;
            }
            let state = &self.params.buffer_editor_state;
            let (_, stored_size) = state.snapshot_for(ch);
            if stored_size != len {
                let scaled = state.editor_for(ch, len);
                state.store_editor(ch, scaled);
            }
        }
    }
}

impl SlintHost for DelaxSlintHost {
    type Component = slint_ui::AppWindow;
    type Gpu = GpuRegistry;

    fn on_init(&self, app: &Self::Component, gpu: &RefCell<GpuRegistry>) {
        self.render_vis(app, gpu);
    }

    fn build(&self) -> Result<Self::Component, PlatformError> {
        let app = slint_ui::AppWindow::new()?;
        app.set_version(env!("CARGO_PKG_VERSION").into());
        app.bind_param_changed(self.event_tx.clone(), self.params.clone());
        //app.window().set_rendering_notifier(|state, api| {
        //})
        Ok(app)
    }

    fn on_event(&self, _app: &Self::Component, gui_context: &GuiContext) {
        let target = |channel: i32| {
            let ch = BufferChannel::from_i32(channel);
            let len = active_len_for(ch);
            (len > 0).then_some((ch, len))
        };
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                UiEvent::ParamChanged { id, value } => {
                    let normalized = value.clamp(0.0, 1.0);
                    for (param_id, ptr) in self.param_index.iter() {
                        if param_id == &id {
                            unsafe {
                                gui_context.raw_begin_set_parameter(*ptr);
                                gui_context.raw_set_parameter_normalized(*ptr, normalized);
                                gui_context.raw_end_set_parameter(*ptr);
                            }
                            break;
                        }
                    }
                }
                UiEvent::SetDiv {
                    div_id,
                    bpm_id,
                    factor,
                } => {
                    use crate::delay_engine::params::NoteDiv;
                    let norm = NoteDiv::from_factor(factor).to_norm();
                    for (param_id, ptr) in self.param_index.iter() {
                        if param_id == &div_id {
                            unsafe {
                                gui_context.raw_begin_set_parameter(*ptr);
                                gui_context.raw_set_parameter_normalized(*ptr, norm);
                                gui_context.raw_end_set_parameter(*ptr);
                            }
                        }
                        if param_id == &bpm_id {
                            unsafe {
                                gui_context.raw_begin_set_parameter(*ptr);
                                gui_context.raw_set_parameter_normalized(*ptr, 1.0);
                                gui_context.raw_end_set_parameter(*ptr);
                            }
                        }
                    }
                }
                UiEvent::SetTimeMode { bpm_id } => {
                    for (param_id, ptr) in self.param_index.iter() {
                        if param_id == &bpm_id {
                            unsafe {
                                gui_context.raw_begin_set_parameter(*ptr);
                                gui_context.raw_set_parameter_normalized(*ptr, 0.0);
                                gui_context.raw_end_set_parameter(*ptr);
                            }
                            break;
                        }
                    }
                }
                UiEvent::SetEffectOrder { order } => {
                    if let Ok(mut shared) = self.effect_order.write() {
                        *shared = order;
                    }
                }
                UiEvent::SetSegmentSwap {
                    channel,
                    first_id,
                    second_id,
                } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.swap_segments(first_id.max(0) as usize, second_id.max(0) as usize) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::MoveSegmentBoundary {
                    channel,
                    boundary,
                    pos,
                } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.move_boundary(boundary.max(0) as usize, ratio_to_sample(pos, len)) {
                        continue;
                    }
                    state.store_editor_with(ch, editor, Validate::Never);
                }
                UiEvent::UngluePortal { channel, boundary } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.unglue(boundary.max(0) as usize) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::MovePortalExit {
                    channel,
                    boundary,
                    pos,
                } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.move_exit(boundary.max(0) as usize, ratio_to_sample(pos, len)) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::MovePortalEntry {
                    channel,
                    boundary,
                    pos,
                } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.move_entry(boundary.max(0) as usize, ratio_to_sample(pos, len)) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::ReweldPortal { channel, boundary } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.reweld(boundary.max(0) as usize) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::PresetSplit { channel, splits } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    editor.preset_split(splits.max(1) as u32);
                    state.store_editor(ch, editor);
                }
                UiEvent::SplitSegment { channel, segment } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.split_segment(segment.max(0) as usize) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
                UiEvent::MergeSegments { channel, boundary } => {
                    let Some((ch, len)) = target(channel) else {
                        continue;
                    };
                    let state = &self.params.buffer_editor_state;
                    let mut editor = state.editor_for(ch, len);
                    if !editor.merge_segments(boundary.max(0) as usize) {
                        continue;
                    }
                    state.store_editor(ch, editor);
                }
            }
        }
        self.poll_scaled_editors();
    }

    fn on_frame(&self, app: &Self::Component, gpu: &RefCell<GpuRegistry>) {
        self.sync_params_to_ui(app);
        self.render_vis(app, gpu);
    }

    fn on_resized(&self, width: u32, height: u32) {
        self.params.editor_state.editor_size.store((width, height));
    }
}
