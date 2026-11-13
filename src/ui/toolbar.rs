use eframe::egui::{self, Color32, DragValue, RichText, Slider, Ui, vec2};

use super::icons::{Icon, icon_button};
use super::{Meters, Studio, Theme, UiAction};
use crate::config::{GAIN_DB_RANGE, Settings};
use crate::dsp::units::db_to_gain;
use crate::engine::{EngineCommand, MusicalPosition, TEMPO_RANGE, frames_per_beat};
use crate::project::Project;

const BUTTON_SIZE: egui::Vec2 = vec2(34.0, 28.0);
const METER_SIZE: egui::Vec2 = vec2(150.0, 7.0);
const TEMPO_DRAG_SPEED: f64 = 0.2;
const POSITION_FONT_SIZE: f32 = 20.0;
const RECORD_COLOR: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
const PATTERN_STEPS_RANGE: std::ops::RangeInclusive<u32> = 1..=256;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransportStatus {
	pub playing: bool,
	pub recording: bool,
	pub playhead_frames: u64,
	pub sample_rate: f32,
	pub step: Option<u32>,
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>) {
	ui.horizontal_centered(|ui| {
		transport_buttons(ui, studio.status, studio.theme, studio.commands, studio.actions);
		ui.separator();
		position_display(ui, studio.settings, studio.status, studio.theme);
		ui.separator();
		tempo_control(ui, studio.settings, studio.commands);
		pattern_length(ui, studio.project, studio.commands);
		metronome_toggle(ui, studio.settings, studio.commands);
		ui.separator();
		master_gain(ui, studio.settings, studio.commands);
		master_meters(ui, studio.meters, studio.theme);
		ui.separator();
		ui.label(RichText::new(format!("CPU {:>3.0}%", studio.meters.cpu_load * 100.0)).monospace())
			.on_hover_text("Share of the audio deadline used by the engine");
	});
}

fn transport_buttons(
	ui: &mut Ui,
	status: &TransportStatus,
	theme: &Theme,
	commands: &mut Vec<EngineCommand>,
	actions: &mut Vec<UiAction>,
) {
	let (icon, hint, command) = if status.playing {
		(Icon::Pause, "Pause", EngineCommand::Pause)
	} else {
		(Icon::Play, "Play (Space)", EngineCommand::Play)
	};

	if icon_button(ui, icon, BUTTON_SIZE, status.playing, theme.accent)
		.on_hover_text(hint)
		.clicked()
	{
		commands.push(command);
	}

	if icon_button(ui, Icon::Stop, BUTTON_SIZE, false, ui.visuals().text_color())
		.on_hover_text("Stop")
		.clicked()
	{
		commands.push(EngineCommand::Stop);
	}

	if icon_button(ui, Icon::Record, BUTTON_SIZE, status.recording, RECORD_COLOR)
		.on_hover_text("Record from the microphone into the sound editor")
		.clicked()
	{
		actions.push(UiAction::ToggleRecording);
	}
}

fn position_display(ui: &mut Ui, settings: &Settings, status: &TransportStatus, theme: &Theme) {
	let beat_length = frames_per_beat(status.sample_rate, settings.engine.tempo_bpm);
	let position =
		MusicalPosition::from_frames(status.playhead_frames, beat_length, settings.engine.beats_per_bar);
	let seconds = if status.sample_rate > 0.0 {
		status.playhead_frames as f64 / f64::from(status.sample_rate)
	} else {
		0.0
	};

	ui.label(
		RichText::new(position.to_string())
			.monospace()
			.size(POSITION_FONT_SIZE)
			.color(theme.accent),
	);
	ui.label(RichText::new(format_clock(seconds)).monospace().weak());
}

fn tempo_control(ui: &mut Ui, settings: &mut Settings, commands: &mut Vec<EngineCommand>) {
	let tempo = DragValue::new(&mut settings.engine.tempo_bpm)
		.range(TEMPO_RANGE)
		.speed(TEMPO_DRAG_SPEED)
		.max_decimals(2)
		.suffix(" BPM");

	if ui.add(tempo).on_hover_text("Tempo").changed() {
		commands.push(EngineCommand::SetTempo(settings.engine.tempo_bpm));
	}
}

fn pattern_length(ui: &mut Ui, project: &mut Project, commands: &mut Vec<EngineCommand>) {
	let mut steps = project.pattern_steps();
	let editor = DragValue::new(&mut steps)
		.range(PATTERN_STEPS_RANGE)
		.suffix(" steps");

	if ui.add(editor).on_hover_text("Pattern length").changed() {
		project.set_pattern_steps(steps, commands);
	}
}

fn metronome_toggle(ui: &mut Ui, settings: &mut Settings, commands: &mut Vec<EngineCommand>) {
	let enabled = &mut settings.metronome.enabled;

	if ui
		.toggle_value(enabled, "Metronome")
		.on_hover_text("Metronome")
		.changed()
	{
		commands.push(EngineCommand::SetMetronome(*enabled));
	}
}

fn master_gain(ui: &mut Ui, settings: &mut Settings, commands: &mut Vec<EngineCommand>) {
	let gain_db = &mut settings.engine.master_gain_db;
	let slider = Slider::new(gain_db, GAIN_DB_RANGE).suffix(" dB").max_decimals(1);

	if ui.add(slider).on_hover_text("Master level").changed() {
		commands.push(EngineCommand::SetMasterGain(db_to_gain(*gain_db)));
	}
}

fn master_meters(ui: &mut Ui, meters: &mut Meters, theme: &Theme) {
	ui.vertical(|ui| {
		ui.spacing_mut().item_spacing.y = 2.0;

		for meter in &mut meters.master {
			meter.show(ui, theme, METER_SIZE);
		}
	});
}

fn format_clock(seconds: f64) -> String {
	let total_millis = (seconds.max(0.0) * 1000.0) as u64;
	let minutes = total_millis / 60_000;
	let seconds = (total_millis / 1000) % 60;
	let millis = total_millis % 1000;

	format!("{minutes}:{seconds:02}.{millis:03}")
}
