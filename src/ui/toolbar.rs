use eframe::egui::{
	self, Color32, ComboBox, CornerRadius, DragValue, Frame, Margin, RichText, Slider, TextEdit, Ui, vec2,
};

use super::icons::{Icon, icon_button};
use super::{Meters, Studio, Theme, UiAction};
use crate::config::{GAIN_DB_RANGE, Settings};
use crate::engine::{EngineCommand, MusicalPosition, TEMPO_RANGE, frames_per_beat};
use crate::project::{PlayMode, Project};

const BUTTON_SIZE: egui::Vec2 = vec2(34.0, 28.0);
const METER_SIZE: egui::Vec2 = vec2(150.0, 7.0);
const TEMPO_DRAG_SPEED: f64 = 0.2;
const POSITION_FONT_SIZE: f32 = 20.0;
const RECORD_COLOR: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
const PATTERN_STEPS_RANGE: std::ops::RangeInclusive<u32> = 1..=256;
const PATTERN_PICKER_WIDTH: f32 = 140.0;
const ANALYZER_SIZE: egui::Vec2 = vec2(180.0, 28.0);
const ANALYZER_BARS: usize = 36;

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
		mode_switch(ui, studio.project, studio.commands);
		ui.separator();
		position_display(ui, studio.project, studio.status, studio.theme);
		ui.separator();
		lcd(ui, studio.theme, |ui| {
			tempo_control(ui, studio.project, studio.commands)
		});
		pattern_picker(ui, studio.project, studio.commands);
		metronome_toggle(ui, studio.settings, studio.commands);
		ui.separator();
		master_gain(ui, studio.project, studio.commands);
		master_meters(ui, studio.meters, studio.theme);
		analyzer(ui, studio);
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

fn mode_switch(ui: &mut Ui, project: &mut Project, commands: &mut Vec<EngineCommand>) {
	ui.vertical(|ui| {
		ui.spacing_mut().item_spacing.y = 0.0;

		for (mode, label, hint) in [
			(PlayMode::Pattern, "PAT", "Play the current pattern in a loop"),
			(PlayMode::Song, "SONG", "Play the playlist arrangement"),
		] {
			let text = RichText::new(label).small().strong();

			if ui
				.selectable_label(project.mode() == mode, text)
				.on_hover_text(hint)
				.clicked()
			{
				project.set_mode(mode, commands);
			}
		}
	});
}

fn position_display(ui: &mut Ui, project: &Project, status: &TransportStatus, theme: &Theme) {
	let beat_length = frames_per_beat(status.sample_rate, project.tempo_bpm());
	let loop_frames = beat_length * f64::from(project.loop_steps()) / f64::from(project.steps_per_beat());
	let frames = if loop_frames > 0.0 {
		(status.playhead_frames as f64 % loop_frames) as u64
	} else {
		status.playhead_frames
	};
	let position = MusicalPosition::from_frames(frames, beat_length, project.beats_per_bar());
	let seconds = if status.sample_rate > 0.0 {
		frames as f64 / f64::from(status.sample_rate)
	} else {
		0.0
	};

	lcd(ui, theme, |ui| {
		ui.label(
			RichText::new(position.to_string())
				.monospace()
				.size(POSITION_FONT_SIZE)
				.color(theme.accent),
		);
		ui.label(
			RichText::new(format_clock(seconds))
				.monospace()
				.color(theme.accent.gamma_multiply(0.6)),
		);
	});
}

fn lcd(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui)) {
	Frame::new()
		.fill(theme.background)
		.corner_radius(CornerRadius::same(theme.corner_radius))
		.inner_margin(Margin::symmetric(10, 2))
		.show(ui, |ui| {
			ui.horizontal_centered(add_contents);
		});
}

fn tempo_control(ui: &mut Ui, project: &mut Project, commands: &mut Vec<EngineCommand>) {
	let mut tempo = project.tempo_bpm();
	let editor = DragValue::new(&mut tempo)
		.range(TEMPO_RANGE)
		.speed(TEMPO_DRAG_SPEED)
		.max_decimals(2)
		.suffix(" BPM");

	if ui.add(editor).on_hover_text("Tempo").changed() {
		project.set_tempo(tempo, commands);
	}
}

fn pattern_picker(ui: &mut Ui, project: &mut Project, commands: &mut Vec<EngineCommand>) {
	let current = project.current_pattern_index();
	let mut selected = current;

	ComboBox::from_id_salt("pattern_picker")
		.width(PATTERN_PICKER_WIDTH)
		.selected_text(&project.pattern().name)
		.show_ui(ui, |ui| {
			for (index, pattern) in project.patterns().iter().enumerate() {
				ui.selectable_value(&mut selected, index, &pattern.name);
			}
		});

	if selected != current {
		project.select_pattern(selected, commands);
	}

	if ui.small_button("+").on_hover_text("New pattern").clicked() {
		project.add_pattern(commands);
	}

	ui.menu_button("...", |ui| {
		let index = project.current_pattern_index();
		let mut name = project.pattern().name.clone();

		ui.label("Name");
		if ui
			.add(TextEdit::singleline(&mut name).desired_width(160.0))
			.changed()
		{
			project.rename_pattern(index, name);
		}

		if ui.button("Duplicate").clicked() {
			project.duplicate_pattern(index, commands);
			ui.close();
		}

		if ui
			.add_enabled(project.patterns().len() > 1, egui::Button::new("Delete"))
			.clicked()
		{
			project.remove_pattern(index, commands);
			ui.close();
		}
	});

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
		.on_hover_text("Click on every beat")
		.changed()
	{
		commands.push(EngineCommand::SetMetronome(*enabled));
	}
}

fn master_gain(ui: &mut Ui, project: &mut Project, commands: &mut Vec<EngineCommand>) {
	let mut gain_db = project.master_gain_db();
	let slider = Slider::new(&mut gain_db, GAIN_DB_RANGE)
		.suffix(" dB")
		.max_decimals(1);

	if ui.add(slider).on_hover_text("Master level").changed() {
		project.set_master_gain_db(gain_db, commands);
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

fn analyzer(ui: &mut Ui, studio: &Studio<'_>) {
	lcd(ui, studio.theme, |ui| {
		let (rect, response) = ui.allocate_exact_size(ANALYZER_SIZE, egui::Sense::hover());
		studio
			.spectrum
			.paint_bars(&ui.painter_at(rect), rect, studio.theme, ANALYZER_BARS);
		response.on_hover_text("Master spectrum");
	});
}

fn format_clock(seconds: f64) -> String {
	let total_millis = (seconds.max(0.0) * 1000.0) as u64;
	let minutes = total_millis / 60_000;
	let seconds = (total_millis / 1000) % 60;
	let millis = total_millis % 1000;

	format!("{minutes}:{seconds:02}.{millis:03}")
}
