use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::{Rgb, ThemePreset};

pub const APPEARANCE_REVISION: u32 = 5;

const CALM_GLASS_REVISION: u32 = 4;

const AMBIENT_FPS_RANGE: RangeInclusive<u32> = 1..=240;
const PARALLAX_RANGE: RangeInclusive<f32> = 0.0..=200.0;
const FROST_RANGE: RangeInclusive<f32> = 0.0..=200.0;
const UNIT_RANGE: RangeInclusive<f32> = 0.0..=1.0;
const REVEAL_RANGE: RangeInclusive<f32> = 0.0..=600.0;
const GAP_RANGE: RangeInclusive<f32> = 0.0..=32.0;
const RADIUS_RANGE: RangeInclusive<f32> = 0.0..=48.0;
const ELEVATION_RANGE: RangeInclusive<f32> = 0.0..=96.0;
const STIFFNESS_RANGE: RangeInclusive<f32> = 1.0..=2000.0;
const DAMPING_RANGE: RangeInclusive<f32> = 0.05..=2.0;
const REFRACTION_RANGE: RangeInclusive<f32> = 0.0..=60.0;
const BEVEL_RANGE: RangeInclusive<f32> = 1.0..=48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuBackend {
	#[default]
	Auto,
	Vulkan,
	Metal,
	Dx12,
	Opengl,
}

impl GpuBackend {
	pub const ALL: [Self; 5] = [Self::Auto, Self::Vulkan, Self::Metal, Self::Dx12, Self::Opengl];

	pub fn label(self) -> &'static str {
		match self {
			Self::Auto => "Automatic",
			Self::Vulkan => "Vulkan",
			Self::Metal => "Metal",
			Self::Dx12 => "DirectX 12",
			Self::Opengl => "OpenGL",
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackdropStyle {
	#[default]
	Stage,
	Mesh,
	Waves,
	Vinyl,
}

impl BackdropStyle {
	pub const ALL: [Self; 4] = [Self::Stage, Self::Mesh, Self::Waves, Self::Vinyl];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Stage => "Stage lights",
			Self::Mesh => "Mesh gradient",
			Self::Waves => "Waves",
			Self::Vinyl => "Vinyl",
		}
	}

	pub const fn shader_code(self) -> f32 {
		match self {
			Self::Stage => 0.0,
			Self::Mesh => 1.0,
			Self::Waves => 2.0,
			Self::Vinyl => 3.0,
		}
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
	#[serde(default)]
	pub revision: u32,
	pub gpu_backend: GpuBackend,
	pub preset: ThemePreset,
	pub backdrop: BackdropStyle,
	pub ambient_motion: bool,
	pub ambient_fps: u32,
	pub audio_reactive: bool,
	pub depth_grid: bool,
	pub parallax: f32,
	pub frost: f32,
	pub glass_tint: f32,
	pub grain: f32,
	pub reveal_radius: f32,
	pub refraction: f32,
	pub dispersion: f32,
	pub bevel: f32,
	pub specular: f32,
	pub idle_light: f32,
	pub panel_gap: f32,
	pub panel_radius: f32,
	pub elevation: f32,
	pub spring_stiffness: f32,
	pub spring_damping: f32,
	pub base: Rgb,
	pub light_low: Rgb,
	pub light_mid: Rgb,
	pub light_high: Rgb,
}

impl AppearanceSettings {
	pub fn sanitized(mut self) -> Self {
		let defaults = Self::default();

		if self.revision == CALM_GLASS_REVISION {
			self.revision = APPEARANCE_REVISION;
			self.frost = defaults.frost;
			self.refraction = defaults.refraction;
			self.dispersion = defaults.dispersion;
			self.specular = defaults.specular;
			self.glass_tint = self.glass_tint.max(defaults.glass_tint);
		}

		if self.revision < APPEARANCE_REVISION {
			return defaults;
		}

		self.ambient_fps = self
			.ambient_fps
			.clamp(*AMBIENT_FPS_RANGE.start(), *AMBIENT_FPS_RANGE.end());
		self.parallax = clamp(self.parallax, &PARALLAX_RANGE, defaults.parallax);
		self.frost = clamp(self.frost, &FROST_RANGE, defaults.frost);
		self.glass_tint = clamp(self.glass_tint, &UNIT_RANGE, defaults.glass_tint);
		self.grain = clamp(self.grain, &UNIT_RANGE, defaults.grain);
		self.reveal_radius = clamp(self.reveal_radius, &REVEAL_RANGE, defaults.reveal_radius);
		self.refraction = clamp(self.refraction, &REFRACTION_RANGE, defaults.refraction);
		self.dispersion = clamp(self.dispersion, &UNIT_RANGE, defaults.dispersion);
		self.bevel = clamp(self.bevel, &BEVEL_RANGE, defaults.bevel);
		self.specular = clamp(self.specular, &UNIT_RANGE, defaults.specular);
		self.idle_light = clamp(self.idle_light, &UNIT_RANGE, defaults.idle_light);
		self.panel_gap = clamp(self.panel_gap, &GAP_RANGE, defaults.panel_gap);
		self.panel_radius = clamp(self.panel_radius, &RADIUS_RANGE, defaults.panel_radius);
		self.elevation = clamp(self.elevation, &ELEVATION_RANGE, defaults.elevation);
		self.spring_stiffness = clamp(self.spring_stiffness, &STIFFNESS_RANGE, defaults.spring_stiffness);
		self.spring_damping = clamp(self.spring_damping, &DAMPING_RANGE, defaults.spring_damping);

		self
	}
}

impl Default for AppearanceSettings {
	fn default() -> Self {
		Self {
			revision: APPEARANCE_REVISION,
			gpu_backend: GpuBackend::Auto,
			preset: ThemePreset::Studio,
			backdrop: BackdropStyle::Stage,
			ambient_motion: true,
			ambient_fps: 30,
			audio_reactive: true,
			depth_grid: true,
			parallax: 28.0,
			frost: 64.0,
			glass_tint: 0.72,
			grain: 0.3,
			reveal_radius: 180.0,
			refraction: 0.0,
			dispersion: 0.0,
			bevel: 18.0,
			specular: 0.0,
			idle_light: 0.16,
			panel_gap: 8.0,
			panel_radius: 20.0,
			elevation: 26.0,
			spring_stiffness: 260.0,
			spring_damping: 0.8,
			base: Rgb::new(0x0B, 0x0E, 0x14),
			light_low: Rgb::new(0xFF, 0x5A, 0x36),
			light_mid: Rgb::new(0xFF, 0xB5, 0x47),
			light_high: Rgb::new(0x46, 0xC8, 0xFF),
		}
	}
}

fn clamp(value: f32, range: &RangeInclusive<f32>, fallback: f32) -> f32 {
	if value.is_finite() {
		value.clamp(*range.start(), *range.end())
	} else {
		fallback
	}
}
