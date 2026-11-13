use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Slider, Ui, vec2};

use super::{Knob, LevelMeter, Studio, Theme};
use crate::config::GAIN_DB_RANGE;
use crate::engine::MixerTarget;

const STRIP_WIDTH: f32 = 78.0;
const METER_SIZE: egui::Vec2 = vec2(8.0, 130.0);
const PAN_KNOB: f32 = 24.0;

struct StripView<'a> {
	name: &'a str,
	selected: bool,
	inserts: usize,
	gain_db: f32,
	pan: Option<f32>,
	muted: Option<bool>,
	solo: Option<bool>,
}

#[derive(Default)]
struct StripChange {
	select: bool,
	gain_db: Option<f32>,
	pan: Option<f32>,
	muted: Option<bool>,
	solo: Option<bool>,
	clear_effects: bool,
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	ui.horizontal(|ui| {
		ui.heading("Mixer");
		ui.label(RichText::new("Click a track to edit its effects in the inspector").weak());
	});

	ScrollArea::horizontal()
		.auto_shrink([false, false])
		.show(ui, |ui| {
			ui.horizontal_top(|ui| {
				master_strip(ui, studio);
				ui.separator();

				for index in 0..studio.project.channels().len() {
					channel_strip(ui, studio, index);
				}
			});
		});
}

fn master_strip(ui: &mut Ui, studio: &mut Studio<'_>) {
	let target = MixerTarget::Master;
	let view = StripView {
		name: "Master",
		selected: studio.project.mixer_target() == target,
		inserts: studio.project.inserts(target).len(),
		gain_db: studio.project.master_gain_db(),
		pan: None,
		muted: None,
		solo: None,
	};
	let theme = *studio.theme;
	let change = strip(ui, &theme, &view, &mut studio.meters.master);

	if change.select {
		studio.project.set_mixer_target(target);
	}

	if change.clear_effects {
		clear_effects(studio, target);
	}

	if let Some(gain_db) = change.gain_db {
		studio.project.set_master_gain_db(gain_db, studio.commands);
	}
}

fn channel_strip(ui: &mut Ui, studio: &mut Studio<'_>, index: usize) {
	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	let target = MixerTarget::Channel(channel.slot);
	let slot = channel.slot;
	let name = channel.name.clone();
	let view = StripView {
		name: &name,
		selected: studio.project.mixer_target() == target,
		inserts: channel.inserts.len(),
		gain_db: channel.gain_db,
		pan: Some(channel.pan),
		muted: Some(channel.muted),
		solo: Some(channel.solo),
	};
	let theme = *studio.theme;
	let meters = studio
		.meters
		.channels
		.get_mut(slot)
		.map(std::slice::from_mut)
		.unwrap_or_default();
	let change = strip(ui, &theme, &view, meters);

	if change.select {
		studio.project.set_mixer_target(target);
		studio.project.select(index);
	}

	if change.clear_effects {
		clear_effects(studio, target);
	}

	if let Some(gain_db) = change.gain_db {
		studio.project.set_gain_db(index, gain_db, studio.commands);
	}

	if let Some(pan) = change.pan {
		studio.project.set_pan(index, pan, studio.commands);
	}

	if let Some(muted) = change.muted {
		studio.project.set_muted(index, muted, studio.commands);
	}

	if let Some(solo) = change.solo {
		studio.project.set_solo(index, solo, studio.commands);
	}
}

fn strip(ui: &mut Ui, theme: &Theme, view: &StripView<'_>, meters: &mut [LevelMeter]) -> StripChange {
	let mut change = StripChange::default();
	let fill = if view.selected {
		theme.accent.gamma_multiply(0.18)
	} else {
		ui.visuals().faint_bg_color
	};

	Frame::group(ui.style())
		.fill(fill)
		.inner_margin(Margin::same(4))
		.show(ui, |ui| {
			ui.set_width(STRIP_WIDTH);

			ui.vertical_centered(|ui| {
				let title = ui.selectable_label(view.selected, RichText::new(view.name).strong());

				if title.clicked() || title.secondary_clicked() {
					change.select = true;
				}

				title
					.on_hover_text("Click to edit effects, right-click for options")
					.context_menu(|ui| {
						ui.label(RichText::new(view.name).strong());
						ui.separator();

						if let Some(muted) = view.muted
							&& ui.button(if muted { "Unmute" } else { "Mute" }).clicked()
						{
							change.muted = Some(!muted);
							ui.close();
						}

						if let Some(solo) = view.solo
							&& ui.button(if solo { "Unsolo" } else { "Solo" }).clicked()
						{
							change.solo = Some(!solo);
							ui.close();
						}

						if ui.button("Reset volume").clicked() {
							change.gain_db = Some(0.0);
							ui.close();
						}

						if view.pan.is_some() && ui.button("Center pan").clicked() {
							change.pan = Some(0.0);
							ui.close();
						}

						ui.separator();

						if ui
							.add_enabled(view.inserts > 0, egui::Button::new("Remove all effects"))
							.clicked()
						{
							change.clear_effects = true;
							ui.close();
						}
					});

				ui.horizontal(|ui| {
					for meter in meters.iter_mut() {
						meter.show(ui, theme, METER_SIZE);
					}

					let mut gain_db = view.gain_db;
					let fader = Slider::new(&mut gain_db, GAIN_DB_RANGE)
						.vertical()
						.show_value(false);

					if ui.add_sized(vec2(18.0, METER_SIZE.y), fader).changed() {
						change.gain_db = Some(gain_db);
					}
				});

				ui.label(
					RichText::new(format!("{:.1} dB", view.gain_db))
						.monospace()
						.small(),
				);

				if let Some(pan) = view.pan {
					let mut value = pan;

					if ui
						.add(
							Knob::new(&mut value, -1.0, 1.0, 0.0)
								.diameter(PAN_KNOB)
								.label("Pan"),
						)
						.changed()
					{
						change.pan = Some(value);
					}
				}

				ui.horizontal(|ui| {
					if let Some(muted) = view.muted
						&& ui.selectable_label(muted, "M").on_hover_text("Mute").clicked()
					{
						change.muted = Some(!muted);
					}

					if let Some(solo) = view.solo
						&& ui.selectable_label(solo, "S").on_hover_text("Solo").clicked()
					{
						change.solo = Some(!solo);
					}
				});

				let inserts = if view.inserts == 0 {
					RichText::new("no FX").weak().small()
				} else {
					RichText::new(format!("FX × {}", view.inserts))
						.small()
						.color(theme.accent)
				};

				if ui.label(inserts).clicked() {
					change.select = true;
				}
			});
		});

	change
}

fn clear_effects(studio: &mut Studio<'_>, target: MixerTarget) {
	while !studio.project.inserts(target).is_empty() {
		studio.project.remove_insert(target, 0, studio.commands);
	}
}
