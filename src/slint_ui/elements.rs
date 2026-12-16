use std::any::Any;

use splinter::gpu::shader_element::{ElementSpec, ShaderElement, ShaderElementId};

use crate::slint_ui::frames::{EDITOR_VIS_SIZE, InputFilterCutoffs, UI_BUFFER_SIZE, UiFrame};
use crate::slint_ui::uniforms::{
    BufferUniforms, DecayUniforms, DoubleBufferUniforms, InputFilterScopeUniforms,
    SpectrumUniforms, buffer_uniform, decay_uniform, editor_buffer_uniform,
    input_filter_scope_uniform, spectrum_uniform,
};

pub const SPECTRUM_ID: ShaderElementId = "spectrum";
pub const DECAY_ID: ShaderElementId = "decay";
pub const BUFFER_ID: ShaderElementId = "buffer";
pub const EDITOR_BUFFER_L_ID: ShaderElementId = "editor_buffer_l";
pub const EDITOR_BUFFER_R_ID: ShaderElementId = "editor_buffer_r";
pub const INPUT_FILTER_SCOPE_ID: ShaderElementId = "input_filter_scope";

pub const SPECTRUM_SHADER: &str = include_str!("ui/shaders/spectrum.wgsl");
pub const DOUBLE_BUFFER_SHADER: &str = include_str!("ui/shaders/double_buffer_vis.wgsl");
pub const BUFFER_SHADER: &str = include_str!("ui/shaders/buffer_vis.wgsl");
pub const DECAY_SHADER: &str = include_str!("ui/shaders/decay_vis.wgsl");
pub const INPUT_FILTER_SCOPE_SHADER: &str =
    include_str!("ui/shaders/input_filter_scope_nice.wgsl");
/// The analytical filter visualization. Currently not hooked up, but kept
/// around (and compile-checked by the tests below) for later use.
#[allow(dead_code)]
pub const ANALYTICAL_INPUT_FILTER_SCOPE_SHADER: &str =
    include_str!("ui/shaders/input_filter_scope_analytical.wgsl");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorChannel {
    Left,
    Right,
}

pub struct SpectrumElement {
    u: SpectrumUniforms,
}

impl Default for SpectrumElement {
    fn default() -> Self {
        Self {
            u: spectrum_uniform([0.0; 32]),
        }
    }
}

impl SpectrumElement {
    pub fn set_levels(&mut self, levels: [f32; 32]) {
        self.u = spectrum_uniform(levels);
    }
}

impl ShaderElement for SpectrumElement {
    fn shader(&self) -> &'static str {
        SPECTRUM_SHADER
    }

    fn spec(&self) -> Option<ElementSpec> {
        Some(ElementSpec {
            shader: self.shader(),
            uniform_size: std::mem::size_of::<SpectrumUniforms>() as u32,
        })
    }

    fn default_size(&self) -> (u32, u32) {
        (100, 40)
    }

    fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.u)
    }

    fn id(&self) -> ShaderElementId {
        SPECTRUM_ID
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{ANALYTICAL_INPUT_FILTER_SCOPE_SHADER, INPUT_FILTER_SCOPE_SHADER};
    use crate::slint_ui::uniforms::InputFilterScopeUniforms;

    fn assert_valid_wgsl(shader: &str) {
        let module =
            wgpu::naga::front::wgsl::parse_str(shader).expect("shader should parse");
        let mut validator = wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("shader should validate");
    }

    #[test]
    fn input_filter_scope_shader_is_valid_wgsl() {
        assert_valid_wgsl(INPUT_FILTER_SCOPE_SHADER);
    }

    #[test]
    fn analytical_input_filter_scope_shader_is_valid_wgsl() {
        assert_valid_wgsl(ANALYTICAL_INPUT_FILTER_SCOPE_SHADER);
    }

    #[test]
    fn input_filter_scope_uniform_matches_shader_layout() {
        // 8 tightly packed f32 values, in the order declared by the shader.
        assert_eq!(std::mem::size_of::<InputFilterScopeUniforms>(), 32);
    }
}

pub struct InputFilterScopeElement {
    u: InputFilterScopeUniforms,
}

impl Default for InputFilterScopeElement {
    fn default() -> Self {
        Self {
            u: input_filter_scope_uniform(&InputFilterCutoffs::default()),
        }
    }
}

impl InputFilterScopeElement {
    pub fn set_cutoffs(&mut self, cutoffs: &InputFilterCutoffs) {
        self.u = input_filter_scope_uniform(cutoffs);
    }
}

impl ShaderElement for InputFilterScopeElement {
    fn shader(&self) -> &'static str {
        INPUT_FILTER_SCOPE_SHADER
    }

    fn spec(&self) -> Option<ElementSpec> {
        Some(ElementSpec {
            shader: self.shader(),
            uniform_size: std::mem::size_of::<InputFilterScopeUniforms>() as u32,
        })
    }

    fn default_size(&self) -> (u32, u32) {
        (300, 60)
    }

    fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.u)
    }

    fn id(&self) -> ShaderElementId {
        INPUT_FILTER_SCOPE_ID
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct BufferWaveElement {
    u: DoubleBufferUniforms,
}

impl Default for BufferWaveElement {
    fn default() -> Self {
        Self {
            u: buffer_uniform(&[0.0; UI_BUFFER_SIZE], &[0.0; UI_BUFFER_SIZE], 0.5),
        }
    }
}

impl BufferWaveElement {
    pub fn set(&mut self, dry: &[f32; UI_BUFFER_SIZE], wet: &[f32; UI_BUFFER_SIZE], wetness: f32) {
        self.u = buffer_uniform(dry, wet, wetness);
    }
}

impl ShaderElement for BufferWaveElement {
    fn shader(&self) -> &'static str {
        DOUBLE_BUFFER_SHADER
    }

    fn spec(&self) -> Option<ElementSpec> {
        Some(ElementSpec {
            shader: self.shader(),
            uniform_size: std::mem::size_of::<DoubleBufferUniforms>() as u32,
        })
    }

    fn default_size(&self) -> (u32, u32) {
        (550, 175)
    }

    fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.u)
    }

    fn id(&self) -> ShaderElementId {
        BUFFER_ID
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct EditorBufferElement {
    id: ShaderElementId,
    channel: EditorChannel,
    u: BufferUniforms,
}

impl EditorBufferElement {
    pub fn new_left() -> Self {
        Self {
            id: EDITOR_BUFFER_L_ID,
            channel: EditorChannel::Left,
            u: editor_buffer_uniform(&[0.0; EDITOR_VIS_SIZE], EditorChannel::Left),
        }
    }

    pub fn new_right() -> Self {
        Self {
            id: EDITOR_BUFFER_R_ID,
            channel: EditorChannel::Right,
            u: editor_buffer_uniform(&[0.0; EDITOR_VIS_SIZE], EditorChannel::Right),
        }
    }

    pub fn set(&mut self, levels: &[f32; EDITOR_VIS_SIZE]) {
        self.u = editor_buffer_uniform(levels, self.channel);
    }
}

impl ShaderElement for EditorBufferElement {
    fn shader(&self) -> &'static str {
        BUFFER_SHADER
    }

    fn spec(&self) -> Option<ElementSpec> {
        Some(ElementSpec {
            shader: self.shader(),
            uniform_size: std::mem::size_of::<BufferUniforms>() as u32,
        })
    }

    fn default_size(&self) -> (u32, u32) {
        (550, 175)
    }

    fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.u)
    }

    fn id(&self) -> ShaderElementId {
        self.id
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct DecayElement {
    u: DecayUniforms,
}

impl Default for DecayElement {
    fn default() -> Self {
        Self {
            u: decay_uniform([0.0, 0.0], [0.0, 0.0], 120.0, [0.0, 0.0, 0.0, 0.0]),
        }
    }
}

impl DecayElement {
    pub fn set(&mut self, frame: &UiFrame, flags: [f32; 4]) {
        self.u = decay_uniform(
            [frame.feedback.left, frame.feedback.right],
            [frame.decay.left, frame.decay.right],
            frame.bpm,
            flags,
        );
    }
}

impl ShaderElement for DecayElement {
    fn shader(&self) -> &'static str {
        DECAY_SHADER
    }

    fn spec(&self) -> Option<ElementSpec> {
        Some(ElementSpec {
            shader: self.shader(),
            uniform_size: std::mem::size_of::<DecayUniforms>() as u32,
        })
    }

    fn default_size(&self) -> (u32, u32) {
        (550, 175)
    }

    fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.u)
    }

    fn id(&self) -> ShaderElementId {
        DECAY_ID
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
