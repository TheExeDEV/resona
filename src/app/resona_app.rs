use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{self, Event, Key};

use super::AudioSession;
use crate::config::Settings;
use crate::engine::EngineCommand;
use crate::ui::status_bar::AudioStatus;
use crate::ui::transport_bar::TransportStatus;
use crate::ui::{Keymap, LevelMeter, Piano, Theme, status_bar, synth_panel, transport_bar};

const COMMAND_BUFFER_CAPACITY: usize = 64;

#[derive(Debug)]
pub struct ResonaApp {
	settings: Settings,
	settings_path: Option<PathBuf>,
	audio: Result<AudioSession, String>,
	theme: Theme,
	keymap: Keymap,
	piano: Piano,
	meter: LevelMeter,
	commands: Vec<EngineCommand>,
	held_keys: Vec<(Key, u8)>,
	last_frame_time: Option<f64>,
}

impl ResonaApp {
	pub fn new(
		creation: &eframe::CreationContext<'_>,
		settings: Settings,
		settings_path: Option<PathBuf>,
		audio: Result<AudioSession, String>,
	) -> Self {
		let theme = Theme::from_settings(&settings.theme);
		theme.apply(&creation.egui_ctx);

		Self {
			theme,
			keymap: Keymap::from_settings(&settings.keyboard),
			piano: Piano::new(&settings.ui, settings.synth.default_velocity),
			meter: LevelMeter::new(&settings.ui),
			commands: Vec::with_capacity(COMMAND_BUFFER_CAPACITY),
			held_keys: Vec::with_capacity(settings.keyboard.note_keys.len()),
			last_frame_time: None,
			settings,
			settings_path,
			audio,
		}
	}

	fn transport_status(&self) -> TransportStatus {
		match &self.audio {
			Ok(session) => TransportStatus {
				playing: session.handle.telemetry().is_playing(),
				playhead_frames: session.handle.telemetry().playhead_frames(),
				sample_rate: session.handle.sample_rate(),
			},
			Err(_) => TransportStatus::default(),
		}
	}

	fn active_voices(&self) -> u32 {
		self.audio
			.as_ref()
			.map_or(0, |session| session.handle.telemetry().active_voices())
	}

	fn handle_keyboard(&mut self, context: &egui::Context, playing: bool) {
		let typing = context.egui_wants_keyboard_input();
		let (focused, events) = context.input(|input| (input.focused, input.events.clone()));

		if !focused {
			self.release_held_keys();

			return;
		}

		if typing {
			return;
		}

		for event in events {
			let Event::Key {
				key,
				physical_key,
				pressed,
				repeat,
				modifiers,
			} = event
			else {
				continue;
			};

			if repeat || modifiers.command || modifiers.alt {
				continue;
			}

			self.handle_key(key, physical_key.unwrap_or(key), pressed, playing);
		}
	}

	fn handle_key(&mut self, key: Key, physical_key: Key, pressed: bool, playing: bool) {
		if pressed && Some(key) == self.keymap.play_stop {
			self.commands.push(if playing {
				EngineCommand::Stop
			} else {
				EngineCommand::Play
			});
		} else if pressed && Some(key) == self.keymap.octave_down {
			self.piano.shift_octave(false);
		} else if pressed && Some(key) == self.keymap.octave_up {
			self.piano.shift_octave(true);
		} else if let Some(offset) = self.keymap.note_offset(physical_key) {
			if pressed {
				self.press_key(physical_key, offset);
			} else {
				self.release_key(physical_key);
			}
		}
	}

	fn press_key(&mut self, key: Key, offset: u8) {
		if self.held_keys.iter().any(|&(held, _)| held == key) {
			return;
		}

		if let Some(note) = self.piano.note_at_offset(offset) {
			self.piano.press(note, &mut self.commands);
			self.held_keys.push((key, note));
		}
	}

	fn release_key(&mut self, key: Key) {
		if let Some(index) = self.held_keys.iter().position(|&(held, _)| held == key) {
			let (_, note) = self.held_keys.swap_remove(index);

			self.piano.release(note, &mut self.commands);
		}
	}

	fn release_held_keys(&mut self) {
		self.held_keys.clear();
		self.piano.release_all(&mut self.commands);
	}

	fn update_meter(&mut self, context: &egui::Context) {
		let now = context.input(|input| input.time);
		let elapsed = self.last_frame_time.map_or(0.0, |last| (now - last) as f32);
		let peak = self
			.audio
			.as_ref()
			.map_or(0.0, |session| session.handle.telemetry().take_peak());

		self.last_frame_time = Some(now);
		self.meter.update(peak, elapsed);
	}

	fn flush_commands(&mut self) {
		match &mut self.audio {
			Ok(session) => {
				for command in self.commands.drain(..) {
					session.handle.send(command);
				}
			}
			Err(_) => self.commands.clear(),
		}
	}

	fn schedule_repaint(&self, context: &egui::Context, playing: bool) {
		let animating =
			playing || self.active_voices() > 0 || self.meter.is_animating() || self.piano.any_held();

		if animating {
			let interval = 1.0 / self.settings.ui.refresh_rate_hz.max(1) as f32;

			context.request_repaint_after(Duration::from_secs_f32(interval));
		}
	}

	fn save_settings(&mut self) {
		self.settings.ui.piano_base_octave = self.piano.base_octave();

		let Some(path) = &self.settings_path else {
			return;
		};

		if let Err(error) = self.settings.save(path) {
			log::warn!("could not save settings to {}: {error}", path.display());
		}
	}
}

impl eframe::App for ResonaApp {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let context = ui.ctx().clone();
		let status = self.transport_status();

		self.handle_keyboard(&context, status.playing);
		self.update_meter(&context);

		egui::Panel::top("transport").show(ui, |ui| {
			transport_bar::show(
				ui,
				&mut self.settings,
				&status,
				&mut self.meter,
				&self.theme,
				&mut self.commands,
			);
		});

		let audio_status = match &self.audio {
			Ok(session) => AudioStatus::Running {
				info: session.output.info(),
				active_voices: session.handle.telemetry().active_voices(),
			},
			Err(message) => AudioStatus::Failed(message),
		};
		let base_octave = self.piano.base_octave();

		egui::Panel::bottom("status").show(ui, |ui| status_bar::show(ui, audio_status, base_octave));

		egui::Panel::bottom("piano").resizable(false).show(ui, |ui| {
			self.piano.show(ui, &self.theme, &mut self.commands);
		});

		egui::CentralPanel::default().show(ui, |ui| {
			synth_panel::show(ui, &mut self.settings.synth, &mut self.commands);
		});

		self.flush_commands();
		self.schedule_repaint(&context, status.playing);
	}

	fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
		self.save_settings();
	}
}
