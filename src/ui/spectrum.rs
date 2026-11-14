use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, pos2};

use super::Theme;
use crate::config::UiSettings;
use crate::dsp::fft::{fft, hann_window};
use crate::dsp::units::gain_to_db;

pub const MIN_FREQUENCY: f32 = 20.0;
pub const MAX_FREQUENCY: f32 = 20_000.0;
const BAR_GAP: f32 = 1.0;

#[derive(Clone, Debug)]
pub struct Spectrum {
	size: usize,
	sample_rate: f32,
	floor_db: f32,
	falloff_db_per_second: f32,
	window: Vec<f32>,
	window_gain: f32,
	history: Vec<f32>,
	write: usize,
	real: Vec<f32>,
	imaginary: Vec<f32>,
	levels: Vec<f32>,
	incoming: Vec<f32>,
}

impl Spectrum {
	pub fn new(settings: &UiSettings, sample_rate: f32) -> Self {
		let size = settings.spectrum_fft_size.max(2).next_power_of_two();
		let window = hann_window(size);
		let window_gain = window.iter().sum::<f32>().max(f32::MIN_POSITIVE) / 2.0;

		Self {
			size,
			sample_rate,
			floor_db: settings.spectrum_floor_db,
			falloff_db_per_second: settings.spectrum_falloff_db_per_second.max(0.0),
			window,
			window_gain,
			history: vec![0.0; size],
			write: 0,
			real: vec![0.0; size],
			imaginary: vec![0.0; size],
			levels: vec![settings.spectrum_floor_db; size / 2],
			incoming: Vec::with_capacity(size * 2),
		}
	}

	pub fn set_sample_rate(&mut self, sample_rate: f32) {
		self.sample_rate = sample_rate;
	}

	pub fn incoming_mut(&mut self) -> &mut Vec<f32> {
		&mut self.incoming
	}

	pub fn floor_db(&self) -> f32 {
		self.floor_db
	}

	pub fn is_active(&self) -> bool {
		self.levels.iter().any(|&level| level > self.floor_db)
	}

	pub fn update(&mut self, elapsed_seconds: f32) {
		let fresh = !self.incoming.is_empty();

		for &sample in &self.incoming {
			self.history[self.write] = sample;
			self.write = (self.write + 1) % self.size;
		}

		self.incoming.clear();

		let fall = self.falloff_db_per_second * elapsed_seconds.max(0.0);

		if !fresh {
			for level in &mut self.levels {
				*level = (*level - fall).max(self.floor_db);
			}

			return;
		}

		for index in 0..self.size {
			self.real[index] = self.history[(self.write + index) % self.size] * self.window[index];
			self.imaginary[index] = 0.0;
		}

		fft(&mut self.real, &mut self.imaginary);

		for (bin, level) in self.levels.iter_mut().enumerate() {
			let magnitude = (self.real[bin].powi(2) + self.imaginary[bin].powi(2)).sqrt() / self.window_gain;
			let db = gain_to_db(magnitude).max(self.floor_db);

			*level = db.max(*level - fall);
		}
	}

	pub fn level_at(&self, frequency: f32) -> f32 {
		let bin_width = self.sample_rate / self.size as f32;
		let position = frequency / bin_width.max(f32::MIN_POSITIVE);
		let lower = (position.floor() as usize).min(self.levels.len().saturating_sub(1));
		let upper = (lower + 1).min(self.levels.len().saturating_sub(1));
		let fraction = position - position.floor();

		self.levels.get(lower).copied().unwrap_or(self.floor_db) * (1.0 - fraction)
			+ self.levels.get(upper).copied().unwrap_or(self.floor_db) * fraction
	}

	pub fn max_level(&self, low: f32, high: f32) -> f32 {
		let bin_width = self.sample_rate / self.size as f32;
		let first = (low / bin_width) as usize;
		let last = ((high / bin_width).ceil() as usize).clamp(first + 1, self.levels.len());

		self.levels.get(first..last).map_or(self.floor_db, |levels| {
			levels.iter().copied().fold(self.floor_db, f32::max)
		})
	}

	pub fn paint_bars(&self, painter: &egui::Painter, rect: Rect, theme: &Theme, bars: usize) {
		let bars = bars.max(1);
		let width = rect.width() / bars as f32;
		let range = -self.floor_db;

		for bar in 0..bars {
			let low = frequency_at(bar as f32 / bars as f32);
			let high = frequency_at((bar + 1) as f32 / bars as f32);
			let db = self.max_level(low, high);
			let fill = ((db - self.floor_db) / range).clamp(0.0, 1.0);

			if fill <= 0.0 {
				continue;
			}

			let left = rect.left() + bar as f32 * width + BAR_GAP / 2.0;
			let top = rect.bottom() - fill * rect.height();
			let column = Rect::from_min_max(pos2(left, top), pos2(left + width - BAR_GAP, rect.bottom()));

			painter.rect_filled(column, CornerRadius::ZERO, theme.meter_color(db));
		}
	}

	pub fn paint_curve(&self, painter: &egui::Painter, rect: Rect, color: Color32, ceiling_db: f32) {
		let columns = rect.width().max(2.0) as usize;
		let range = (ceiling_db - self.floor_db).max(1.0);
		let points: Vec<Pos2> = (0..columns)
			.map(|column| {
				let ratio = column as f32 / (columns - 1) as f32;
				let db = self.level_at(frequency_at(ratio));
				let fill = ((db - self.floor_db) / range).clamp(0.0, 1.0);

				pos2(rect.left() + column as f32, rect.bottom() - fill * rect.height())
			})
			.collect();

		for point in &points {
			painter.line_segment(
				[pos2(point.x, rect.bottom()), *point],
				Stroke::new(1.0, color.gamma_multiply(0.25)),
			);
		}

		painter.add(Shape::line(points, Stroke::new(1.0, color.gamma_multiply(0.7))));
	}
}

pub fn frequency_at(ratio: f32) -> f32 {
	MIN_FREQUENCY * (MAX_FREQUENCY / MIN_FREQUENCY).powf(ratio.clamp(0.0, 1.0))
}
