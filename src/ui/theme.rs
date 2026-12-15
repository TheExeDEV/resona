use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke, Visuals, vec2};

use super::motion::SpringParams;
use crate::config::{AppearanceSettings, BackdropStyle, Rgb, ThemeSettings};

const TEXT: Color32 = Color32::from_rgb(0xD9, 0xDD, 0xE6);
const TEXT_STRONG: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xFA);
const TEXT_WEAK: Color32 = Color32::from_rgb(0x84, 0x8B, 0x99);
const MENU_RADIUS: u8 = 12;
const WINDOW_RADIUS: u8 = 20;
const POPUP_ALPHA: u8 = 236;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
	pub base: Color32,
	pub lights: [Color32; 3],
	pub idle_light: f32,
	pub backdrop: BackdropStyle,
	pub refraction: f32,
	pub dispersion: f32,
	pub bevel: f32,
	pub specular: f32,
	pub ambient_motion: bool,
	pub ambient_fps: u32,
	pub audio_reactive: bool,
	pub depth_grid: bool,
	pub parallax: f32,
	pub frost: f32,
	pub tint: f32,
	pub grain: f32,
	pub reveal_radius: f32,
	pub gap: f32,
	pub radius: f32,
	pub elevation: f32,
	pub spring: SpringParams,
}

impl Glass {
	fn from_settings(settings: &AppearanceSettings) -> Self {
		Self {
			base: color(settings.base),
			lights: [
				color(settings.light_low),
				color(settings.light_mid),
				color(settings.light_high),
			],
			idle_light: settings.idle_light,
			backdrop: settings.backdrop,
			refraction: settings.refraction,
			dispersion: settings.dispersion,
			bevel: settings.bevel,
			specular: settings.specular,
			ambient_motion: settings.ambient_motion,
			ambient_fps: settings.ambient_fps,
			audio_reactive: settings.audio_reactive,
			depth_grid: settings.depth_grid,
			parallax: settings.parallax,
			frost: settings.frost,
			tint: settings.glass_tint,
			grain: settings.grain,
			reveal_radius: settings.reveal_radius,
			gap: settings.panel_gap,
			radius: settings.panel_radius,
			elevation: settings.elevation,
			spring: SpringParams {
				stiffness: settings.spring_stiffness,
				damping: settings.spring_damping,
			},
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
	pub accent: Color32,
	pub meter_low: Color32,
	pub meter_mid: Color32,
	pub meter_high: Color32,
	pub meter_mid_threshold_db: f32,
	pub meter_high_threshold_db: f32,
	pub white_key: Color32,
	pub black_key: Color32,
	pub step_off: Color32,
	pub step_off_alternate: Color32,
	pub note: Color32,
	pub waveform: Color32,
	pub selection: Color32,
	pub playhead: Color32,
	pub song_playhead: Color32,
	pub palette: [Color32; PALETTE_SIZE],
	pub background: Color32,
	pub panel: Color32,
	pub window: Color32,
	pub stripe: Color32,
	pub widget: Color32,
	pub widget_hovered: Color32,
	pub corner_radius: u8,
	pub glass: Glass,
}

pub const PALETTE_SIZE: usize = 12;

impl Theme {
	pub fn from_settings(settings: &ThemeSettings, appearance: &AppearanceSettings) -> Self {
		Self {
			accent: color(settings.accent),
			meter_low: color(settings.meter_low),
			meter_mid: color(settings.meter_mid),
			meter_high: color(settings.meter_high),
			meter_mid_threshold_db: settings.meter_mid_threshold_db,
			meter_high_threshold_db: settings.meter_high_threshold_db,
			white_key: color(settings.white_key),
			black_key: color(settings.black_key),
			step_off: color(settings.step_off),
			step_off_alternate: color(settings.step_off_alternate),
			note: color(settings.note),
			waveform: color(settings.waveform),
			selection: color(settings.selection),
			playhead: color(settings.playhead),
			song_playhead: color(settings.song_playhead),
			palette: palette(&settings.palette, settings.accent),
			background: color(settings.background),
			panel: color(settings.panel),
			window: color(settings.window),
			stripe: color(settings.stripe),
			widget: color(settings.widget),
			widget_hovered: color(settings.widget_hovered),
			corner_radius: settings.corner_radius,
			glass: Glass::from_settings(appearance),
		}
	}

	pub fn apply(&self, context: &egui::Context) {
		let visuals = self.visuals();

		context.all_styles_mut(|style| {
			style.visuals = visuals.clone();
			style.spacing.item_spacing = vec2(8.0, 8.0);
			style.spacing.button_padding = vec2(12.0, 4.0);
			style.spacing.interact_size.y = 24.0;
			style.spacing.menu_margin = egui::Margin::same(8);
			style.spacing.window_margin = egui::Margin::same(12);
			style.animation_time = 0.18;
		});
	}

	fn visuals(&self) -> Visuals {
		let mut visuals = Visuals::dark();
		let radius = CornerRadius::same(self.corner_radius);
		let hairline = Stroke::new(1.0, Color32::from_white_alpha(16));

		visuals.panel_fill = Color32::TRANSPARENT;
		visuals.window_fill = with_alpha(self.window, POPUP_ALPHA);
		visuals.window_stroke = Stroke::new(1.0, Color32::from_white_alpha(26));
		visuals.window_corner_radius = CornerRadius::same(WINDOW_RADIUS);
		visuals.menu_corner_radius = CornerRadius::same(MENU_RADIUS);
		visuals.window_shadow = Shadow {
			offset: [0, 18],
			blur: 48,
			spread: 0,
			color: Color32::from_black_alpha(150),
		};
		visuals.popup_shadow = Shadow {
			offset: [0, 10],
			blur: 30,
			spread: 0,
			color: Color32::from_black_alpha(130),
		};
		visuals.extreme_bg_color = Color32::from_black_alpha(110);
		visuals.faint_bg_color = Color32::from_white_alpha(5);
		visuals.code_bg_color = Color32::from_black_alpha(90);
		visuals.hyperlink_color = self.accent;
		visuals.selection.bg_fill = self.accent.gamma_multiply(0.45);
		visuals.selection.stroke = Stroke::new(1.0, self.accent);
		visuals.slider_trailing_fill = true;
		visuals.striped = false;
		visuals.weak_text_color = Some(TEXT_WEAK);

		let widgets = &mut visuals.widgets;
		widgets.noninteractive.bg_fill = Color32::from_white_alpha(6);
		widgets.noninteractive.weak_bg_fill = Color32::from_white_alpha(4);
		widgets.noninteractive.bg_stroke = hairline;
		widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
		widgets.noninteractive.corner_radius = radius;

		widgets.inactive.bg_fill = Color32::from_white_alpha(16);
		widgets.inactive.weak_bg_fill = Color32::from_white_alpha(11);
		widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(10));
		widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
		widgets.inactive.corner_radius = radius;

		widgets.hovered.bg_fill = Color32::from_white_alpha(30);
		widgets.hovered.weak_bg_fill = Color32::from_white_alpha(24);
		widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(46));
		widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT_STRONG);
		widgets.hovered.corner_radius = radius;
		widgets.hovered.expansion = 1.0;

		widgets.active.bg_fill = self.accent.gamma_multiply(0.75);
		widgets.active.weak_bg_fill = self.accent.gamma_multiply(0.55);
		widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
		widgets.active.fg_stroke = Stroke::new(2.0, TEXT_STRONG);
		widgets.active.corner_radius = radius;
		widgets.active.expansion = 1.0;

		widgets.open.bg_fill = Color32::from_white_alpha(22);
		widgets.open.weak_bg_fill = Color32::from_white_alpha(18);
		widgets.open.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(36));
		widgets.open.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
		widgets.open.corner_radius = radius;

		visuals
	}

	pub fn palette_color(&self, index: usize) -> Color32 {
		self.palette[index % PALETTE_SIZE]
	}

	pub fn signal_color(&self, level_db: f32) -> Color32 {
		let mid = self.meter_mid_threshold_db;
		let high = self.meter_high_threshold_db;

		if level_db >= high {
			self.meter_high
		} else if level_db >= mid {
			let amount = (level_db - mid) / (high - mid).max(f32::EPSILON);

			self.meter_mid.lerp_to_gamma(self.meter_high, amount)
		} else {
			let floor = mid * 3.0;
			let amount = ((level_db - floor) / (mid - floor).max(f32::EPSILON)).clamp(0.0, 1.0);

			self.meter_low.lerp_to_gamma(self.meter_mid, amount * amount)
		}
	}

	pub fn meter_color(&self, level_db: f32) -> Color32 {
		if level_db >= self.meter_high_threshold_db {
			self.meter_high
		} else if level_db >= self.meter_mid_threshold_db {
			self.meter_mid
		} else {
			self.meter_low
		}
	}
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
	Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn color(rgb: Rgb) -> Color32 {
	Color32::from_rgb(rgb.red, rgb.green, rgb.blue)
}

fn palette(colors: &[Rgb], fallback: Rgb) -> [Color32; PALETTE_SIZE] {
	std::array::from_fn(|index| {
		let rgb = if colors.is_empty() {
			fallback
		} else {
			colors[index % colors.len()]
		};

		color(rgb)
	})
}
