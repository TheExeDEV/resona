use eframe::egui::{self, CornerRadius, Rect, Sense, Ui, Vec2};

use super::Theme;
use crate::config::UiSettings;
use crate::dsp::units::gain_to_db;

const SEGMENTS: usize = 24;
const SEGMENT_GAP: f32 = 1.0;
const CLIP_DB: f32 = 0.0;
const CLIP_INDICATOR: f32 = 4.0;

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

		self.paint(ui, theme, rect);

		response.on_hover_text(format!("{:.1} dB", self.level_db))
	}

	fn paint(&self, ui: &Ui, theme: &Theme, rect: Rect) {
		let painter = ui.painter_at(rect);
		let vertical = rect.height() > rect.width();
		let range = CLIP_DB - self.floor_db;
		let lit = ((self.level_db - self.floor_db) / range * SEGMENTS as f32).ceil() as usize;

		painter.rect_filled(rect, CornerRadius::same(2), ui.visuals().extreme_bg_color);

		for index in 0..lit.min(SEGMENTS) {
			let segment_db = self.floor_db + range * (index as f32 + 1.0) / SEGMENTS as f32;
			let segment = if vertical {
				let height = rect.height() / SEGMENTS as f32;
				let bottom = rect.bottom() - index as f32 * height;

				Rect::from_min_max(
					egui::pos2(rect.left() + SEGMENT_GAP, bottom - height + SEGMENT_GAP),
					egui::pos2(rect.right() - SEGMENT_GAP, bottom - SEGMENT_GAP),
				)
			} else {
				let width = rect.width() / SEGMENTS as f32;
				let left = rect.left() + index as f32 * width;

				Rect::from_min_max(
					egui::pos2(left + SEGMENT_GAP, rect.top() + SEGMENT_GAP),
					egui::pos2(left + width - SEGMENT_GAP, rect.bottom() - SEGMENT_GAP),
				)
			};

			painter.rect_filled(segment, CornerRadius::ZERO, theme.meter_color(segment_db));
		}

		if self.clipped {
			let indicator = if vertical {
				Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + CLIP_INDICATOR))
			} else {
				Rect::from_min_max(egui::pos2(rect.right() - CLIP_INDICATOR, rect.top()), rect.max)
			};

			painter.rect_filled(indicator, CornerRadius::ZERO, theme.meter_high);
		}
	}
}
