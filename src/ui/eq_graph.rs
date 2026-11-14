use eframe::egui::{
	self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2,
};

use super::{Spectrum, Theme};
use crate::effects::{EffectKind, ParamValues};

const HEIGHT: f32 = 150.0;
const MIN_FREQUENCY: f32 = 20.0;
const MAX_FREQUENCY: f32 = 20_000.0;
const RANGE_DB: f32 = 18.0;
const HANDLE_RADIUS: f32 = 7.0;
const GRAB_DISTANCE: f32 = 14.0;
const Q_SCROLL_FACTOR: f32 = 1.12;
const FREQUENCY_LINES: [f32; 10] = [
	20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
];
const GAIN_LINES: [f32; 7] = [-18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0];
const LABEL_FONT: f32 = 9.0;

struct Axes {
	rect: Rect,
}

impl Axes {
	fn x_of(&self, frequency: f32) -> f32 {
		let ratio =
			(frequency.max(MIN_FREQUENCY) / MIN_FREQUENCY).ln() / (MAX_FREQUENCY / MIN_FREQUENCY).ln();

		self.rect.left() + ratio.clamp(0.0, 1.0) * self.rect.width()
	}

	fn frequency_at(&self, x: f32) -> f32 {
		let ratio = ((x - self.rect.left()) / self.rect.width()).clamp(0.0, 1.0);

		MIN_FREQUENCY * (MAX_FREQUENCY / MIN_FREQUENCY).powf(ratio)
	}

	fn y_of(&self, gain_db: f32) -> f32 {
		self.rect.center().y
			- gain_db.clamp(-RANGE_DB, RANGE_DB) / RANGE_DB * (self.rect.height() / 2.0 - 4.0)
	}

	fn gain_at(&self, y: f32) -> f32 {
		((self.rect.center().y - y) / (self.rect.height() / 2.0 - 4.0) * RANGE_DB).clamp(-RANGE_DB, RANGE_DB)
	}
}

pub fn show(
	ui: &mut Ui,
	theme: &Theme,
	kind: EffectKind,
	values: &ParamValues,
	sample_rate: f32,
	id: Id,
	spectrum: Option<&Spectrum>,
) -> Vec<(usize, f32)> {
	let mut changes = Vec::new();
	let bands = kind.bands();

	if bands.is_empty() {
		return changes;
	}

	let (rect, response) =
		ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click_and_drag());
	let axes = Axes { rect };
	let painter = ui.painter_at(rect);
	let specs = kind.params();

	painter.rect_filled(rect, CornerRadius::same(theme.corner_radius), theme.background);
	if let Some(spectrum) = spectrum {
		spectrum.paint_curve(&painter, rect.shrink(1.0), theme.waveform, 0.0);
	}

	paint_grid(&painter, &axes, ui);

	let columns = rect.width().max(2.0) as usize;
	let frequencies: Vec<f32> = (0..columns)
		.map(|column| axes.frequency_at(rect.left() + column as f32))
		.collect();
	let curve = kind
		.response_curve(values, &frequencies, sample_rate.max(1.0))
		.unwrap_or_default();
	let zero = axes.y_of(0.0);
	let points: Vec<Pos2> = curve
		.iter()
		.enumerate()
		.map(|(column, &gain)| pos2(rect.left() + column as f32, axes.y_of(gain)))
		.collect();

	for point in &points {
		painter.line_segment(
			[pos2(point.x, zero), *point],
			Stroke::new(1.0, theme.accent.gamma_multiply(0.18)),
		);
	}

	painter.add(Shape::line(points, Stroke::new(2.0, theme.accent)));

	let handles: Vec<(usize, Pos2)> = bands
		.iter()
		.enumerate()
		.map(|(index, band)| {
			let x = axes.x_of(values.get(band.frequency));
			let y = band.gain.map_or(zero, |gain| axes.y_of(values.get(gain)));

			(index, pos2(x, y))
		})
		.collect();

	let drag_id = id.with("dragged_band");
	let pointer = response.interact_pointer_pos().or_else(|| response.hover_pos());
	let nearest = pointer.and_then(|pointer| {
		handles
			.iter()
			.map(|&(index, position)| (index, position.distance(pointer)))
			.filter(|&(_, distance)| distance <= GRAB_DISTANCE)
			.min_by(|left, right| left.1.total_cmp(&right.1))
			.map(|(index, _)| index)
	});

	if response.drag_started() {
		ui.data_mut(|data| data.insert_temp(drag_id, nearest));
	}

	let dragged: Option<usize> = ui.data(|data| data.get_temp::<Option<usize>>(drag_id)).flatten();

	if response.dragged()
		&& let (Some(band_index), Some(pointer)) = (dragged, pointer)
	{
		let band = bands[band_index];
		let frequency = specs[band.frequency].clamp(axes.frequency_at(pointer.x));
		changes.push((band.frequency, frequency));

		if let Some(gain) = band.gain {
			changes.push((gain, specs[gain].clamp(axes.gain_at(pointer.y))));
		}
	}

	if response.drag_stopped() {
		ui.data_mut(|data| data.remove::<Option<usize>>(drag_id));
	}

	if let Some(band_index) = nearest {
		let band = bands[band_index];
		let scroll = ui.input(|input| input.smooth_scroll_delta.y);

		if let Some(q) = band.q
			&& scroll != 0.0
		{
			let factor = if scroll > 0.0 {
				Q_SCROLL_FACTOR
			} else {
				1.0 / Q_SCROLL_FACTOR
			};
			changes.push((q, specs[q].clamp(values.get(q) * factor)));
		}

		if response.double_clicked()
			&& let Some(gain) = band.gain
		{
			changes.push((gain, specs[gain].default));
		}
	}

	for &(index, position) in &handles {
		let active = dragged == Some(index) || nearest == Some(index);
		let fill = if active {
			theme.accent
		} else {
			theme.widget_hovered
		};

		painter.circle(position, HANDLE_RADIUS, fill, Stroke::new(1.5, Color32::WHITE));
		painter.text(
			position,
			Align2::CENTER_CENTER,
			bands[index].label,
			FontId::proportional(LABEL_FONT),
			Color32::WHITE,
		);
	}

	response.on_hover_text(
		"Drag a point to change frequency and gain, scroll over it to change the width, double-click to reset",
	);

	changes
}

fn paint_grid(painter: &egui::Painter, axes: &Axes, ui: &Ui) {
	let rect = axes.rect;
	let text = ui.visuals().weak_text_color();

	for frequency in FREQUENCY_LINES {
		let x = axes.x_of(frequency);
		let major = matches!(frequency as u32, 100 | 1_000 | 10_000);

		painter.line_segment(
			[pos2(x, rect.top()), pos2(x, rect.bottom())],
			Stroke::new(1.0, Color32::from_white_alpha(if major { 28 } else { 12 })),
		);

		if major {
			let label = if frequency >= 1_000.0 {
				format!("{}k", frequency as u32 / 1_000)
			} else {
				format!("{}", frequency as u32)
			};

			painter.text(
				pos2(x + 2.0, rect.bottom() - 2.0),
				Align2::LEFT_BOTTOM,
				label,
				FontId::proportional(LABEL_FONT),
				text,
			);
		}
	}

	for gain in GAIN_LINES {
		let y = axes.y_of(gain);
		let alpha = if gain == 0.0 { 50 } else { 14 };

		painter.line_segment(
			[pos2(rect.left(), y), pos2(rect.right(), y)],
			Stroke::new(1.0, Color32::from_white_alpha(alpha)),
		);

		if gain != 0.0 && gain.abs() < RANGE_DB {
			painter.text(
				pos2(rect.left() + 2.0, y),
				Align2::LEFT_CENTER,
				format!("{gain:+.0}"),
				FontId::proportional(LABEL_FONT),
				text,
			);
		}
	}
}
