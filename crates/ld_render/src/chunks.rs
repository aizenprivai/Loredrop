//! GPU side of the voxel world: section meshes, block textures, culling, drawing.

use ahash::AHashMap;
use glam::{DVec3, Mat4, Vec3, Vec4};
use ld_core::coords::SectionPos;
use ld_mesh::{PackedVertex, SectionMesh};
use wgpu::util::DeviceExt;

/// One section's mesh on the GPU: opaque, then cutout, then translucent vertices.
struct GpuSection {
    buffer: wgpu::Buffer,
    opaque_quads: u32,
    cutout_quads: u32,
    translucent_quads: u32,
}

/// Counters for the debug overlay.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChunkStats {
    /// Sections with a mesh on the GPU.
    pub sections_loaded: u32,
    /// Sections drawn this frame.
    pub sections_drawn: u32,
    /// Sections skipped because they were outside the view.
    pub sections_culled: u32,
    pub quads_drawn: u64,
    /// Draw calls issued for chunks this frame.
    pub draw_calls: u32,
    /// Approximate GPU memory used by section meshes.
    pub mesh_bytes: u64,
}

/// A vertex of an entity quad (dropped items, cracks, later creatures).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EntityVertex {
    /// Camera-relative position.
    pub pos: [f32; 3],
    /// Texture coordinates (0..1 across one texture).
    pub uv: [f32; 2],
    /// Texture-array layer.
    pub layer: u32,
    /// Colour multiplier (tint × shading) as packed sRGB `0xRRGGBB`; the top
    /// byte is the light where the entity is (`sky << 4 | block`, see
    /// `ld_world::light::pack`), so entities darken in caves and at night.
    pub color: u32,
}

/// A vertex of a translucent particle or weather quad (rain, snow, lightning).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleVertex {
    /// Camera-relative position.
    pub pos: [f32; 3],
    /// sRGB colour + linear alpha (0..1).
    pub color: [f32; 4],
}

pub(crate) struct ChunkRenderer {
    entity_pipeline: wgpu::RenderPipeline,
    entity_buffer: wgpu::Buffer,
    entity_capacity: u64,
    entity_count: u32,
    particle_pipeline: wgpu::RenderPipeline,
    particle_buffer: wgpu::Buffer,
    particle_capacity: u64,
    particle_count: u32,
    opaque_pipeline: wgpu::RenderPipeline,
    cutout_pipeline: wgpu::RenderPipeline,
    translucent_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    texture_layout: wgpu::BindGroupLayout,
    block_texture: wgpu::Texture,
    block_texture_size: u32,
    block_mip_count: u32,
    texture_bind_group: wgpu::BindGroup,
    sections: AHashMap<SectionPos, GpuSection>,
    /// Shared index buffer: quad `i` uses vertices 4i..4i+3 as (0,1,2, 0,2,3).
    quad_indices: wgpu::Buffer,
    quad_capacity: u32,
    /// Per-frame section origins (camera-relative), one 16-byte entry per draw.
    instances: wgpu::Buffer,
    instance_capacity: u64,
    mesh_bytes: u64,
    pub stats: ChunkStats,
}

const INSTANCE_STRIDE: u64 = 16;

impl ChunkRenderer {
    pub fn new(
        device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("block textures layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/chunk.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("chunk pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PackedVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Uint32x3],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: INSTANCE_STRIDE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Float32x4],
            }),
        ];
        let pipeline = |label, entry, translucent: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    // Water must be visible from below too, so no culling there.
                    cull_mode: if translucent { None } else { Some(wgpu::Face::Back) },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    // Translucent surfaces test depth but don't write it, so
                    // things behind them stay visible.
                    depth_write_enabled: Some(!translucent),
                    depth_compare: Some(wgpu::CompareFunction::Greater), // reverse-Z
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend: translucent.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Entities: plain triangle lists, textured from the same texture array,
        // drawn without back-face culling so thin items are visible from both sides.
        let entity_shader = device.create_shader_module(wgpu::include_wgsl!("shaders/entity.wgsl"));
        let entity_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("entity pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &entity_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<EntityVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32, 3 => Uint32],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &entity_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: color_format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let entity_capacity = 4096;
        let entity_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("entity vertices"),
            size: entity_capacity * std::mem::size_of::<EntityVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let particle_shader = device.create_shader_module(wgpu::include_wgsl!("shaders/particles.wgsl"));
        let particle_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particle layout"),
            bind_group_layouts: &[Some(camera_layout)],
            immediate_size: 0,
        });
        let particle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particle pipeline"),
            layout: Some(&particle_layout),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<ParticleVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let particle_capacity = 4096;
        let particle_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle vertices"),
            size: particle_capacity * std::mem::size_of::<ParticleVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let opaque_pipeline = pipeline("chunk opaque", "fs_opaque", false);
        let cutout_pipeline = pipeline("chunk cutout", "fs_cutout", false);
        let translucent_pipeline = pipeline("chunk translucent", "fs_translucent", true);

        // Real 2048x2048 dynamic sun shadow map (shadowtex0)
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow map"),
            size: wgpu::Extent3d { width: 2048, height: 2048, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun shadow comparison sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_shader = device.create_shader_module(wgpu::include_wgsl!("shaders/shadow.wgsl"));
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow pipeline layout"),
            bind_group_layouts: &[Some(camera_layout)],
            immediate_size: 0,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("chunk shadow"),
            layout: Some(&shadow_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });

        let placeholder = vec![vec![255u8; 4]; 2];
        let (block_texture, block_mip_count, texture_bind_group) = Self::make_texture_bind_group(
            device,
            None,
            &texture_layout,
            &shadow_view,
            &shadow_sampler,
            1,
            &placeholder,
            1,
        );
        let quad_capacity = 16_384;
        let quad_indices = Self::make_quad_indices(device, quad_capacity);
        let instance_capacity = 4096;
        let instances = Self::make_instances(device, instance_capacity);
        Self {
            entity_pipeline,
            entity_buffer,
            entity_capacity,
            entity_count: 0,
            particle_pipeline,
            particle_buffer,
            particle_capacity,
            particle_count: 0,
            opaque_pipeline,
            cutout_pipeline,
            translucent_pipeline,
            shadow_pipeline,
            shadow_view,
            shadow_sampler,
            texture_layout,
            block_texture,
            block_texture_size: 1,
            block_mip_count,
            texture_bind_group,
            sections: AHashMap::new(),
            quad_indices,
            quad_capacity,
            instances,
            instance_capacity,
            mesh_bytes: 0,
            stats: ChunkStats::default(),
        }
    }

    fn make_quad_indices(device: &wgpu::Device, quads: u32) -> wgpu::Buffer {
        let idx: Vec<u32> = (0..quads)
            .flat_map(|q| {
                let b = q * 4;
                [b, b + 1, b + 2, b, b + 2, b + 3]
            })
            .collect();
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("quad indices"),
            contents: bytemuck::cast_slice(&idx),
            usage: wgpu::BufferUsages::INDEX,
        })
    }

    fn make_instances(device: &wgpu::Device, count: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("section origins"),
            size: count * INSTANCE_STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Builds the texture array + mipmaps and its bind group.
    #[allow(clippy::too_many_arguments)]
    fn make_texture_bind_group(
        device: &wgpu::Device,
        queue: Option<&wgpu::Queue>,
        layout: &wgpu::BindGroupLayout,
        shadow_view: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        size: u32,
        layers: &[Vec<u8>],
        mip_levels: u32,
    ) -> (wgpu::Texture, u32, wgpu::BindGroup) {
        let mips = generate_mips(size, layers, mip_levels);
        let mip_count = mips.len() as u32;
        let layer_count = layers.len().max(2) as u32;
        let desc = wgpu::TextureDescriptor {
            label: Some("block textures"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layer_count },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        };
        // Data layout expected by create_texture_with_data: layer-major, then mip.
        let mut data = Vec::new();
        for layer in 0..layer_count as usize {
            for level in &mips {
                data.extend_from_slice(&level[layer.min(layers.len() - 1)]);
            }
        }
        let texture = match queue {
            Some(q) => {
                device.create_texture_with_data(q, &desc, wgpu::util::TextureDataOrder::LayerMajor, &data)
            }
            None => device.create_texture(&desc), // placeholder content doesn't matter
        };
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("block sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            // Nearest keeps crisp pixel art up close; blending between mip levels
            // removes shimmering on distant blocks.
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("block textures"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(shadow_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(shadow_sampler) },
            ],
        });
        (texture, mip_count, bg)
    }

    pub fn set_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: u32,
        layers: &[Vec<u8>],
        mip_levels: u32,
    ) {
        let (tex, mips, bg) = Self::make_texture_bind_group(
            device,
            Some(queue),
            &self.texture_layout,
            &self.shadow_view,
            &self.shadow_sampler,
            size,
            layers,
            mip_levels,
        );
        self.block_texture = tex;
        self.block_texture_size = size;
        self.block_mip_count = mips;
        self.texture_bind_group = bg;
    }

    /// Updates a single layer (and its mip chain) in-place on the GPU for `.mcmeta` animations.
    pub fn update_texture_layer(&self, queue: &wgpu::Queue, layer: u32, rgba: &[u8]) {
        let size = self.block_texture_size;
        if size == 0 || rgba.len() != (size * size * 4) as usize {
            return;
        }
        let mips = generate_mips(size, &[rgba.to_vec()], self.block_mip_count.saturating_sub(1));
        for (level, mip_layers) in mips.iter().enumerate() {
            let s = (size >> level).max(1);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.block_texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                    aspect: wgpu::TextureAspect::All,
                },
                &mip_layers[0],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(s * 4),
                    rows_per_image: Some(s),
                },
                wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
            );
        }
    }

    /// Removes every loaded section mesh from the GPU (called when switching worlds).
    pub fn clear_sections(&mut self) {
        self.sections.clear();
        self.mesh_bytes = 0;
        self.stats.sections_loaded = 0;
        self.stats.mesh_bytes = 0;
    }

    /// Replaces this frame's entity triangles (camera-relative positions).
    pub fn set_entities(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, vertices: &[EntityVertex]) {
        if vertices.len() as u64 > self.entity_capacity {
            self.entity_capacity = (vertices.len() as u64).next_power_of_two();
            self.entity_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("entity vertices"),
                size: self.entity_capacity * std::mem::size_of::<EntityVertex>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !vertices.is_empty() {
            queue.write_buffer(&self.entity_buffer, 0, bytemuck::cast_slice(vertices));
        }
        self.entity_count = vertices.len() as u32;
    }

    /// Replaces this frame's translucent particle triangles (rain, snow, lightning).
    pub fn set_particles(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, vertices: &[ParticleVertex]) {
        if vertices.len() as u64 > self.particle_capacity {
            self.particle_capacity = (vertices.len() as u64).next_power_of_two();
            self.particle_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("particle vertices"),
                size: self.particle_capacity * std::mem::size_of::<ParticleVertex>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !vertices.is_empty() {
            queue.write_buffer(&self.particle_buffer, 0, bytemuck::cast_slice(vertices));
        }
        self.particle_count = vertices.len() as u32;
    }

    pub fn upload(&mut self, device: &wgpu::Device, pos: SectionPos, mesh: &SectionMesh) {
        self.remove(pos);
        let quads = (mesh.opaque.len() + mesh.cutout.len() + mesh.translucent.len()) / 4;
        if quads == 0 {
            return;
        }
        let largest =
            [mesh.opaque.len(), mesh.cutout.len(), mesh.translucent.len()].into_iter().max().unwrap_or(0) / 4;
        if largest as u32 > self.quad_capacity {
            self.quad_capacity = (largest as u32).next_power_of_two();
            self.quad_indices = Self::make_quad_indices(device, self.quad_capacity);
        }
        let mut verts = Vec::with_capacity(quads * 4);
        verts.extend_from_slice(&mesh.opaque);
        verts.extend_from_slice(&mesh.cutout);
        verts.extend_from_slice(&mesh.translucent);
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("section mesh"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.mesh_bytes += buffer.size();
        self.sections.insert(
            pos,
            GpuSection {
                buffer,
                opaque_quads: (mesh.opaque.len() / 4) as u32,
                cutout_quads: (mesh.cutout.len() / 4) as u32,
                translucent_quads: (mesh.translucent.len() / 4) as u32,
            },
        );
    }

    pub fn remove(&mut self, pos: SectionPos) {
        if let Some(s) = self.sections.remove(&pos) {
            self.mesh_bytes -= s.buffer.size();
        }
    }

    /// Frustum-culls, sorts and writes per-section origins for this frame.
    /// Returns the visible sections in front-to-back order.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        camera: DVec3,
    ) -> Vec<SectionPos> {
        let frustum = Frustum::from_matrix(view_proj);
        let mut visible: Vec<(f64, SectionPos, Vec3)> = Vec::new();
        let mut culled = 0;
        for &pos in self.sections.keys() {
            let origin = DVec3::new(pos.x as f64, pos.y as f64, pos.z as f64) * 16.0;
            let rel = (origin - camera).as_vec3();
            if frustum.intersects_box(rel, rel + Vec3::splat(16.0)) {
                let dist = (origin + DVec3::splat(8.0) - camera).length_squared();
                visible.push((dist, pos, rel));
            } else {
                culled += 1;
            }
        }
        // Front-to-back: nearby terrain fills the depth buffer first, so the
        // GPU can skip shading hidden pixels further away.
        visible.sort_by(|a, b| a.0.total_cmp(&b.0));

        if visible.len() as u64 > self.instance_capacity {
            self.instance_capacity = (visible.len() as u64).next_power_of_two();
            self.instances = Self::make_instances(device, self.instance_capacity);
        }
        let data: Vec<[f32; 4]> = visible.iter().map(|v| [v.2.x, v.2.y, v.2.z, 0.0]).collect();
        if !data.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&data));
        }
        self.stats = ChunkStats {
            sections_loaded: self.sections.len() as u32,
            sections_drawn: visible.len() as u32,
            sections_culled: culled,
            quads_drawn: 0,
            draw_calls: 0,
            mesh_bytes: self.mesh_bytes,
        };
        visible.into_iter().map(|v| v.1).collect()
    }

    /// Renders all visible opaque & cutout chunk sections into the 2048×2048 sun shadow map.
    pub fn draw_shadow_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        camera_group: &wgpu::BindGroup,
        visible: &[SectionPos],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun shadow pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.shadow_pipeline);
        pass.set_bind_group(0, camera_group, &[]);
        pass.set_index_buffer(self.quad_indices.slice(..), wgpu::IndexFormat::Uint32);
        for (i, pos) in visible.iter().enumerate() {
            let Some(s) = self.sections.get(pos) else { continue };
            let count = s.opaque_quads + s.cutout_quads;
            if count == 0 {
                continue;
            }
            pass.set_vertex_buffer(0, s.buffer.slice(..));
            let inst = i as u64 * INSTANCE_STRIDE;
            pass.set_vertex_buffer(1, self.instances.slice(inst..inst + INSTANCE_STRIDE));
            pass.draw_indexed(0..count * 6, 0, 0..1);
        }
    }

    /// Records draw calls for the visible sections (from [`prepare`](Self::prepare)).
    pub fn draw<'a>(
        &'a mut self,
        pass: &mut wgpu::RenderPass<'a>,
        camera_group: &'a wgpu::BindGroup,
        visible: &[SectionPos],
    ) {
        pass.set_bind_group(0, camera_group, &[]);
        pass.set_bind_group(1, &self.texture_bind_group, &[]);
        pass.set_index_buffer(self.quad_indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut quads = 0u64;
        let mut calls = 0u32;
        // Entities after opaque/cutout terrain would be ideal; drawing them
        // first is also correct (depth test) and keeps the pass order simple.
        if self.entity_count > 0 {
            pass.set_pipeline(&self.entity_pipeline);
            pass.set_vertex_buffer(0, self.entity_buffer.slice(..));
            pass.draw(0..self.entity_count, 0..1);
        }
        // 0 = opaque (front to back), 1 = cutout, 2 = translucent (back to front,
        // so nearer water blends over farther water).
        for pass_kind in 0..3 {
            pass.set_pipeline(match pass_kind {
                0 => &self.opaque_pipeline,
                1 => &self.cutout_pipeline,
                _ => &self.translucent_pipeline,
            });
            let order: Box<dyn Iterator<Item = (usize, &SectionPos)>> = if pass_kind == 2 {
                Box::new(visible.iter().enumerate().rev())
            } else {
                Box::new(visible.iter().enumerate())
            };
            for (i, pos) in order {
                let Some(s) = self.sections.get(pos) else { continue };
                let (count, first) = match pass_kind {
                    0 => (s.opaque_quads, 0),
                    1 => (s.cutout_quads, s.opaque_quads),
                    _ => (s.translucent_quads, s.opaque_quads + s.cutout_quads),
                };
                if count == 0 {
                    continue;
                }
                let start = first as u64 * 4 * std::mem::size_of::<PackedVertex>() as u64;
                pass.set_vertex_buffer(0, s.buffer.slice(start..));
                let inst = i as u64 * INSTANCE_STRIDE;
                pass.set_vertex_buffer(1, self.instances.slice(inst..inst + INSTANCE_STRIDE));
                pass.draw_indexed(0..count * 6, 0, 0..1);
                quads += count as u64;
                calls += 1;
            }
        }
        if self.particle_count > 0 {
            pass.set_pipeline(&self.particle_pipeline);
            pass.set_bind_group(0, camera_group, &[]);
            pass.set_vertex_buffer(0, self.particle_buffer.slice(..));
            pass.draw(0..self.particle_count, 0..1);
            calls += 1;
        }
        self.stats.quads_drawn = quads;
        self.stats.draw_calls = calls;
    }
}

/// Builds mip levels by averaging 2×2 blocks (in linear colour space, weighted
/// by alpha so transparent pixels don't darken edges). Returns
/// `levels[level][layer] = rgba bytes`.
fn generate_mips(size: u32, layers: &[Vec<u8>], max_levels: u32) -> Vec<Vec<Vec<u8>>> {
    let possible = 32 - size.leading_zeros(); // e.g. 16 → 5 levels (16,8,4,2,1)
    let levels = (max_levels + 1).min(possible).max(1);
    let to_lin = |c: u8| (c as f32 / 255.0).powf(2.2);
    let to_srgb = |c: f32| (c.max(0.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
    let mut out = vec![layers.to_vec()];
    let mut s = size;
    for _ in 1..levels {
        let ns = (s / 2).max(1);
        let prev = out.last().unwrap();
        let next: Vec<Vec<u8>> = prev
            .iter()
            .map(|src| {
                let mut dst = vec![0u8; (ns * ns * 4) as usize];
                for y in 0..ns {
                    for x in 0..ns {
                        let (mut rgb, mut a) = ([0f32; 3], 0f32);
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let i = (((y * 2 + dy) * s + x * 2 + dx) * 4) as usize;
                            let w = src[i + 3] as f32 / 255.0;
                            for c in 0..3 {
                                rgb[c] += to_lin(src[i + c]) * w;
                            }
                            a += w;
                        }
                        let o = ((y * ns + x) * 4) as usize;
                        for c in 0..3 {
                            dst[o + c] = if a > 0.0 { to_srgb(rgb[c] / a) } else { 0 };
                        }
                        dst[o + 3] = (a / 4.0 * 255.0 + 0.5) as u8;
                    }
                }
                dst
            })
            .collect();
        out.push(next);
        s = ns;
    }
    out
}

/// The view volume as planes, for "is this box on screen?" tests.
struct Frustum {
    planes: [Vec4; 5],
}

impl Frustum {
    /// Extracts left/right/bottom/top/near planes from a view-projection matrix
    /// (Gribb–Hartmann method). The far plane is omitted: our projection is
    /// infinite, and render distance limits what is loaded anyway.
    fn from_matrix(m: Mat4) -> Self {
        let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
        // Reverse-Z: visible depth is 0 ≤ z ≤ w, near plane is z ≤ w.
        Self { planes: [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 - r2] }
    }

    /// Conservative box test: false only if the box is entirely outside a plane.
    fn intersects_box(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|p| {
            // The box corner furthest along the plane normal.
            let v = Vec3::new(
                if p.x >= 0.0 { max.x } else { min.x },
                if p.y >= 0.0 { max.y } else { min.y },
                if p.z >= 0.0 { max.z } else { min.z },
            );
            p.truncate().dot(v) + p.w >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    #[test]
    fn frustum_keeps_boxes_in_front_and_culls_behind() {
        let cam = Camera { position: DVec3::ZERO, yaw_deg: 0.0, pitch_deg: 0.0, fov_deg: 70.0 };
        let f = Frustum::from_matrix(cam.view_proj(16.0 / 9.0));
        // Looking toward +Z.
        assert!(f.intersects_box(Vec3::new(-8.0, -8.0, 20.0), Vec3::new(8.0, 8.0, 36.0)), "ahead");
        assert!(!f.intersects_box(Vec3::new(-8.0, -8.0, -36.0), Vec3::new(8.0, 8.0, -20.0)), "behind");
        assert!(!f.intersects_box(Vec3::new(200.0, -8.0, 20.0), Vec3::new(216.0, 8.0, 36.0)), "far right");
        assert!(f.intersects_box(Vec3::new(-8.0, -8.0, -8.0), Vec3::new(8.0, 8.0, 8.0)), "around camera");
    }

    #[test]
    fn mips_halve_and_preserve_colour() {
        let layer = [200u8, 100, 50, 255].repeat(16 * 16);
        let mips = generate_mips(16, &[layer], 4);
        assert_eq!(mips.len(), 5);
        assert_eq!(mips[4][0].len(), 4); // 1×1
        let px = &mips[2][0][..4];
        assert!((px[0] as i32 - 200).abs() <= 1 && (px[1] as i32 - 100).abs() <= 1 && px[3] == 255);
        assert_eq!(generate_mips(16, &[vec![0; 1024]], 0).len(), 1, "mips disabled");
    }
}
