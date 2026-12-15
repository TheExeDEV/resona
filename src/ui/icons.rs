use eframe::egui::{self, Color32, CornerRadius, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

use super::motion::{SpringParams, spring};
use super::surface::{SurfaceStyle, neumorphic, surface_shape};

const ICON_SCALE: f32 = 0.3;
const BUTTON_RADIUS: f32 = 9.0;
const GLOW_REACH: f32 = 16.0;
const PRESS_SPRING: SpringParams = SpringParams {
	stiffness: 520.0,
	damping: 0.7,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
	Play,
	Pause,
	Stop,
	Record,
	Trash,
}

pub fn icon_button(ui: &mut Ui, icon: Icon, size: Vec2, selected: bool, color: Color32) -> Response {
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let context = ui.ctx().clone();
	let pressed = spring(
		&context,
		response.id.with("press"),
		f32::from(response.is_pointer_button_down_on()),
		PRESS_SPRING,
	);
	let lit = spring(
		&context,
		response.id.with("lit"),
		f32::from(selected),
		PRESS_SPRING,
	);
	let hover = spring(
		&context,
		response.id.with("hover"),
		f32::from(response.hovered()),
		PRESS_SPRING,
	);
	let body = rect.shrink(pressed.clamp(0.0, 1.0));
	let fill = Color32::from_rgb(0x1E, 0x1E, 0x2C)
		.lerp_to_gamma(Color32::from_rgb(0x2A, 0x2A, 0x3C), hover.clamp(0.0, 1.0));

	neumorphic(ui.painter(), body, BUTTON_RADIUS, fill, pressed.clamp(0.0, 1.0));

	if lit > 0.01 {
		let alpha = (lit.clamp(0.0, 1.0) * 255.0) as u8;
		let from = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
		let to = color.lerp_to_gamma(Color32::WHITE, 0.3);
		let style = SurfaceStyle::glow(from, to, BUTTON_RADIUS, GLOW_REACH)
			.with_lift(lit)
			.with_hover(hover);

		ui.painter().add(surface_shape(&context, body, style));
	}

	let icon_color = if selected { Color32::WHITE } else { color };
	paint_icon(ui, body, icon, icon_color);

	response
}

fn paint_icon(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
	let painter = ui.painter_at(rect);
	let center = rect.center();
	let half = rect.height().min(rect.width()) * ICON_SCALE;

	match icon {
		Icon::Play => {
			let points = vec![
				pos2(center.x - half * 0.7, center.y - half),
				pos2(center.x + half, center.y),
				pos2(center.x - half * 0.7, center.y + half),
			];
			painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
		}
		Icon::Pause => {
			let bar = vec2(half * 0.55, half * 2.0);

			for offset in [-half * 0.5, half * 0.5] {
				painter.rect_filled(
					Rect::from_center_size(pos2(center.x + offset, center.y), bar),
					CornerRadius::same(1),
					color,
				);
			}
		}
		Icon::Stop => {
			painter.rect_filled(
				Rect::from_center_size(center, egui::Vec2::splat(half * 1.7)),
				CornerRadius::same(2),
				color,
			);
		}
		Icon::Record => {
			painter.circle_filled(center, half * 0.95, color);
		}
		Icon::Trash => {
			let stroke = Stroke::new(1.6, color);
			let lid = center.y - half * 0.7;
			let body = Rect::from_min_max(
				pos2(center.x - half * 0.62, lid + half * 0.25),
				pos2(center.x + half * 0.62, center.y + half),
			);

			painter.line_segment(
				[pos2(center.x - half * 0.9, lid), pos2(center.x + half * 0.9, lid)],
				stroke,
			);
			painter.line_segment(
				[
					pos2(center.x - half * 0.3, lid - half * 0.3),
					pos2(center.x + half * 0.3, lid - half * 0.3),
				],
				stroke,
			);
			painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);

			for offset in [-0.25, 0.25] {
				let x = center.x + half * offset;

				painter.line_segment(
					[
						pos2(x, body.top() + half * 0.3),
						pos2(x, body.bottom() - half * 0.3),
					],
					stroke,
				);
			}
		}
	}
}
