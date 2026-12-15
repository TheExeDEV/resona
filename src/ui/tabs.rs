use eframe::egui::{
	Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2,
	pos2, vec2,
};

use super::motion::{spring, spring_from, spring_rect};
use super::surface::{SurfaceStyle, surface_shape};
use super::{CenterTab, Theme};

const TAB_PADDING: Vec2 = vec2(14.0, 6.0);
const TRACK_PADDING: f32 = 3.0;
const PILL_GLOW: f32 = 14.0;
const TOGGLE_PADDING: Vec2 = vec2(11.0, 5.0);
const TOGGLE_DOT: f32 = 3.0;
const REVEAL_RISE: f32 = 10.0;

pub fn show(ui: &mut Ui, theme: &Theme, selected: &mut CenterTab) {
	let options = CenterTab::ALL.map(|tab| (tab, tab.label(), tab.shortcut()));

	segmented(
		ui,
		theme,
		Id::unique("resona_tab_pill"),
		&options,
		selected,
		TextStyle::Button.resolve(ui.style()),
	);
}

pub fn segmented<T: Copy + PartialEq>(
	ui: &mut Ui,
	theme: &Theme,
	id: Id,
	options: &[(T, &str, &str)],
	selected: &mut T,
	font: FontId,
) -> bool {
	let track_slot = ui.painter().add(Shape::Noop);
	let pill_slot = ui.painter().add(Shape::Noop);
	let mut selected_rect = None;
	let mut track = Rect::NOTHING;
	let mut changed = false;
	let spacing = ui.spacing().item_spacing.x;

	ui.spacing_mut().item_spacing.x = 0.0;

	for (index, (value, label, hint)) in options.iter().enumerate() {
		let galley = ui
			.painter()
			.layout_no_wrap((*label).to_owned(), font.clone(), Color32::WHITE);
		let size = galley.size() + TAB_PADDING * 2.0;
		let (rect, response) = ui.allocate_exact_size(size, Sense::click());
		let active = *selected == *value;
		let hover = spring(
			ui.ctx(),
			id.with(("hover", index)),
			f32::from(response.hovered()),
			theme.glass.spring,
		);
		let weak = ui.visuals().weak_text_color();
		let color = if active {
			theme.background
		} else {
			weak.lerp_to_gamma(Color32::WHITE, hover * 0.7)
		};

		if response.clicked() && !active {
			*selected = *value;
			changed = true;
		}

		if active {
			selected_rect = Some(rect);
		}

		ui.painter()
			.text(rect.center(), Align2::CENTER_CENTER, *label, font.clone(), color);

		if !hint.is_empty() {
			response.on_hover_text(*hint);
		}

		track = track.union(rect);
	}

	ui.spacing_mut().item_spacing.x = spacing;

	let painter = ui.painter();
	let outer = track.expand(TRACK_PADDING);
	let radius = outer.height() * 0.5;

	painter.set(
		track_slot,
		Shape::rect_filled(
			outer,
			CornerRadius::same(radius as u8),
			Color32::from_black_alpha(70),
		),
	);

	if let Some(target) = selected_rect {
		let pill = spring_rect(ui.ctx(), id, target, theme.glass.spring);
		let style = SurfaceStyle::glow(
			theme.accent,
			theme.accent.lerp_to_gamma(Color32::WHITE, 0.22),
			pill.height() * 0.5,
			PILL_GLOW,
		);

		painter.set(pill_slot, surface_shape(ui.ctx(), pill, style));
	}

	changed
}

pub fn toggle(ui: &mut Ui, theme: &Theme, value: &mut bool, label: &str, shortcut: &str) {
	let font = FontId::proportional(12.5);
	let galley = ui
		.painter()
		.layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE);
	let size = galley.size() + TOGGLE_PADDING * 2.0 + vec2(TOGGLE_DOT * 3.0, 0.0);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());

	if response.clicked() {
		*value = !*value;
	}

	let on = spring(
		ui.ctx(),
		response.id.with("on"),
		f32::from(*value),
		theme.glass.spring,
	);
	let hover = spring(
		ui.ctx(),
		response.id.with("hover"),
		f32::from(response.hovered()),
		theme.glass.spring,
	);
	let radius = CornerRadius::same((rect.height() * 0.5) as u8);
	let fill = Color32::from_white_alpha((8.0 + 12.0 * hover) as u8)
		.lerp_to_gamma(theme.accent.gamma_multiply(0.35), on);
	let stroke = Color32::from_white_alpha(18).lerp_to_gamma(theme.accent, on * 0.8);
	let painter = ui.painter();
	let dot = pos2(rect.left() + TOGGLE_PADDING.x, rect.center().y);
	let text_color = ui
		.visuals()
		.weak_text_color()
		.lerp_to_gamma(Color32::WHITE, on.max(hover * 0.6));

	painter.rect(rect, radius, fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
	painter.circle_filled(dot, TOGGLE_DOT * 2.4, theme.accent.gamma_multiply(0.25 * on));
	painter.circle_filled(
		dot,
		TOGGLE_DOT,
		Color32::from_white_alpha(60).lerp_to_gamma(theme.accent, on),
	);
	painter.text(
		pos2(dot.x + TOGGLE_DOT * 3.0, rect.center().y),
		Align2::LEFT_CENTER,
		label,
		font,
		text_color,
	);

	if !shortcut.is_empty() {
		response.on_hover_text(shortcut);
	}
}

pub fn reveal<R>(ui: &mut Ui, theme: &Theme, tab: CenterTab, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
	let id = Id::unique(("resona_tab_reveal", tab));
	let progress = spring_from(ui.ctx(), id, 0.0, 1.0, theme.glass.spring.scaled(0.8));

	ui.multiply_opacity(progress.clamp(0.0, 1.0));
	ui.add_space((1.0 - progress).max(0.0) * REVEAL_RISE);

	add_contents(ui)
}
