use std::f32::consts::PI;

use eframe::egui::{
	self, Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, Widget,
	epaint::RectShape, pos2, vec2,
};

use super::motion::{SpringParams, spring};

const DRAG_PIXELS_FOR_FULL_RANGE: f32 = 180.0;
const FINE_DRAG_DIVISOR: f32 = 8.0;
const START_ANGLE: f32 = PI * 0.75;
const SWEEP: f32 = PI * 1.5;
const ARC_SEGMENTS: usize = 32;
const LABEL_FONT: f32 = 10.0;
const VALUE_FONT: f32 = 10.0;
const BODY_INSET: f32 = 5.0;
const ARC_WIDTH: f32 = 2.5;
const GLOW_WIDTH: f32 = 7.0;
const BODY_COLOR: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x2D);
const BODY_HIGHLIGHT: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x40);
const FOCUS_SPRING: SpringParams = SpringParams {
	stiffness: 380.0,
	damping: 0.72,
};

#[derive(Debug)]
pub struct Knob<'a> {
	value: &'a mut f32,
	min: f32,
	max: f32,
	default: f32,
	logarithmic: bool,
	label: &'a str,
	unit: &'a str,
	diameter: f32,
	compact: bool,
}

impl<'a> Knob<'a> {
	pub fn new(value: &'a mut f32, min: f32, max: f32, default: f32) -> Self {
		Self {
			value,
			min,
			max,
			default,
			logarithmic: false,
			label: "",
			unit: "",
			diameter: 32.0,
			compact: false,
		}
	}

	pub fn logarithmic(mut self, logarithmic: bool) -> Self {
		self.logarithmic = logarithmic && self.min > 0.0;
		self
	}

	pub fn label(mut self, label: &'a str) -> Self {
		self.label = label;
		self
	}

	pub fn unit(mut self, unit: &'a str) -> Self {
		self.unit = unit;
		self
	}

	pub fn compact(mut self) -> Self {
		self.compact = true;
		self
	}

	pub fn diameter(mut self, diameter: f32) -> Self {
		self.diameter = diameter;
		self
	}

	fn normalize(&self, value: f32) -> f32 {
		let value = value.clamp(self.min, self.max);

		if self.logarithmic {
			(value / self.min).ln() / (self.max / self.min).ln()
		} else if self.max > self.min {
			(value - self.min) / (self.max - self.min)
		} else {
			0.0
		}
	}

	fn denormalize(&self, normalized: f32) -> f32 {
		let normalized = normalized.clamp(0.0, 1.0);

		if self.logarithmic {
			self.min * (self.max / self.min).powf(normalized)
		} else {
			self.min + (self.max - self.min) * normalized
		}
	}
}

impl Widget for Knob<'_> {
	fn ui(self, ui: &mut Ui) -> Response {
		let label_height = if self.label.is_empty() || self.compact {
			0.0
		} else {
			LABEL_FONT + 4.0
		};
		let size = if self.compact {
			vec2(self.diameter, self.diameter)
		} else {
			vec2(
				self.diameter.max(48.0),
				self.diameter + label_height + VALUE_FONT + 4.0,
			)
		};
		let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());

		if response.dragged() {
			let fine = ui.input(|input| input.modifiers.shift);
			let divisor = if fine { FINE_DRAG_DIVISOR } else { 1.0 };
			let delta = -response.drag_delta().y / DRAG_PIXELS_FOR_FULL_RANGE / divisor;
			let normalized = self.normalize(*self.value) + delta;

			*self.value = self.denormalize(normalized);
			response.mark_changed();
		}

		if response.double_clicked() {
			*self.value = self.default;
			response.mark_changed();
		}

		let visuals = ui.style().interact(&response);
		let accent = ui.visuals().selection.stroke.color;
		let painter = ui.painter_at(rect);
		let center = pos2(rect.center().x, rect.top() + label_height + self.diameter / 2.0);
		let radius = self.diameter / 2.0 - 2.0;
		let normalized = self.normalize(*self.value);

		if !self.label.is_empty() && !self.compact {
			painter.text(
				pos2(rect.center().x, rect.top()),
				Align2::CENTER_TOP,
				self.label,
				FontId::proportional(LABEL_FONT),
				ui.visuals().text_color(),
			);
		}

		let focus = spring(
			ui.ctx(),
			response.id.with("focus"),
			f32::from(response.hovered() || response.dragged()),
			FOCUS_SPRING,
		)
		.clamp(0.0, 1.2);
		let body_radius = radius - BODY_INSET;

		paint_body(&painter, center, body_radius);

		let arc = |from: f32, to: f32| -> Vec<egui::Pos2> {
			(0..=ARC_SEGMENTS)
				.map(|index| {
					let angle =
						START_ANGLE + SWEEP * (from + (to - from) * index as f32 / ARC_SEGMENTS as f32);

					center + Vec2::angled(angle) * radius
				})
				.collect()
		};

		painter.add(Shape::line(
			arc(0.0, 1.0),
			Stroke::new(ARC_WIDTH, Color32::from_white_alpha(14)),
		));

		if normalized > 0.001 {
			let glow = accent.gamma_multiply(0.18 + 0.22 * focus);

			painter.add(Shape::line(arc(0.0, normalized), Stroke::new(GLOW_WIDTH, glow)));
			painter.add(Shape::line(arc(0.0, normalized), Stroke::new(ARC_WIDTH, accent)));
		}

		let pointer = Vec2::angled(START_ANGLE + SWEEP * normalized);
		let tip = center + pointer * body_radius * 0.62;

		painter.circle_filled(
			tip,
			2.2 + focus,
			visuals.fg_stroke.color.lerp_to_gamma(accent, 0.4),
		);

		let value = format_value(*self.value, self.unit);

		if self.compact {
			let title = if self.label.is_empty() {
				String::new()
			} else {
				format!("{} ", self.label)
			};

			return response.on_hover_text(format!(
				"{title}{value}
Drag to change, Shift for fine control, double-click to reset"
			));
		}

		painter.text(
			pos2(rect.center().x, rect.bottom()),
			Align2::CENTER_BOTTOM,
			value,
			FontId::proportional(VALUE_FONT),
			ui.visuals().weak_text_color(),
		);

		response.on_hover_text("Drag to change, Shift for fine control, double-click to reset")
	}
}

fn paint_body(painter: &egui::Painter, center: egui::Pos2, radius: f32) {
	let disc =
		|offset: Vec2, grow: f32| Rect::from_center_size(center + offset, Vec2::splat((radius + grow) * 2.0));
	let round = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8 + 2);

	painter.add(
		RectShape::filled(disc(vec2(1.5, 2.5), 0.5), round, Color32::from_black_alpha(160))
			.with_blur_width(6.0),
	);
	painter.add(
		RectShape::filled(disc(vec2(-1.0, -1.0), 0.0), round, Color32::from_white_alpha(12))
			.with_blur_width(4.0),
	);
	painter.circle_filled(center, radius, BODY_COLOR);
	painter.circle_filled(
		center + vec2(0.0, -radius * 0.12),
		radius * 0.82,
		BODY_HIGHLIGHT.gamma_multiply(0.55),
	);
	painter.circle_stroke(
		center,
		radius - 0.5,
		Stroke::new(1.0, Color32::from_white_alpha(20)),
	);
}

pub fn format_value(value: f32, unit: &str) -> String {
	let magnitude = value.abs();

	let text = if unit == "Hz" && magnitude >= 1000.0 {
		return format!("{:.1} kHz", value / 1000.0);
	} else if magnitude >= 100.0 {
		format!("{value:.0}")
	} else if magnitude >= 10.0 {
		format!("{value:.1}")
	} else {
		format!("{value:.2}")
	};

	if unit.is_empty() {
		text
	} else {
		format!("{text} {unit}")
	}
}
