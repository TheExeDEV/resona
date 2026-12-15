use std::sync::Arc;

use eframe::egui::{
	Align, Button, CollapsingHeader, ComboBox, DragValue, Frame, Layout, RichText, ScrollArea, TextEdit, Ui,
};

use super::{Knob, Studio, UiAction, eq_graph};
use crate::config::GAIN_DB_RANGE;
use crate::dsp::units::NoteName;
use crate::dsp::{ENVELOPE_TIME_RANGE, Waveform};
use crate::effects::{EffectKind, ParamSpec};
use crate::engine::MixerTarget;
use crate::instruments::InstrumentKind;
use crate::project::{ChannelState, EffectState};

const KNOB_DIAMETER: f32 = 30.0;
const MAX_BURSTS: u32 = 8;

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
		CollapsingHeader::new(RichText::new("Channel").strong())
			.default_open(true)
			.show(ui, |ui| channel_section(ui, studio));

		let target = studio.project.mixer_target();
		let title = match target {
			MixerTarget::Master => "Effects · Master".to_owned(),
			MixerTarget::Channel(slot) => studio
				.project
				.index_of_slot(slot)
				.and_then(|index| studio.project.channel(index))
				.map_or_else(
					|| "Effects".to_owned(),
					|channel| format!("Effects · {}", channel.name),
				),
		};

		CollapsingHeader::new(RichText::new(title).strong())
			.id_salt("effects")
			.default_open(true)
			.show(ui, |ui| effects_section(ui, studio, target));
	});
}

fn channel_section(ui: &mut Ui, studio: &mut Studio<'_>) {
	let Some(index) = studio.project.selected() else {
		ui.label(RichText::new("No channel selected").weak());

		return;
	};

	let Some(channel) = studio.project.channel(index).cloned() else {
		return;
	};

	let mut name = channel.name.clone();
	if ui
		.add(TextEdit::singleline(&mut name).desired_width(f32::INFINITY))
		.changed()
	{
		studio.project.rename_channel(index, name);
	}

	ui.label(RichText::new(channel.kind.label()).weak());

	ui.horizontal(|ui| {
		let mut gain = channel.gain_db;
		let volume = Knob::new(&mut gain, *GAIN_DB_RANGE.start(), *GAIN_DB_RANGE.end(), 0.0)
			.diameter(KNOB_DIAMETER)
			.label("Volume")
			.unit("dB");

		if ui.add(volume).changed() {
			studio.project.set_gain_db(index, gain, studio.commands);
		}

		let mut pan = channel.pan;
		if ui
			.add(
				Knob::new(&mut pan, -1.0, 1.0, 0.0)
					.diameter(KNOB_DIAMETER)
					.label("Pan"),
			)
			.changed()
		{
			studio.project.set_pan(index, pan, studio.commands);
		}

		if ui
			.button("Effects…")
			.on_hover_text("Show this channel's mixer effects")
			.clicked()
		{
			studio
				.project
				.set_mixer_target(MixerTarget::Channel(channel.slot));
		}
	});

	ui.separator();

	match channel.kind {
		InstrumentKind::Synth => synth_controls(ui, studio, index, &channel),
		InstrumentKind::Sampler => sampler_controls(ui, studio, index, &channel),
		_ => drum_controls(ui, studio, index, &channel),
	}
}

fn synth_controls(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, channel: &ChannelState) {
	ui.horizontal_wrapped(|ui| {
		for waveform in Waveform::ALL {
			if ui
				.selectable_label(channel.waveform == waveform, waveform.label())
				.clicked()
			{
				studio.project.set_waveform(index, waveform, studio.commands);
			}
		}
	});

	let mut envelope = channel.envelope;
	let (min, max) = (0.001, *ENVELOPE_TIME_RANGE.end());
	let mut changed = false;

	ui.horizontal_wrapped(|ui| {
		changed |= ui
			.add(time_knob(&mut envelope.attack_seconds, "Attack", min, max))
			.changed();
		changed |= ui
			.add(time_knob(&mut envelope.decay_seconds, "Decay", min, max))
			.changed();
		changed |= ui
			.add(
				Knob::new(&mut envelope.sustain_level, 0.0, 1.0, 0.7)
					.diameter(KNOB_DIAMETER)
					.label("Sustain"),
			)
			.changed();
		changed |= ui
			.add(time_knob(&mut envelope.release_seconds, "Release", min, max))
			.changed();
	});

	if changed {
		studio.project.set_envelope(index, envelope, studio.commands);
	}
}

fn time_knob<'a>(value: &'a mut f32, label: &'a str, min: f32, max: f32) -> Knob<'a> {
	let default = *value;

	Knob::new(value, min, max, default)
		.logarithmic(true)
		.diameter(KNOB_DIAMETER)
		.label(label)
		.unit("s")
}

fn drum_controls(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, channel: &ChannelState) {
	let mut params = channel.drum;
	let defaults = studio.settings.drums.for_kind(channel.kind);
	let mut changed = false;

	ui.horizontal_wrapped(|ui| {
		let knobs = [
			(
				&mut params.tone_start_hz,
				defaults.tone_start_hz,
				20.0,
				12_000.0,
				"Start",
				"Hz",
				true,
			),
			(
				&mut params.tone_end_hz,
				defaults.tone_end_hz,
				20.0,
				12_000.0,
				"End",
				"Hz",
				true,
			),
			(
				&mut params.pitch_decay_ms,
				defaults.pitch_decay_ms,
				1.0,
				500.0,
				"Sweep",
				"ms",
				true,
			),
			(
				&mut params.decay_ms,
				defaults.decay_ms,
				5.0,
				2_000.0,
				"Decay",
				"ms",
				true,
			),
			(
				&mut params.noise_mix,
				defaults.noise_mix,
				0.0,
				1.0,
				"Noise",
				"",
				false,
			),
			(
				&mut params.noise_highpass_hz,
				defaults.noise_highpass_hz,
				20.0,
				15_000.0,
				"Noise HP",
				"Hz",
				true,
			),
			(
				&mut params.burst_spacing_ms,
				defaults.burst_spacing_ms,
				1.0,
				50.0,
				"Spacing",
				"ms",
				true,
			),
			(
				&mut params.gain_db,
				defaults.gain_db,
				-36.0,
				6.0,
				"Gain",
				"dB",
				false,
			),
		];

		for (value, default, min, max, label, unit, logarithmic) in knobs {
			let knob = Knob::new(value, min, max, default)
				.logarithmic(logarithmic)
				.diameter(KNOB_DIAMETER)
				.label(label)
				.unit(unit);

			changed |= ui.add(knob).changed();
		}
	});

	ui.horizontal(|ui| {
		ui.label("Bursts");
		changed |= ui
			.add(DragValue::new(&mut params.bursts).range(1..=MAX_BURSTS))
			.changed();
	});

	if changed {
		studio.project.set_drum(index, params, studio.commands);
	}
}

fn sampler_controls(ui: &mut Ui, studio: &mut Studio<'_>, index: usize, channel: &ChannelState) {
	match &channel.sample {
		Some(clip) => {
			ui.label(format!(
				"{:.2} s · {} Hz · {} frames",
				clip.duration_seconds(),
				clip.sample_rate(),
				clip.len()
			));

			if ui.button("Edit in sound editor").clicked() {
				studio.actions.push(UiAction::EditClip {
					clip: Arc::clone(clip),
					name: channel.name.clone(),
				});
			}
		}
		None => {
			ui.label(RichText::new("No sample loaded").weak());
		}
	}

	ui.horizontal(|ui| {
		ui.label("Root note");

		let mut root = channel.root_note;
		if ui.add(DragValue::new(&mut root).range(0..=127)).changed() {
			studio.project.set_root_note(index, root, studio.commands);
		}

		ui.label(NoteName(root).to_string());
	});
}

fn plugin_controls(ui: &mut Ui, studio: &mut Studio<'_>, effect: &EffectState) {
	let Some(instance) = effect.loaded_plugin() else {
		ui.label(RichText::new("This plugin could not be loaded. Check that it is still installed.").weak());

		return;
	};

	if !instance.has_editor() {
		ui.label(RichText::new("This plugin has no window of its own").weak());

		return;
	}

	let label = if instance.is_editor_open() {
		"Show plugin window"
	} else {
		"Open plugin window"
	};

	if ui.button(label).clicked()
		&& let Err(error) = instance.open_editor()
	{
		studio.actions.push(UiAction::Notify(error));
	}
}

fn effects_section(ui: &mut Ui, studio: &mut Studio<'_>, target: MixerTarget) {
	let count = studio.project.inserts(target).len();
	let mut index = 0;

	while index < count.min(studio.project.inserts(target).len()) {
		let effect = studio.project.inserts(target)[index].clone();

		Frame::group(ui.style()).show(ui, |ui| {
			let mut removed = false;

			let header = ui.horizontal(|ui| {
				let mut enabled = !effect.bypass;

				if ui
					.checkbox(&mut enabled, "")
					.on_hover_text("On / bypass")
					.changed()
				{
					studio
						.project
						.set_insert_bypass(target, index, !enabled, studio.commands);
				}

				ui.label(RichText::new(effect.label()).strong());

				ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
					let delete = Button::new(RichText::new("Delete").color(ui.visuals().error_fg_color));

					if ui.add(delete).on_hover_text("Remove this effect").clicked() {
						studio.project.remove_insert(target, index, studio.commands);
						removed = true;
					}

					if ui
						.small_button("Down")
						.on_hover_text("Move down the chain")
						.clicked()
					{
						studio.project.move_insert(target, index, false, studio.commands);
					}

					if ui.small_button("Up").on_hover_text("Move up the chain").clicked() {
						studio.project.move_insert(target, index, true, studio.commands);
					}
				});
			});

			header.response.context_menu(|ui| {
				if ui
					.button(if effect.bypass { "Turn on" } else { "Bypass" })
					.clicked()
				{
					studio
						.project
						.set_insert_bypass(target, index, !effect.bypass, studio.commands);
					ui.close();
				}

				if ui.button("Reset to defaults").clicked() {
					for (param, spec) in effect.kind.params().iter().enumerate() {
						studio
							.project
							.set_insert_value(target, index, param, spec.default, studio.commands);
					}

					ui.close();
				}

				ui.separator();

				if ui.button("Delete effect").clicked() {
					studio.project.remove_insert(target, index, studio.commands);
					removed = true;
					ui.close();
				}
			});

			if removed {
				return;
			}

			if effect.kind == EffectKind::Plugin {
				plugin_controls(ui, studio, &effect);
			}

			let sample_rate = studio.project.sample_rate();
			let graph_id = ui.scope_id().with(("eq", target, index));

			for (param, value) in eq_graph::show(
				ui,
				studio.theme,
				effect.kind,
				&effect.values,
				sample_rate,
				graph_id,
				Some(studio.spectrum),
			) {
				studio
					.project
					.set_insert_value(target, index, param, value, studio.commands);
			}

			ui.horizontal_wrapped(|ui| {
				for (param, spec) in effect.kind.params().iter().enumerate() {
					if let Some(value) =
						param_control(ui, spec, effect.values.get(param), (target, index, param))
					{
						studio
							.project
							.set_insert_value(target, index, param, value, studio.commands);
					}
				}
			});
		});

		index += 1;
	}

	ui.menu_button("+ Add effect", |ui| {
		for kind in EffectKind::ALL {
			if ui.button(kind.label()).clicked() {
				if !studio.project.add_insert(target, kind, studio.commands) {
					log::warn!("the effect chain is full");
				}

				ui.close();
			}
		}
	});
}

pub fn param_control(
	ui: &mut Ui,
	spec: &ParamSpec,
	current: f32,
	id: impl std::hash::Hash + std::fmt::Debug,
) -> Option<f32> {
	let mut value = current;

	if !spec.choices.is_empty() {
		let mut choice = value.round().max(0.0) as usize;
		let selected = spec.choices.get(choice).copied().unwrap_or_default();
		let mut changed = false;

		ui.vertical(|ui| {
			ui.label(RichText::new(spec.name).small());
			ComboBox::from_id_salt(id)
				.selected_text(selected)
				.show_ui(ui, |ui| {
					for (option, label) in spec.choices.iter().enumerate() {
						changed |= ui.selectable_value(&mut choice, option, *label).changed();
					}
				});
		});

		return changed.then_some(choice as f32);
	}

	let knob = Knob::new(&mut value, spec.min, spec.max, spec.default)
		.logarithmic(spec.logarithmic)
		.diameter(KNOB_DIAMETER)
		.label(spec.name)
		.unit(spec.unit);

	ui.add(knob).changed().then_some(value)
}
