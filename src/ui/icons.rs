use eframe::egui::{
	self, Color32, CornerRadius, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

const ICON_SCALE: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
	Play,
	Pause,
	Stop,
	Record,
}

pub fn icon_button(ui: &mut Ui, icon: Icon, size: Vec2, selected: bool, color: Color32) -> Response {
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let visuals = ui.style().interact_selectable(&response, selected);

	ui.painter().rect(
		rect,
		CornerRadius::same(4),
		visuals.weak_bg_fill,
		visuals.bg_stroke,
		StrokeKind::Inside,
	);
	paint_icon(ui, rect, icon, color);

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
	}
}
