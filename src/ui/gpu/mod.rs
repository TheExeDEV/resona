use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};

use bytemuck::{Pod, Zeroable};
use eframe::egui::PaintCallbackInfo;
use eframe::egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu;

pub const BLOB_COUNT: usize = 6;
pub const SAMPLE_COUNT: u16 = 1;

const SHADER_SOURCE: &str = include_str!("surface.wgsl");
const INITIAL_CAPACITY: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SceneUniform {
	pub screen: [f32; 4],
	pub pointer: [f32; 4],
	pub params: [f32; 4],
	pub motion: [f32; 4],
	pub base: [f32; 4],
	pub audio: [f32; 4],
	pub material: [f32; 4],
	pub blobs: [[f32; 4]; BLOB_COUNT],
	pub colors: [[f32; 4]; BLOB_COUNT],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SurfaceUniform {
	pub rect: [f32; 4],
	pub geometry: [f32; 4],
	pub style: [f32; 4],
	pub tint: [f32; 4],
	pub tint2: [f32; 4],
}

#[derive(Debug)]
struct SurfacePipeline {
	pipeline: wgpu::RenderPipeline,
	layout: wgpu::BindGroupLayout,
	scene: wgpu::Buffer,
	surfaces: wgpu::Buffer,
	bind_group: wgpu::BindGroup,
	stride: u64,
	capacity: usize,
	pending: Vec<SurfaceUniform>,
	staging: Vec<u8>,
	frame: u64,
	uploaded: bool,
}

pub fn install(render_state: &RenderState) {
	let pipeline = SurfacePipeline::new(&render_state.device, render_state.target_format);

	render_state.renderer.write().callback_resources.insert(pipeline);
}

impl SurfacePipeline {
	fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
		let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
		let stride = (size_of::<SurfaceUniform>() as u64).div_ceil(alignment) * alignment;
		let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
			label: Some("resona_surfaces"),
			source: wgpu::ShaderSource::Wgsl(SHADER_SOURCE.into()),
		});
		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("resona_surfaces"),
			entries: &[
				uniform_entry(0, false, size_of::<SceneUniform>()),
				uniform_entry(1, true, size_of::<SurfaceUniform>()),
			],
		});
		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
			label: Some("resona_surfaces"),
			bind_group_layouts: &[Some(&layout)],
			immediate_size: 0,
		});
		let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("resona_surfaces"),
			layout: Some(&pipeline_layout),
			vertex: wgpu::VertexState {
				module: &shader,
				entry_point: Some("vs_main"),
				compilation_options: wgpu::PipelineCompilationOptions::default(),
				buffers: &[],
			},
			primitive: wgpu::PrimitiveState::default(),
			depth_stencil: None,
			multisample: wgpu::MultisampleState {
				count: u32::from(SAMPLE_COUNT.max(1)),
				mask: !0,
				alpha_to_coverage_enabled: false,
			},
			fragment: Some(wgpu::FragmentState {
				module: &shader,
				entry_point: Some("fs_main"),
				compilation_options: wgpu::PipelineCompilationOptions::default(),
				targets: &[Some(wgpu::ColorTargetState {
					format,
					blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
					write_mask: wgpu::ColorWrites::ALL,
				})],
			}),
			multiview_mask: None,
			cache: None,
		});
		let scene = device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("resona_scene"),
			size: size_of::<SceneUniform>() as u64,
			usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
			mapped_at_creation: false,
		});
		let surfaces = surface_buffer(device, stride, INITIAL_CAPACITY);
		let bind_group = bind_group(device, &layout, &scene, &surfaces);

		Self {
			pipeline,
			layout,
			scene,
			surfaces,
			bind_group,
			stride,
			capacity: INITIAL_CAPACITY,
			pending: Vec::with_capacity(INITIAL_CAPACITY),
			staging: Vec::new(),
			frame: u64::MAX,
			uploaded: false,
		}
	}

	fn begin_frame(&mut self, frame: u64) {
		if self.frame != frame {
			self.frame = frame;
			self.pending.clear();
			self.uploaded = false;
		}
	}

	fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
		if self.uploaded || self.pending.is_empty() {
			return;
		}

		if self.pending.len() > self.capacity {
			self.capacity = self.pending.len().next_power_of_two();
			self.surfaces = surface_buffer(device, self.stride, self.capacity);
			self.bind_group = bind_group(device, &self.layout, &self.scene, &self.surfaces);
		}

		let stride = self.stride as usize;
		self.staging.clear();
		self.staging.resize(stride * self.pending.len(), 0);

		for (index, surface) in self.pending.iter().enumerate() {
			let start = index * stride;
			let bytes = bytemuck::bytes_of(surface);

			self.staging[start..start + bytes.len()].copy_from_slice(bytes);
		}

		queue.write_buffer(&self.surfaces, 0, &self.staging);
		self.uploaded = true;
	}
}

#[derive(Debug)]
pub struct SurfaceCallback {
	frame: u64,
	scene: Option<SceneUniform>,
	surface: SurfaceUniform,
	slot: AtomicU32,
}

impl SurfaceCallback {
	pub fn new(frame: u64, scene: Option<SceneUniform>, surface: SurfaceUniform) -> Self {
		Self {
			frame,
			scene,
			surface,
			slot: AtomicU32::new(u32::MAX),
		}
	}
}

impl CallbackTrait for SurfaceCallback {
	fn prepare(
		&self,
		_device: &wgpu::Device,
		queue: &wgpu::Queue,
		_screen_descriptor: &ScreenDescriptor,
		_egui_encoder: &mut wgpu::CommandEncoder,
		callback_resources: &mut CallbackResources,
	) -> Vec<wgpu::CommandBuffer> {
		let Some(pipeline) = callback_resources.get_mut::<SurfacePipeline>() else {
			return Vec::new();
		};

		pipeline.begin_frame(self.frame);

		if let Some(scene) = &self.scene {
			queue.write_buffer(&pipeline.scene, 0, bytemuck::bytes_of(scene));
		}

		self.slot.store(pipeline.pending.len() as u32, Ordering::Relaxed);
		pipeline.pending.push(self.surface);

		Vec::new()
	}

	fn finish_prepare(
		&self,
		device: &wgpu::Device,
		queue: &wgpu::Queue,
		_egui_encoder: &mut wgpu::CommandEncoder,
		callback_resources: &mut CallbackResources,
	) -> Vec<wgpu::CommandBuffer> {
		if let Some(pipeline) = callback_resources.get_mut::<SurfacePipeline>() {
			pipeline.upload(device, queue);
		}

		Vec::new()
	}

	fn paint(
		&self,
		_info: PaintCallbackInfo,
		render_pass: &mut wgpu::RenderPass<'static>,
		callback_resources: &CallbackResources,
	) {
		let Some(pipeline) = callback_resources.get::<SurfacePipeline>() else {
			return;
		};
		let slot = self.slot.load(Ordering::Relaxed);

		if slot == u32::MAX || slot as usize >= pipeline.pending.len() {
			return;
		}

		let offset = (u64::from(slot) * pipeline.stride) as wgpu::DynamicOffset;

		render_pass.set_pipeline(&pipeline.pipeline);
		render_pass.set_bind_group(0, &pipeline.bind_group, &[offset]);
		render_pass.draw(0..3, 0..1);
	}
}

fn uniform_entry(binding: u32, dynamic: bool, size: usize) -> wgpu::BindGroupLayoutEntry {
	wgpu::BindGroupLayoutEntry {
		binding,
		visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
		ty: wgpu::BindingType::Buffer {
			ty: wgpu::BufferBindingType::Uniform,
			has_dynamic_offset: dynamic,
			min_binding_size: NonZeroU64::new(size as u64),
		},
		count: None,
	}
}

fn surface_buffer(device: &wgpu::Device, stride: u64, capacity: usize) -> wgpu::Buffer {
	device.create_buffer(&wgpu::BufferDescriptor {
		label: Some("resona_surfaces"),
		size: stride * capacity as u64,
		usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
		mapped_at_creation: false,
	})
}

fn bind_group(
	device: &wgpu::Device,
	layout: &wgpu::BindGroupLayout,
	scene: &wgpu::Buffer,
	surfaces: &wgpu::Buffer,
) -> wgpu::BindGroup {
	device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("resona_surfaces"),
		layout,
		entries: &[
			wgpu::BindGroupEntry {
				binding: 0,
				resource: scene.as_entire_binding(),
			},
			wgpu::BindGroupEntry {
				binding: 1,
				resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
					buffer: surfaces,
					offset: 0,
					size: NonZeroU64::new(size_of::<SurfaceUniform>() as u64),
				}),
			},
		],
	})
}
