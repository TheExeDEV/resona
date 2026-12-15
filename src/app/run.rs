use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use thiserror::Error;

use super::{AudioSession, ResonaApp};
use crate::config::{APP_NAME, GpuBackend, Settings, settings_path};
use crate::ui::gpu::SAMPLE_COUNT;

const MIN_WINDOW_SIZE: [f32; 2] = [720.0, 420.0];
const FALLBACK_BACKENDS: [wgpu::Backend; 2] = [wgpu::Backend::Dx12, wgpu::Backend::Gl];

#[derive(Debug, Error)]
pub enum AppError {
	#[error("cannot start the interface: {0}")]
	Interface(#[from] eframe::Error),
}

pub fn run() -> Result<(), AppError> {
	let settings_path = settings_path();
	let settings = settings_path
		.as_deref()
		.map(Settings::load_or_create)
		.unwrap_or_default();

	if let Some(path) = &settings_path {
		log::info!("settings: {}", path.display());
	}

	let audio = AudioSession::start(&settings).map_err(|error| {
		log::error!("{error}");

		error.to_string()
	});

	let options = eframe::NativeOptions {
		viewport: egui::ViewportBuilder::default()
			.with_title(APP_NAME)
			.with_inner_size([settings.ui.window_width, settings.ui.window_height])
			.with_maximized(settings.ui.start_maximized)
			.with_min_inner_size(MIN_WINDOW_SIZE),
		renderer: eframe::Renderer::Wgpu,
		multisampling: SAMPLE_COUNT,
		wgpu_options: wgpu_options(settings.appearance.gpu_backend),
		..Default::default()
	};

	eframe::run_native(
		APP_NAME,
		options,
		Box::new(move |creation| Ok(Box::new(ResonaApp::new(creation, settings, settings_path, audio)))),
	)?;

	Ok(())
}

fn wgpu_options(backend: GpuBackend) -> WgpuConfiguration {
	let preference = preferred_backends(backend);
	let mut setup = WgpuSetupCreateNew::without_display_handle();

	setup.instance_descriptor.backends = preference
		.iter()
		.fold(wgpu::Backends::empty(), |backends, backend| {
			backends | wgpu::Backends::from(*backend)
		});
	setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
		pick_adapter(adapters, surface, &preference)
	}));

	WgpuConfiguration {
		wgpu_setup: WgpuSetup::CreateNew(setup),
		..Default::default()
	}
}

fn preferred_backends(backend: GpuBackend) -> Vec<wgpu::Backend> {
	let native = if cfg!(target_vendor = "apple") {
		wgpu::Backend::Metal
	} else {
		wgpu::Backend::Vulkan
	};
	let first = match backend {
		GpuBackend::Auto => native,
		GpuBackend::Vulkan => wgpu::Backend::Vulkan,
		GpuBackend::Metal => wgpu::Backend::Metal,
		GpuBackend::Dx12 => wgpu::Backend::Dx12,
		GpuBackend::Opengl => wgpu::Backend::Gl,
	};
	let mut order = Vec::with_capacity(FALLBACK_BACKENDS.len() + 2);

	for candidate in [first, native].into_iter().chain(FALLBACK_BACKENDS) {
		if !order.contains(&candidate) {
			order.push(candidate);
		}
	}

	order
}

fn pick_adapter(
	adapters: &[wgpu::Adapter],
	surface: Option<&wgpu::Surface<'_>>,
	preference: &[wgpu::Backend],
) -> Result<wgpu::Adapter, String> {
	let rank = |adapter: &wgpu::Adapter| {
		let info = adapter.get_info();
		let backend = preference
			.iter()
			.position(|candidate| *candidate == info.backend)
			.unwrap_or(preference.len());
		let device = match info.device_type {
			wgpu::DeviceType::DiscreteGpu => 0,
			wgpu::DeviceType::IntegratedGpu => 1,
			wgpu::DeviceType::VirtualGpu => 2,
			wgpu::DeviceType::Other => 3,
			wgpu::DeviceType::Cpu => 4,
		};

		(backend, device)
	};

	adapters
		.iter()
		.filter(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)))
		.min_by_key(|adapter| rank(adapter))
		.cloned()
		.ok_or_else(|| "no graphics adapter can draw to this window".to_owned())
}
