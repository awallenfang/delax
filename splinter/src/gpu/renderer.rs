use wgpu::RenderPassDescriptor;

use crate::gpu::{gpu_context::GpuContext, shader_element::ElementSpec};



pub struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    texture: wgpu::Texture,
    uniform_size: u32,
    readback: Option<wgpu::Buffer>,
    readback_size: u64,
}

impl GpuRenderer {
    pub fn new(ctx: &GpuContext, spec: &ElementSpec, w: u32, h: u32) -> Self {
        let device = ctx.device();
        let queue = ctx.queue();
        Self::with_device_queue(device, queue, spec, w, h)
    }

    pub fn with_device_queue(
        device: wgpu::Device,
        queue: wgpu::Queue,
        spec: &ElementSpec,
        w: u32,
        h: u32,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(spec.shader)),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: spec.uniform_size.max(16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(spec.uniform_size.max(16) as u64),
                },
                count: None,
            }],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8UnormSrgb.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let texture = Self::create_texture(&device, w.max(1), h.max(1));

        Self {
            device,
            queue,
            pipeline,
            uniform_buffer,
            bind_group,
            texture,
            uniform_size: spec.uniform_size,
            readback: None,
            readback_size: 0,
        }
    }

    fn create_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    pub fn render(&mut self, w: u32, h: u32, uniforms: &[u8]) {
        debug_assert!(
            uniforms.len() % 4 == 0,
            "WGSL uniform data must be 4-byte aligned"
        );
        if uniforms.len() as u32 > self.uniform_size {
            eprintln!(
                "WGPURenderer: uniform data ({} B) exceeds element uniform size ({} B)",
                uniforms.len(),
                self.uniform_size
            );
            return;
        }
        self.resize(w, h);
        self.queue.write_buffer(&self.uniform_buffer, 0, uniforms);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let view = self
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let mut renderpass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderpass.set_pipeline(&self.pipeline);
            renderpass.set_bind_group(0, &self.bind_group, &[]);
            renderpass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
    }

    fn readback_buffer(&mut self, needed: u64) -> wgpu::Buffer {
        if self.readback.is_none() || self.readback_size < needed {
            self.readback = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: needed,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
            self.readback_size = needed;
        }
        self.readback.as_ref().unwrap().clone()
    }

    pub fn to_image(&mut self) -> Option<slint::Image> {
        use std::sync::atomic::{AtomicBool, Ordering};

        let size = self.texture.size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        const BYTES_PER_PIXEL: u32 = 4;
        let unpadded_row = w * BYTES_PER_PIXEL;
        let padded_row = unpadded_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let needed = (padded_row * h) as u64;

        let buffer = self.readback_buffer(needed);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let mapped = std::sync::Arc::new(AtomicBool::new(false));
        let mapped_cb = mapped.clone();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |_| {
            mapped_cb.store(true, Ordering::SeqCst);
        });
        if self
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .is_err()
            || !mapped.load(Ordering::SeqCst)
        {
            buffer.unmap();
            return None;
        }

        let data = match buffer.slice(..).get_mapped_range() {
            Ok(data) => data,
            Err(_) => {
                buffer.unmap();
                return None;
            }
        };
        let mut pixbuf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
        {
            let dst = pixbuf.make_mut_slice();
            for row in 0..h {
                let src_start = (row * padded_row) as usize;
                let src = &data[src_start..src_start + unpadded_row as usize];
                let dst_start = (row * w) as usize;
                let dst_row = &mut dst[dst_start..dst_start + w as usize];
                for (px, bytes) in dst_row.iter_mut().zip(src.chunks_exact(4)) {
                    *px = slint::Rgba8Pixel {
                        r: bytes[0],
                        g: bytes[1],
                        b: bytes[2],
                        a: bytes[3],
                    };
                }
            }
        }
        drop(data);
        buffer.unmap();

        Some(slint::Image::from_rgba8(pixbuf))
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        let size = self.texture.size();
        if size.width != w || size.height != h {
            self.texture = Self::create_texture(&self.device, w, h);
        }
    }

    pub fn size(&self) -> (u32, u32) {
        let s = self.texture.size();
        (s.width, s.height)
    }
}

