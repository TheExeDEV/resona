use eframe::egui::{
	self, Button, CornerRadius, Key, Modifiers, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
	Ui, vec2,
};

use super::{CenterTab, Knob, Studio, UiAction};
use crate::config::GAIN_DB_RANGE;
use crate::engine::MixerTarget;
use crate::instruments::InstrumentKind;
use crate::project::PlayMode;

const ROW_HEIGHT: f32 = 30.0;
const NAME_WIDTH: f32 = 120.0;
const SMALL_KNOB: f32 = 22.0;
const STEP_GAP: f32 = 2.0;
const MUTE_SIZE: egui::Vec2 = vec2(14.0, 14.0);

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	header(ui, studio);
	ui.separator();

	if !ui.ctx().egui_wants_keyboard_input()
		&& let Some(index) = studio.project.selected()
		&& ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete))
	{
		studio.project.remove_channel(index, studio.commands);
	}

	ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
		let mut index = 0;

		while index < studio.project.channels().len() {
			if row(ui, studio, index) {
				index += 1;
			}
		}

		if studio.project.channels().is_empty() {
			ui.label(RichText::new("Add an instrument from the browser or with \"+ Add\"").weak());
		}
	});
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>) {
	ui.horizontal(|ui| {
		ui.heading("Channel rack");

		ui.menu_button("+ Add", |ui| {
			for kind in InstrumentKind::ALL {
				if ui.button(kind.label()).clicked() {
					studio.project.add_channel(kind, studio.commands);
					ui.close();
				}
			}
		});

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

fn row(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) -> bool {
	let Some(channel) = studio.project.channel(index).cloned() else {
		return false;
	};

	let selected = studio.project.selected() == Some(index);
	let mut keep = true;

	ui.horizontal(|ui| {
		ui.set_min_height(ROW_HEIGHT);

		mute_led(ui, studio, index, channel.muted);

		let mut pan = channel.pan;
		if ui
			.add(Knob::new(&mut pan, -1.0, 1.0, 0.0).diameter(SMALL_KNOB))
			.changed()
		{
			studio.project.set_pan(index, pan, studio.commands);
		}

		let mut gain = channel.gain_db;
		let knob = Knob::new(&mut gain, *GAIN_DB_RANGE.start(), *GAIN_DB_RANGE.end(), 0.0)
			.diameter(SMALL_KNOB)
			.unit("dB");
		if ui.add(knob).changed() {
			studio.project.set_gain_db(index, gain, studio.commands);
		}

		let name = Button::new(RichText::new(&channel.name).strong())
			.selected(selected)
			.min_size(vec2(NAME_WIDTH, ROW_HEIGHT - 6.0));
		let response = ui.add(name).on_hover_text(format!(
			"{} · double-click for the piano roll, right-click for options",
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

		steps(ui, studio, index);
	});

	keep
}

fn mute_led(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, muted: bool) {
	let (rect, response) = ui.allocate_exact_size(MUTE_SIZE, Sense::click());
	let color = if muted {
		ui.visuals().extreme_bg_color
	} else {
		studio.theme.meter_low
	};

	ui.painter()
		.circle_filled(rect.center(), rect.width() / 2.0 - 1.0, color);

	if response.on_hover_text("Mute").clicked() {
		studio.project.set_muted(index, !muted, studio.commands);
	}
}

fn steps(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) {
	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	let step_count = studio.project.pattern_steps();
	let steps_per_beat = studio.project.steps_per_beat();
	let width = studio.settings.ui.step_width;
	let size = vec2(width * step_count as f32, ROW_HEIGHT - 6.0);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
	let painter = ui.painter_at(rect);
	let theme = studio.theme;
	let playing_step = studio
		.status
		.step
		.filter(|_| studio.project.mode() == PlayMode::Pattern);
	let pattern = studio.project.pattern();
	let slot = channel.slot;

	for step in 0..step_count {
		let cell = egui::Rect::from_min_size(
			rect.min + vec2(step as f32 * width + STEP_GAP / 2.0, 0.0),
			vec2(width - STEP_GAP, rect.height()),
		);
		let off = if (step / steps_per_beat).is_multiple_of(2) {
			theme.step_off
		} else {
			theme.step_off_alternate
		};
		let fill = if pattern.has_step(slot, step) {
			theme.accent
		} else {
			off
		};

		painter.rect_filled(cell, CornerRadius::same(3), fill);

		if playing_step == Some(step) {
			painter.rect_stroke(
				cell,
				CornerRadius::same(3),
				Stroke::new(2.0, theme.playhead),
				StrokeKind::Inside,
			);
		}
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
		.map(|position| ((position.x - rect.left()) / width) as u32)
		.filter(|&step| step < step_count);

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
