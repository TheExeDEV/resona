use eframe::egui::{self, CornerRadius, Rect, Sense, Ui, Vec2};

use super::Theme;
use crate::config::UiSettings;
use crate::dsp::units::gain_to_db;

const SEGMENTS: usize = 24;
const SEGMENT_GAP: f32 = 1.0;
const CLIP_DB: f32 = 0.0;

#[derive(Clone, Copy, Debug)]
pub struct LevelMeter {
	floor_db: f32,
	falloff_db_per_second: f32,
	level_db: f32,
	clipped: bool,
}

impl LevelMeter {
	pub fn new(settings: &UiSettings) -> Self {
		Self {
			floor_db: settings.meter_floor_db.min(CLIP_DB - 1.0),
			falloff_db_per_second: settings.meter_falloff_db_per_second.max(0.0),
			level_db: settings.meter_floor_db,
			clipped: false,
		}
	}

	pub fn update(&mut self, peak: f32, elapsed_seconds: f32) {
		let peak_db = gain_to_db(peak);
		let fallen = self.level_db - self.falloff_db_per_second * elapsed_seconds.max(0.0);

		self.level_db = peak_db.max(fallen).max(self.floor_db);
		self.clipped |= peak_db >= CLIP_DB;
	}

	pub fn level_db(&self) -> f32 {
		self.level_db
	}

	pub fn is_animating(&self) -> bool {
		self.level_db > self.floor_db
	}

	pub fn show(&mut self, ui: &mut Ui, theme: &Theme, size: Vec2) -> egui::Response {
		let (rect, response) = ui.allocate_exact_size(size, Sense::click());

		if response.clicked() {
			self.clipped = false;
		}

		let painter = ui.painter_at(rect);
		let visuals = ui.visuals();

		painter.rect_filled(rect, CornerRadius::same(2), visuals.extreme_bg_color);

		let range = CLIP_DB - self.floor_db;
		let segment_width = rect.width() / SEGMENTS as f32;
		let lit = ((self.level_db - self.floor_db) / range * SEGMENTS as f32).ceil() as usize;

		for index in 0..lit.min(SEGMENTS) {
			let segment_db = self.floor_db + range * (index as f32 + 1.0) / SEGMENTS as f32;
			let left = rect.left() + index as f32 * segment_width;
			let segment = Rect::from_min_max(
				egui::pos2(left + SEGMENT_GAP, rect.top() + SEGMENT_GAP),
				egui::pos2(left + segment_width - SEGMENT_GAP, rect.bottom() - SEGMENT_GAP),
			);

			painter.rect_filled(segment, CornerRadius::ZERO, theme.meter_color(segment_db));
		}

		if self.clipped {
			let indicator = Rect::from_min_max(egui::pos2(rect.right() - 4.0, rect.top()), rect.max);

			painter.rect_filled(indicator, CornerRadius::ZERO, theme.meter_high);
		}

		response.on_hover_text(format!("{:.1} dB — click to reset clip", self.level_db))
	}
}
