use eframe::egui::{self, Color32, Visuals};

use crate::config::{Rgb, ThemeSettings};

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
}

pub const PALETTE_SIZE: usize = 12;

impl Theme {
	pub fn from_settings(settings: &ThemeSettings) -> Self {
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
		}
	}

	pub fn apply(&self, context: &egui::Context) {
		let mut visuals = Visuals::dark();

		visuals.selection.bg_fill = self.accent.gamma_multiply(0.6);
		visuals.selection.stroke.color = self.accent;
		visuals.hyperlink_color = self.accent;
		visuals.widgets.active.bg_fill = self.accent.gamma_multiply(0.8);

		context.set_visuals(visuals);
	}

	pub fn palette_color(&self, index: usize) -> Color32 {
		self.palette[index % PALETTE_SIZE]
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
