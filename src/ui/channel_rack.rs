use eframe::egui::{
	self, Button, Color32, CornerRadius, Key, Modifiers, RichText, ScrollArea, Sense, Stroke, StrokeKind,
	TextEdit, Ui, epaint::RectShape, vec2,
};

use super::{CenterTab, Knob, Studio, Theme, UiAction};
use crate::config::GAIN_DB_RANGE;
use crate::engine::MixerTarget;
use crate::instruments::InstrumentKind;
use crate::project::{ChannelState, PlayMode};

const ROW_HEIGHT: f32 = 36.0;
const ROW_GAP: f32 = 4.0;
const NAME_WIDTH: f32 = 124.0;
const SMALL_KNOB: f32 = 20.0;
const CONTROL_GAP: f32 = 6.0;
const STEP_GAP: f32 = 3.0;
const GROUP_GAP: f32 = 6.0;
const PAD_RADIUS: u8 = 4;
const PAD_GLOW: f32 = 6.0;
const ALTERNATE_TINT: f32 = 0.12;
const PREVIEW_MAX_BAR: f32 = 4.0;
const MUTE_SIZE: egui::Vec2 = vec2(16.0, 16.0);
const MIXER_BOX: egui::Vec2 = vec2(32.0, 22.0);
const SELECT_BAR: egui::Vec2 = vec2(6.0, 24.0);
const CONTROLS_WIDTH: f32 = MUTE_SIZE.x + SMALL_KNOB * 2.0 + MIXER_BOX.x + CONTROL_GAP * 4.0;
const LED_HOUSING: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x34);
const LED_ON: Color32 = Color32::from_rgb(0x6B, 0xE0, 0x4A);
const LED_OFF: Color32 = Color32::from_rgb(0x1E, 0x3A, 0x18);

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	header(ui, studio);
	ui.add_space(8.0);

	if !ui.ctx().egui_wants_keyboard_input()
		&& let Some(index) = studio.project.selected()
		&& ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete))
	{
		studio.project.remove_channel(index, studio.commands);
	}

	ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
		ui.spacing_mut().item_spacing.y = ROW_GAP;

		let mut index = 0;

		while index < studio.project.channels().len() {
			if row(ui, studio, index) {
				index += 1;
			}
		}

		if studio.project.channels().is_empty() {
			ui.label(RichText::new("Add an instrument with the + button or from the browser").weak());
		}

		ui.add_space(4.0);
		add_button(ui, studio);
	});
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>) {
	ui.horizontal(|ui| {
		ui.heading("Channel rack");
		ui.label(RichText::new(studio.project.pattern().name.clone()).weak());

		if let Some(index) = studio.project.selected()
			&& ui
				.button("Clear steps")
				.on_hover_text("Remove every note of the selected channel")
				.clicked()
		{
			studio.project.clear_notes(index, studio.commands);
		}
	});
}

fn add_button(ui: &mut Ui, studio: &mut Studio<'_>) {
	ui.horizontal(|ui| {
		ui.add_space(CONTROLS_WIDTH);

		let button = Button::new(RichText::new("+").size(18.0)).min_size(vec2(NAME_WIDTH, ROW_HEIGHT - 8.0));

		let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
			for kind in InstrumentKind::ALL {
				if ui.button(kind.label()).clicked() {
					studio.project.add_channel(kind, studio.commands);
					ui.close();
				}
			}
		});

		response.on_hover_text("Add a channel");
	});
}

fn row(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) -> bool {
	let Some(channel) = studio.project.channel(index).cloned() else {
		return false;
	};

	let selected = studio.project.selected() == Some(index);
	let mut keep = true;

	ui.horizontal(|ui| {
		ui.set_min_height(ROW_HEIGHT);
		ui.spacing_mut().item_spacing.x = CONTROL_GAP;

		mute_led(ui, studio, index, channel.muted);

		let mut pan = channel.pan;
		if ui
			.add(
				Knob::new(&mut pan, -1.0, 1.0, 0.0)
					.label("Pan")
					.diameter(SMALL_KNOB)
					.compact(),
			)
			.changed()
		{
			studio.project.set_pan(index, pan, studio.commands);
		}

		let mut gain = channel.gain_db;
		let knob = Knob::new(&mut gain, *GAIN_DB_RANGE.start(), *GAIN_DB_RANGE.end(), 0.0)
			.label("Volume")
			.diameter(SMALL_KNOB)
			.unit("dB")
			.compact();
		if ui.add(knob).changed() {
			studio.project.set_gain_db(index, gain, studio.commands);
		}

		mixer_box(ui, studio, &channel);

		let text_color = if selected {
			Color32::WHITE
		} else {
			ui.visuals().text_color()
		};
		let name = Button::new(RichText::new(&channel.name).color(text_color))
			.selected(selected)
			.min_size(vec2(NAME_WIDTH, ROW_HEIGHT - 8.0));
		let response = ui.add(name).on_hover_text(format!(
			"{}, double-click for the piano roll, right-click for options",
			channel.kind.label()
		));

		if response.clicked() || response.secondary_clicked() {
			studio.project.select(index);
		}

		if response.double_clicked() {
			studio.actions.push(UiAction::ShowTab(CenterTab::PianoRoll));
		}

		response.context_menu(|ui| {
			if channel_menu(ui, studio, index) {
				keep = false;
			}
		});

		select_bar(ui, studio, index, selected);

		if is_step_pattern(studio, &channel) {
			steps(ui, studio, index);
		} else {
			note_preview(ui, studio, index);
		}
	});

	keep
}

fn mute_led(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, muted: bool) {
	let (rect, response) = ui.allocate_exact_size(MUTE_SIZE, Sense::click());
	let painter = ui.painter();
	let center = rect.center();
	let radius = rect.width() * 0.5 - 1.0;

	painter.circle_filled(center, radius, LED_HOUSING);
	painter.circle_stroke(center, radius, Stroke::new(1.0, Color32::from_black_alpha(120)));

	if muted {
		painter.circle_filled(center, radius - 2.0, LED_OFF);
	} else {
		painter.circle_filled(center, radius + 2.0, LED_ON.gamma_multiply(0.22));
		painter.circle_filled(center, radius - 2.0, LED_ON);
		painter.circle_filled(center + vec2(-1.0, -1.0), 1.1, Color32::from_white_alpha(200));
	}

	if response
		.on_hover_text(if muted { "Unmute" } else { "Mute" })
		.clicked()
	{
		studio.project.set_muted(index, !muted, studio.commands);
	}
}

fn mixer_box(ui: &mut Ui, studio: &mut Studio<'_>, channel: &ChannelState) {
	let (rect, response) = ui.allocate_exact_size(MIXER_BOX, Sense::click());
	let painter = ui.painter();
	let hovered = response.hovered();

	painter.rect_filled(
		rect,
		CornerRadius::same(4),
		Color32::from_black_alpha(if hovered { 90 } else { 120 }),
	);
	painter.rect_stroke(
		rect,
		CornerRadius::same(4),
		Stroke::new(1.0, Color32::from_white_alpha(14)),
		StrokeKind::Inside,
	);
	painter.text(
		rect.center(),
		egui::Align2::CENTER_CENTER,
		(channel.slot + 1).to_string(),
		egui::FontId::proportional(11.5),
		studio
			.theme
			.accent
			.gamma_multiply(if hovered { 1.0 } else { 0.8 }),
	);

	if response
		.on_hover_text("Mixer track, click to show its effects")
		.clicked()
	{
		studio
			.project
			.set_mixer_target(MixerTarget::Channel(channel.slot));
		studio.settings.ui.show_mixer = true;
	}
}

fn select_bar(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, selected: bool) {
	let (rect, response) = ui.allocate_exact_size(SELECT_BAR, Sense::click());
	let accent = studio.theme.accent;
	let painter = ui.painter();

	if selected {
		painter.rect_filled(
			rect.expand(2.0),
			CornerRadius::same(3),
			accent.gamma_multiply(0.25),
		);
		painter.rect_filled(rect, CornerRadius::same(2), accent);
	} else {
		painter.rect_stroke(
			rect,
			CornerRadius::same(2),
			Stroke::new(1.0, accent.gamma_multiply(0.5)),
			StrokeKind::Inside,
		);
	}

	if response.on_hover_text("Select this channel").clicked() {
		studio.project.select(index);
	}
}

fn is_step_pattern(studio: &Studio<'_>, channel: &ChannelState) -> bool {
	studio
		.project
		.pattern()
		.notes(channel.slot)
		.iter()
		.all(|note| note.length == 1 && note.key == channel.root_note)
}

fn step_x(step: u32, width: f32, group: u32) -> f32 {
	step as f32 * width + (step / group.max(1)) as f32 * GROUP_GAP
}

fn steps_width(studio: &Studio<'_>) -> f32 {
	let count = studio.project.pattern_steps();
	let group = studio.project.steps_per_beat();

	step_x(count, studio.settings.ui.step_width, group) - GROUP_GAP
}

fn steps(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) {
	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	let step_count = studio.project.pattern_steps();
	let group = studio.project.steps_per_beat().max(1);
	let width = studio.settings.ui.step_width;
	let size = vec2(steps_width(studio), ROW_HEIGHT - 8.0);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
	let painter = ui.painter_at(rect.expand(PAD_GLOW));
	let theme = studio.theme;
	let playing_step = studio
		.status
		.step
		.filter(|_| studio.project.mode() == PlayMode::Pattern);
	let pattern = studio.project.pattern();
	let slot = channel.slot;
	let cell_of = |step: u32| {
		egui::Rect::from_min_size(
			rect.min + vec2(step_x(step, width, group) + STEP_GAP / 2.0, 0.0),
			vec2(width - STEP_GAP, rect.height()),
		)
	};

	for step in 0..step_count {
		let alternate = !(step / group).is_multiple_of(2);

		paint_pad(
			&painter,
			cell_of(step),
			pattern.has_step(slot, step),
			alternate,
			playing_step == Some(step),
			theme,
		);
	}

	let paint_id = response.id.with("paint");
	let (pointer, primary_pressed, secondary_pressed, primary_down, secondary_down) = ui.input(|input| {
		(
			input.pointer.interact_pos(),
			input.pointer.primary_pressed(),
			input.pointer.secondary_pressed(),
			input.pointer.primary_down(),
			input.pointer.secondary_down(),
		)
	});
	let step_under = pointer
		.filter(|position| rect.contains(*position))
		.and_then(|position| {
			(0..step_count).find(|step| cell_of(*step).expand2(vec2(STEP_GAP, 0.0)).contains(position))
		});

	if let Some(step) = step_under {
		let painting = if primary_pressed {
			Some(!pattern.has_step(slot, step))
		} else if secondary_pressed {
			Some(false)
		} else {
			None
		};

		if let Some(value) = painting {
			ui.data_mut(|data| data.insert_temp(paint_id, value));
			studio.project.select(index);
		}
	}

	let paint_value: Option<bool> = ui.data(|data| data.get_temp(paint_id));

	if !(primary_down || secondary_down) {
		ui.data_mut(|data| data.remove::<bool>(paint_id));
	} else if let (Some(value), Some(step)) = (paint_value, step_under) {
		studio.project.set_step(index, step, value, studio.commands);
	}

	response.on_hover_text("Left-click or drag to add steps, right-click or drag to erase");
}

fn paint_pad(
	painter: &egui::Painter,
	cell: egui::Rect,
	on: bool,
	alternate: bool,
	playing: bool,
	theme: &Theme,
) {
	let radius = CornerRadius::same(PAD_RADIUS);

	if on {
		let top = egui::Rect::from_min_max(cell.min, egui::pos2(cell.right(), cell.center().y));

		painter.add(
			RectShape::filled(cell.expand(1.0), radius, theme.accent.gamma_multiply(0.45))
				.with_blur_width(PAD_GLOW),
		);
		painter.rect_filled(cell, radius, theme.accent);
		painter.rect_filled(
			top,
			CornerRadius {
				nw: PAD_RADIUS,
				ne: PAD_RADIUS,
				sw: 0,
				se: 0,
			},
			theme.accent.lerp_to_gamma(Color32::WHITE, 0.22),
		);
	} else {
		let fill = if alternate {
			theme
				.step_off_alternate
				.lerp_to_gamma(theme.accent, ALTERNATE_TINT)
		} else {
			theme.step_off
		};

		painter.rect_filled(
			cell.translate(vec2(0.0, 1.0)),
			radius,
			Color32::from_black_alpha(110),
		);
		painter.rect_filled(cell, radius, fill);
	}

	painter.hline(
		cell.shrink2(vec2(2.0, 0.0)).x_range(),
		cell.top() + 1.0,
		Stroke::new(1.0, Color32::from_white_alpha(if on { 140 } else { 24 })),
	);

	if playing {
		painter.rect_stroke(cell, radius, Stroke::new(1.5, theme.playhead), StrokeKind::Inside);
	}
}

fn note_preview(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) {
	let Some(slot) = studio.project.channel(index).map(|channel| channel.slot) else {
		return;
	};
	let size = vec2(steps_width(studio), ROW_HEIGHT - 8.0);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let painter = ui.painter_at(rect);
	let notes = studio.project.pattern().notes(slot);
	let steps = studio.project.pattern_steps().max(1) as f32;
	let lowest = notes.iter().map(|note| note.key).min().unwrap_or(0);
	let highest = notes.iter().map(|note| note.key).max().unwrap_or(0);
	let span = f32::from(highest - lowest + 1);
	let inner = rect.shrink2(vec2(4.0, 4.0));
	let bar_height = (inner.height() / span).clamp(1.5, PREVIEW_MAX_BAR);
	let accent = studio.theme.accent;
	let hovered = response.hovered();

	painter.rect_filled(
		rect,
		CornerRadius::same(PAD_RADIUS),
		Color32::from_black_alpha(if hovered { 120 } else { 150 }),
	);

	for note in notes {
		let x = inner.left() + note.start as f32 / steps * inner.width();
		let width = (note.length.max(1) as f32 / steps * inner.width()).max(2.0);
		let rise = if span <= 1.0 {
			0.5
		} else {
			f32::from(note.key - lowest) / (span - 1.0)
		};
		let y = inner.bottom() - bar_height - rise * (inner.height() - bar_height);
		let bar = egui::Rect::from_min_size(egui::pos2(x, y), vec2(width, bar_height));

		painter.rect_filled(
			bar,
			CornerRadius::same(1),
			accent.gamma_multiply(0.55 + 0.45 * note.velocity.clamp(0.0, 1.0)),
		);
	}

	if hovered {
		ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
	}

	if response
		.on_hover_text("Made in the piano roll, click to open it")
		.clicked()
	{
		studio.project.select(index);
		studio.actions.push(UiAction::ShowTab(CenterTab::PianoRoll));
	}
}

fn channel_menu(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) -> bool {
	let Some(channel) = studio.project.channel(index).cloned() else {
		ui.close();

		return false;
	};

	ui.label(RichText::new(channel.kind.label()).weak());

	let mut name = channel.name.clone();
	if ui
		.add(TextEdit::singleline(&mut name).desired_width(160.0))
		.changed()
	{
		studio.project.rename_channel(index, name);
	}

	ui.separator();

	if ui.button("Open in piano roll").clicked() {
		studio.actions.push(UiAction::ShowTab(CenterTab::PianoRoll));
		ui.close();
	}

	if let Some(sample) = &channel.sample
		&& ui.button("Edit sound in sound editor").clicked()
	{
		studio.actions.push(UiAction::EditClip {
			clip: sample.clone(),
			name: channel.name.clone(),
		});
		ui.close();
	}

	if ui.button("Show mixer effects").clicked() {
		studio
			.project
			.set_mixer_target(MixerTarget::Channel(channel.slot));
		ui.close();
	}

	if ui.button(if channel.muted { "Unmute" } else { "Mute" }).clicked() {
		studio.project.set_muted(index, !channel.muted, studio.commands);
		ui.close();
	}

	if ui.button(if channel.solo { "Unsolo" } else { "Solo" }).clicked() {
		studio.project.set_solo(index, !channel.solo, studio.commands);
		ui.close();
	}

	if ui.button("Clear steps").clicked() {
		studio.project.clear_notes(index, studio.commands);
		ui.close();
	}

	ui.separator();

	if ui
		.add(Button::new("Delete channel").shortcut_text("Del"))
		.clicked()
	{
		studio.project.remove_channel(index, studio.commands);
		ui.close();

		return true;
	}

	false
}
