use eframe::egui::{self, Button, CornerRadius, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, vec2};

use super::{CenterTab, Knob, Studio, UiAction};
use crate::config::GAIN_DB_RANGE;
use crate::instruments::InstrumentKind;

const ROW_HEIGHT: f32 = 30.0;
const NAME_WIDTH: f32 = 120.0;
const SMALL_KNOB: f32 = 22.0;
const STEP_GAP: f32 = 2.0;
const MUTE_SIZE: egui::Vec2 = vec2(14.0, 14.0);

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	header(ui, studio);
	ui.separator();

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
		let response = ui.add(name).on_hover_text(channel.kind.label());

		if response.clicked() {
			studio.project.select(index);
		}

		if response.double_clicked() {
			studio.project.select(index);
			studio.actions.push(UiAction::ShowTab(CenterTab::PianoRoll));
		}

		steps(ui, studio, index);

		if ui.small_button("x").on_hover_text("Remove channel").clicked() {
			studio.project.remove_channel(index, studio.commands);
			keep = false;
		}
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
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let painter = ui.painter_at(rect);
	let theme = studio.theme;
	let playing_step = studio.status.step;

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
		let fill = if channel.has_step(step) { theme.accent } else { off };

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

	if response.clicked()
		&& let Some(position) = response.interact_pointer_pos()
	{
		let step = ((position.x - rect.left()) / width) as u32;

		if step < step_count {
			studio.project.select(index);
			studio.project.toggle_step(index, step, studio.commands);
		}
	}
}
