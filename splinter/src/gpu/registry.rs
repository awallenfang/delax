use std::sync::atomic::Ordering;
use std::{collections::HashMap, sync::atomic::AtomicBool};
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

    pub fn render_to_images(&mut self, ids: &[ShaderElementId]) -> Vec<(ShaderElementId, slint::Image)> {
        let mut encoder = self.ctx.device().create_command_encoder(&Default::default());
        let mut pending: Vec<(ShaderElementId, crate::gpu::renderer::PendingReadback)> = Vec::new();

        // Check for dirty entries
        for &id in ids {
            let Some(registered) = self.elements.get_mut(&id) else { continue };
            if registered.uniform_cache.as_deref() == Some(registered.element.uniform()) { continue; }

            let uniform = registered.element.uniform().to_vec();
            let (w, h) = registered.size;
            registered.renderer.prepare(w, h, &uniform);
            registered.renderer.encode_render(&mut encoder);
            let rb = registered.renderer.encode_readback(&mut encoder);
            registered.uniform_cache = Some(uniform);
            pending.push((id, rb));
        }
        if pending.is_empty() {
            return Vec::new();
        }

        self.ctx.queue().submit(Some(encoder.finish()));

        let mut flags = Vec::with_capacity(pending.len());
        for (_, rb) in &pending {
            let flag = Arc::new(AtomicBool::new(false));
            let cb = flag.clone();
            rb.buffer.slice(..).map_async(wgpu::MapMode::Read, move |_| {
                cb.store(true, Ordering::SeqCst);
            });
            flags.push(flag);
        }
        if self.ctx.device().poll(wgpu::PollType::wait_indefinitely()).is_err() {
            for (_, rb) in &pending { rb.buffer.unmap(); }
            return Vec::new();
        }

        // Collect images
        let mut out = Vec::with_capacity(pending.len());
        for ((id, rb), flag) in pending.into_iter().zip(flags) {
            if !flag.load(Ordering::SeqCst) {
                rb.buffer.unmap();
                continue;
            }
            if let Some(img) = GpuRenderer::collect_image(&rb) {
                out.push((id, img));
            }
        }
        out
    }
}