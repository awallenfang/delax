use std::any::Any;

pub type ShaderElementId = &'static str;

pub trait ShaderElement {
    fn shader(&self) -> &'static str;
    fn spec(&self) -> Option<ElementSpec>;
    fn default_size(&self) -> (u32, u32);
    fn uniform(&self) -> &[u8];
    fn id(&self) -> ShaderElementId;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementSpec {
    pub shader: &'static str,
    pub uniform_size: u32,
}