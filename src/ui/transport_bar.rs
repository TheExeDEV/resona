use eframe::egui::{self, Button, DragValue, RichText, Slider, Ui, vec2};

use super::{LevelMeter, Theme};
use crate::config::{GAIN_DB_RANGE, Settings};
use crate::dsp::units::db_to_gain;
use crate::engine::{EngineCommand, MusicalPosition, TEMPO_RANGE, frames_per_beat};

const BUTTON_SIZE: egui::Vec2 = vec2(34.0, 26.0);
const METER_SIZE: egui::Vec2 = vec2(160.0, 14.0);
const TEMPO_DRAG_SPEED: f64 = 0.2;
const POSITION_FONT_SIZE: f32 = 18.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransportStatus {
	pub playing: bool,
	pub playhead_frames: u64,
	pub sample_rate: f32,
}

pub fn show(
	ui: &mut Ui,
	settings: &mut Settings,
	status: &TransportStatus,
	meter: &mut LevelMeter,
	theme: &Theme,
	commands: &mut Vec<EngineCommand>,
) {
	ui.horizontal_centered(|ui| {
		transport_buttons(ui, status.playing, theme, commands);
		ui.separator();
		position_display(ui, settings, status, theme);
		ui.separator();
		tempo_control(ui, settings, commands);
		metronome_toggle(ui, settings, commands);
		ui.separator();
		master_gain(ui, settings, commands);
		meter.show(ui, theme, METER_SIZE);
	});
}

fn transport_buttons(ui: &mut Ui, playing: bool, theme: &Theme, commands: &mut Vec<EngineCommand>) {
	let (icon, hint, command) = if playing {
		("⏸", "Pause", EngineCommand::Pause)
	} else {
		("⏵", "Play", EngineCommand::Play)
	};

	let play = Button::new(RichText::new(icon).color(theme.accent))
		.min_size(BUTTON_SIZE)
		.selected(playing);

	if ui.add(play).on_hover_text(hint).clicked() {
		commands.push(command);
	}

	if ui
		.add(Button::new("⏹").min_size(BUTTON_SIZE))
		.on_hover_text("Stop")
		.clicked()
	{
		commands.push(EngineCommand::Stop);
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

	if ui.add(tempo).on_hover_text("Drag or type the tempo").changed() {
		commands.push(EngineCommand::SetTempo(settings.engine.tempo_bpm));
	}
}

fn metronome_toggle(ui: &mut Ui, settings: &mut Settings, commands: &mut Vec<EngineCommand>) {
	let enabled = &mut settings.metronome.enabled;

	if ui
		.toggle_value(enabled, "🔔")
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

fn format_clock(seconds: f64) -> String {
	let total_millis = (seconds.max(0.0) * 1000.0) as u64;
	let minutes = total_millis / 60_000;
	let seconds = (total_millis / 1000) % 60;
	let millis = total_millis % 1000;

	format!("{minutes}:{seconds:02}.{millis:03}")
}
