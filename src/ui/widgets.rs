use eframe::egui::{Button, Direction, Layout, Response, Ui, Vec2, WidgetText};

pub fn centered_button(ui: &mut Ui, size: Vec2, button: Button<'_>) -> Response {
	ui.allocate_ui_with_layout(size, Layout::centered_and_justified(Direction::TopDown), |ui| {
		ui.add(button)
	})
	.inner
}

pub fn wide_button(ui: &mut Ui, size: Vec2, text: impl Into<WidgetText>) -> Response {
	centered_button(ui, size, Button::new(text))
}

pub fn wide_button_enabled(ui: &mut Ui, enabled: bool, size: Vec2, text: impl Into<WidgetText>) -> Response {
	ui.add_enabled_ui(enabled, |ui| wide_button(ui, size, text)).inner
}
