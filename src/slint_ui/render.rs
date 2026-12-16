use splinter::gpu::registry::GpuRegistry;

use crate::slint_ui::derived::SpectrumState;
use crate::slint_ui::elements::{
    BufferWaveElement, DecayElement, EditorBufferElement, InputFilterScopeElement,
    SpectrumElement, BUFFER_ID, DECAY_ID, EDITOR_BUFFER_L_ID, EDITOR_BUFFER_R_ID,
    INPUT_FILTER_SCOPE_ID, SPECTRUM_ID,
};
use crate::slint_ui::frames::FrameReads;
use crate::slint_ui::{self};

pub fn render_textures(
    app: &slint_ui::AppWindow,
    registry: &mut GpuRegistry,
    frames: &FrameReads,
    spectrum: &SpectrumState,
) {
    ensure_registered(registry);

    let (wetness, decay_flags) = read_render_params();
    if let Some(el) = registry.element_mut_as::<SpectrumElement>(SPECTRUM_ID) { el.set_levels(spectrum.levels()); }
    if let Some(el) = registry.element_mut_as::<BufferWaveElement>(BUFFER_ID) { el.set(&frames.wave.dry, &frames.wave.wet, wetness); }
    if let Some(el) = registry.element_mut_as::<EditorBufferElement>(EDITOR_BUFFER_L_ID) { el.set(&frames.editor.levels_l); }
    if let Some(el) = registry.element_mut_as::<EditorBufferElement>(EDITOR_BUFFER_R_ID) { el.set(&frames.editor.levels_r); }
    if let Some(el) = registry.element_mut_as::<DecayElement>(DECAY_ID) { el.set(&frames.frame, decay_flags); }
    if let Some(el) = registry.element_mut_as::<InputFilterScopeElement>(INPUT_FILTER_SCOPE_ID) {
        el.set_cutoffs(&frames.frame.input_filter_cutoffs);
    }


    let ids = [
        SPECTRUM_ID,
        BUFFER_ID,
        EDITOR_BUFFER_L_ID,
        EDITOR_BUFFER_R_ID,
        DECAY_ID,
        INPUT_FILTER_SCOPE_ID,
    ];
    let images = registry.render_to_images(&ids);
    if images.is_empty() {
        return; // nothing changed -> skip set_textures
    }

    let mut textures = app.get_textures();
    for (id, image) in images {
        match id {
            SPECTRUM_ID => textures.spectrum = image.into(),
            BUFFER_ID => textures.buffer = image.into(),
            EDITOR_BUFFER_L_ID => textures.editor_buffer_l = image.into(),
            EDITOR_BUFFER_R_ID => textures.editor_buffer_r = image.into(),
            DECAY_ID => textures.decay = image.into(),
            INPUT_FILTER_SCOPE_ID => textures.input_filter_scope = image.into(),
            _ => {}
        }
    }
    app.set_textures(textures);
}

fn ensure_registered(registry: &mut GpuRegistry) {
    if registry.contains(SPECTRUM_ID) {
        return;
    }
    registry.register(SpectrumElement::default());
    registry.register(BufferWaveElement::default());
    registry.register(EditorBufferElement::new_left());
    registry.register(EditorBufferElement::new_right());
    registry.register(DecayElement::default());
    registry.register(InputFilterScopeElement::default());
}

fn read_render_params() -> (f32, [f32; 4]) {
    crate::slint_ui::param_bus::with_param_store(|store| {
        let wetness = store.get("wetness").map(|(v, _)| *v).unwrap_or(0.5);
        let stereo = store.get("stereo").map(|(v, _)| *v).unwrap_or(0.0);
        let bpm_bound_l = store.get("bpm_bound_l").map(|(v, _)| *v > 0.5).unwrap_or(false);
        let bpm_bound_r = store.get("bpm_bound_r").map(|(v, _)| *v > 0.5).unwrap_or(false);
        (
            wetness,
            [
                (stereo > 0.3) as u8 as f32,
                (stereo > 0.8) as u8 as f32,
                bpm_bound_l as u8 as f32,
                bpm_bound_r as u8 as f32,
            ],
        )
    })
}
