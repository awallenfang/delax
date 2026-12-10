use std::collections::HashMap;
use std::sync::Arc;

use crate::gpu::{
    gpu_context::GpuContext,
    renderer::GpuRenderer,
    shader_element::{ShaderElement, ShaderElementId},
};

struct Registered {
    element: Box<dyn ShaderElement>,
    uniform_cache: Option<Vec<u8>>,
    renderer: GpuRenderer,
    size: (u32, u32),
}

pub struct GpuRegistry {
    ctx: Arc<GpuContext>,
    elements: HashMap<ShaderElementId, Registered>,
}

impl From<Arc<GpuContext>> for GpuRegistry {
    fn from(ctx: Arc<GpuContext>) -> Self {
        Self::new(ctx)
    }
}

impl GpuRegistry {
    pub fn new(ctx: Arc<GpuContext>) -> Self {
        Self {
            ctx,
            elements: HashMap::new(),
        }
    }

    pub fn register<T: ShaderElement + 'static>(&mut self, element: T) -> bool {
        let id = element.id();
        let Some(spec) = element.spec() else {
            return false;
        };
        match self.elements.get_mut(&id) {
            Some(registered) if registered.element.spec() == Some(spec) => return false,
            Some(registered) => {
                let (w, h) = registered.size;
                registered.renderer = GpuRenderer::new(&self.ctx, &spec, w, h);
                registered.element = Box::new(element);
                registered.uniform_cache = None;
            }
            None => {
                let size = element.default_size();
                self.elements.insert(
                    id,
                    Registered {
                        renderer: GpuRenderer::new(&self.ctx, &spec, size.0, size.1),
                        size,
                        element: Box::new(element),
                        uniform_cache: None,
                    },
                );
            }
        }
        true
    }

    pub fn ids(&self) -> impl Iterator<Item = ShaderElementId> + '_ {
        self.elements.keys().copied()
    }

    pub fn contains(&self, id: ShaderElementId) -> bool {
        self.elements.contains_key(&id)
    }

    pub fn element(&self, id: ShaderElementId) -> Option<&dyn ShaderElement> {
        self.elements.get(&id).map(|registered| registered.element.as_ref())
    }

    pub fn element_mut(
        &mut self,
        id: ShaderElementId,
    ) -> Option<&mut (dyn ShaderElement + '_)> {
        let registered = self.elements.get_mut(&id)?;
        Some(registered.element.as_mut())
    }

    /// Typed access for callers that know which element `id` refers to.
    pub fn element_mut_as<T: ShaderElement + 'static>(
        &mut self,
        id: ShaderElementId,
    ) -> Option<&mut T> {
        let registered = self.elements.get_mut(&id)?;
        registered.element.as_mut().as_any_mut().downcast_mut::<T>()
    }

    pub fn resize(&mut self, id: ShaderElementId, w: u32, h: u32) -> bool {
        let Some(registered) = self.elements.get_mut(&id) else {
            return false;
        };
        registered.size = (w.max(1), h.max(1));
        registered.renderer.resize(registered.size.0, registered.size.1);
        registered.uniform_cache = None;
        true
    }

    pub fn render_to_image(&mut self, id: ShaderElementId) -> Option<slint::Image> {
        let registered = self.elements.get_mut(&id)?;
        if registered.uniform_cache.as_deref() == Some(registered.element.uniform()) {
            return None;
        }
        let uniform = registered.element.uniform().to_vec();
        let (w, h) = registered.size;
        registered.renderer.render(w, h, &uniform);
        registered.uniform_cache = Some(uniform);
        registered.renderer.to_image()
    }
}