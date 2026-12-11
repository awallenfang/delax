use crate::params::DelaxParams;
use crate::slint_ui;
use crate::slint_ui::bind;
use crate::slint_ui::derived::{JumpCursor, SpectrumState, ratio_to_sample};
use crate::slint_ui::editor_state::Validate;
use crate::slint_ui::events::UiEvent;
use crate::slint_ui::frames::{BufferChannel, FrameReads};
use crate::slint_ui::param_component::ParamComponent;
use crate::slint_ui::param_bus;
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

#[cfg(debug_assertions)]
mod frame_time {
    use std::cell::RefCell;
    use std::time::Instant;

    struct Stats {
        last_report: Instant,
        frames: u32,
        sync_us: u64,
        render_us: u64,
    }

    impl Stats {
        fn new() -> Self {
            Self {
                last_report: Instant::now(),
                frames: 0,
                sync_us: 0,
                render_us: 0,
            }
        }
    }

    thread_local! {
        static STATS: RefCell<Stats> = RefCell::new(Stats::new());
    }

    pub fn report(sync_us: u64, render_us: u64) {
        STATS.with(|s| {
            let mut s = s.borrow_mut();
            s.frames += 1;
            s.sync_us += sync_us;
            s.render_us += render_us;
            let elapsed = s.last_report.elapsed();
            if elapsed.as_secs_f32() >= 1.0 {
                let frames = s.frames.max(1) as f64;
                eprintln!(
                    "{:.1} fps | avg sync {:.2} ms, render {:.2} ms, total {:.2} ms",
                    s.frames as f64 / elapsed.as_secs_f64(),
                    s.sync_us as f64 / frames / 1000.0,
                    s.render_us as f64 / frames / 1000.0,
                    (s.sync_us + s.render_us) as f64 / frames / 1000.0,
                );
                *s = Stats::new();
            }
        });
    }
}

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

            param_bus::param_store()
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
        self.sync_param_values(app);
        self.sync_timing_factors(app);
    }

    fn sync_param_values(&self, app: &slint_ui::AppWindow) {
        use slint_ui::param_component::ParamComponent;

        for (id, ptr) in &self.param_index {
            let value = unsafe { ptr.unmodulated_normalized_value() };
            let display = param_bus::read_param(id)
                .filter(|(cached, _)| cached.approx_eq(&value))
                .map(|(_, display)| display)
                .unwrap_or_else(|| unsafe {
                    SharedString::from(ptr.normalized_value_to_string(value, true))
                });

            <slint_ui::AppWindow as ParamComponent<DelaxParams>>::set_param_from_host(
                app, id, value, display,
            );
        }
    }

    fn sync_timing_factors(&self, app: &slint_ui::AppWindow) {
        app.set_timing_factor_l(self.params.delay_params.delay_div_l.value().factor());
        app.set_timing_factor_r(self.params.delay_params.delay_div_r.value().factor());
    }

    fn set_param(gui_context: &GuiContext, ptr: ParamPtr, normalized: f32) {
        unsafe {
            gui_context.raw_begin_set_parameter(ptr);
            gui_context.raw_set_parameter_normalized(ptr, normalized);
            gui_context.raw_end_set_parameter(ptr);
        }
    }

    fn edit_buffer(
        &self,
        channel: i32,
        validate: Validate,
        edit: impl FnOnce(&mut crate::delay_engine::jump_builder::SegmentEditor, usize) -> bool,
    ) {
        let ch = BufferChannel::from_i32(channel);
        let len = active_len_for(ch);
        if len == 0 {
            return;
        }
        let state = &self.params.buffer_editor_state;
        let mut editor = state.editor_for(ch, len);
        if !edit(&mut editor, len) {
            return;
        }
        state.store_editor_with(ch, editor, validate);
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
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                UiEvent::ParamChanged { id, value } => {
                    let normalized = value.clamp(0.0, 1.0);
                    if let Some((_, ptr)) = self.param_index.iter().find(|(param_id, _)| *param_id == &id) {
                        Self::set_param(gui_context, *ptr, normalized);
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
                            Self::set_param(gui_context, *ptr, norm);
                        }
                        if param_id == &bpm_id {
                            Self::set_param(gui_context, *ptr, 1.0);
                        }
                    }
                }
                UiEvent::SetTimeMode { bpm_id } => {
                    if let Some((_, ptr)) = self.param_index.iter().find(|(param_id, _)| *param_id == &bpm_id) {
                        Self::set_param(gui_context, *ptr, 0.0);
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
                } => self.edit_buffer(channel, Validate::Always, |editor, _len| {
                    editor.swap_segments(first_id.max(0) as usize, second_id.max(0) as usize)
                }),
                UiEvent::MoveSegmentBoundary {
                    channel,
                    boundary,
                    pos,
                } => self.edit_buffer(channel, Validate::Never, |editor, len| {
                    editor.move_boundary(boundary.max(0) as usize, ratio_to_sample(pos, len))
                }),
                UiEvent::UngluePortal { channel, boundary } => {
                    self.edit_buffer(channel, Validate::Always, |editor, _len| {
                        editor.unglue(boundary.max(0) as usize)
                    })
                }
                UiEvent::MovePortalExit {
                    channel,
                    boundary,
                    pos,
                } => self.edit_buffer(channel, Validate::Always, |editor, len| {
                    editor.move_exit(boundary.max(0) as usize, ratio_to_sample(pos, len))
                }),
                UiEvent::MovePortalEntry {
                    channel,
                    boundary,
                    pos,
                } => self.edit_buffer(channel, Validate::Always, |editor, len| {
                    editor.move_entry(boundary.max(0) as usize, ratio_to_sample(pos, len))
                }),
                UiEvent::ReweldPortal { channel, boundary } => {
                    self.edit_buffer(channel, Validate::Always, |editor, _len| {
                        editor.reweld(boundary.max(0) as usize)
                    })
                }
                UiEvent::PresetSplit { channel, splits } => {
                    self.edit_buffer(channel, Validate::Always, |editor, _len| {
                        editor.preset_split(splits.max(1) as u32);
                        true
                    })
                }
                UiEvent::SplitSegment { channel, segment } => {
                    self.edit_buffer(channel, Validate::Always, |editor, _len| {
                        editor.split_segment(segment.max(0) as usize)
                    })
                }
                UiEvent::MergeSegments { channel, boundary } => {
                    self.edit_buffer(channel, Validate::Always, |editor, _len| {
                        editor.merge_segments(boundary.max(0) as usize)
                    })
                }
            }
        }
        self.poll_scaled_editors();
    }

    fn on_frame(&self, app: &Self::Component, gpu: &RefCell<GpuRegistry>) {
        #[cfg(debug_assertions)]
        let start = std::time::Instant::now();
        self.sync_params_to_ui(app);
        #[cfg(debug_assertions)]
        let after_sync = std::time::Instant::now();
        self.render_vis(app, gpu);
        #[cfg(debug_assertions)]
        {
            let after_render = std::time::Instant::now();
            frame_time::report(
                after_sync.duration_since(start).as_micros() as u64,
                after_render.duration_since(after_sync).as_micros() as u64,
            );
        }
    }

    fn on_resized(&self, width: u32, height: u32) {
        self.params.editor_state.editor_size.store((width, height));
    }
}
