use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Event, Key, RichText};

use super::export::render_pattern;
use super::windows::{OpenWindows, WindowRequest};
use super::{AudioSession, NoteInput, Recorder};
use crate::config::Settings;
use crate::engine::{EngineCommand, PreviewRequest};
use crate::project::Project;
use crate::sound::wav;
use crate::ui::browser::Browser;
use crate::ui::piano_roll::PianoRollState;
use crate::ui::status_bar::{AudioStatus, StatusLine};
use crate::ui::{
	CenterTab, Keymap, Meters, SoundEditor, Studio, Theme, TransportStatus, UiAction, channel_rack, menu_bar,
	mixer, piano_roll, status_bar, toolbar,
};

const FALLBACK_SAMPLE_RATE: u32 = 48_000;
const COMMAND_BUFFER_CAPACITY: usize = 256;
const WAV_FILTER: (&str, &[&str]) = ("WAV audio", &["wav"]);

#[derive(Debug)]
pub struct ResonaApp {
	settings: Settings,
	settings_path: Option<PathBuf>,
	audio: Result<AudioSession, String>,
	project: Project,
	theme: Theme,
	keymap: Keymap,
	note_input: NoteInput,
	meters: Meters,
	browser: Browser,
	editor: SoundEditor,
	piano_roll: PianoRollState,
	tab: CenterTab,
	recorder: Option<Recorder>,
	started_playback_for_recording: bool,
	recordings: u32,
	windows: OpenWindows,
	message: Option<String>,
	commands: Vec<EngineCommand>,
	actions: Vec<UiAction>,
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

		let (sample_rate, max_channels) = match &audio {
			Ok(session) => (session.handle.sample_rate(), session.handle.max_channels()),
			Err(_) => (FALLBACK_SAMPLE_RATE as f32, settings.engine.max_channels),
		};

		let mut commands = Vec::with_capacity(COMMAND_BUFFER_CAPACITY);
		let project = Project::from_settings(&settings, max_channels, sample_rate, &mut commands);
		let mut browser = Browser::default();
		browser.refresh(&settings.browser.sample_folders);

		Self {
			theme,
			keymap: Keymap::from_settings(&settings.keyboard),
			note_input: NoteInput::new(settings.ui.keyboard_octave, settings.synth.default_velocity),
			meters: Meters::new(&settings.ui, max_channels),
			editor: SoundEditor::new(&settings.editor, sample_rate as u32),
			browser,
			project,
			piano_roll: PianoRollState::default(),
			tab: CenterTab::default(),
			recorder: None,
			started_playback_for_recording: false,
			recordings: 0,
			windows: OpenWindows::default(),
			message: None,
			commands,
			actions: Vec::new(),
			last_frame_time: None,
			settings,
			settings_path,
			audio,
		}
	}

	fn transport_status(&self) -> TransportStatus {
		let recording = self.recorder.is_some();

		match &self.audio {
			Ok(session) => {
				let telemetry = session.handle.telemetry();

				TransportStatus {
					playing: telemetry.is_playing(),
					recording,
					playhead_frames: telemetry.playhead_frames(),
					sample_rate: session.handle.sample_rate(),
					step: telemetry.step(),
				}
			}
			Err(_) => TransportStatus {
				recording,
				..TransportStatus::default()
			},
		}
	}

	fn handle_keyboard(&mut self, context: &egui::Context, playing: bool) {
		let typing = context.egui_wants_keyboard_input();
		let (focused, events) = context.input(|input| (input.focused, input.events.clone()));

		if !focused {
			self.note_input.release_all(&mut self.commands);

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
			self.note_input.shift_octave(false);
		} else if pressed && Some(key) == self.keymap.octave_up {
			self.note_input.shift_octave(true);
		} else if let Some(offset) = self.keymap.note_offset(physical_key) {
			if !pressed {
				self.note_input.release(physical_key, &mut self.commands);
			} else if let Some(channel) = self.project.selected_channel() {
				self.note_input
					.press(physical_key, offset, channel.slot, &mut self.commands);
			}
		}
	}

	fn poll_recorder(&mut self) -> f32 {
		let Some(recorder) = &mut self.recorder else {
			self.editor.set_recording(None);

			return 0.0;
		};

		let peak = recorder.poll();
		self.editor.set_recording(Some(recorder.seconds()));

		peak
	}

	fn update_meters(&mut self, context: &egui::Context, input_peak: f32) {
		let now = context.input(|input| input.time);
		let elapsed = self.last_frame_time.map_or(0.0, |last| (now - last) as f32);
		let telemetry = self.audio.as_ref().ok().map(|session| session.handle.telemetry());

		self.last_frame_time = Some(now);
		self.meters.update(telemetry, input_peak, elapsed);
	}

	fn flush_commands(&mut self) {
		match &mut self.audio {
			Ok(session) => {
				for command in self.commands.drain(..) {
					session.handle.send(command);
				}

				session.handle.collect_garbage();
			}
			Err(_) => self.commands.clear(),
		}
	}

	fn schedule_repaint(&self, context: &egui::Context, status: &TransportStatus) {
		let telemetry = self.audio.as_ref().ok().map(|session| session.handle.telemetry());
		let voices = telemetry.map_or(0, |telemetry| telemetry.active_voices());
		let previewing = telemetry
			.and_then(|telemetry| telemetry.preview_frame())
			.is_some();
		let animating = status.playing
			|| status.recording
			|| previewing
			|| voices > 0
			|| self.meters.is_animating()
			|| self.note_input.any_held();

		if animating {
			let interval = 1.0 / self.settings.ui.refresh_rate_hz.max(1) as f32;

			context.request_repaint_after(Duration::from_secs_f32(interval));
		}
	}

	fn notify(&mut self, message: impl Into<String>) {
		let message = message.into();

		log::info!("{message}");
		self.message = Some(message);
	}

	fn report(&mut self, context: &str, error: impl std::fmt::Display) {
		let message = format!("{context}: {error}");

		log::warn!("{message}");
		self.message = Some(message);
	}

	fn handle_actions(&mut self, context: &egui::Context) {
		let actions = std::mem::take(&mut self.actions);

		for action in actions {
			self.handle_action(context, action);
		}
	}

	fn handle_action(&mut self, context: &egui::Context, action: UiAction) {
		match action {
			UiAction::NewProject => {
				self.commands.push(EngineCommand::Stop);
				self.project
					.reset(&self.settings.project.default_channels, &mut self.commands);
				self.notify("New project");
			}
			UiAction::ImportAudio => {
				if let Some(path) = pick_wav() {
					self.load_sample(&path);
				}
			}
			UiAction::ExportPattern => self.export_pattern(),
			UiAction::SaveSettings => self.save_settings(),
			UiAction::Quit => context.send_viewport_cmd(egui::ViewportCommand::Close),
			UiAction::ToggleRecording => self.toggle_recording(),
			UiAction::LoadSampleFile(path) => self.load_sample(&path),
			UiAction::EditFile(path) => self.edit_file(&path),
			UiAction::EditClip { clip, name } => {
				self.editor.load(clip, name);
				self.tab = CenterTab::SoundEditor;
			}
			UiAction::SendEditorToRack => {
				let clip = Arc::clone(self.editor.clip());
				let name = self.editor.name().to_owned();

				match self.project.add_sampler(&name, clip, &mut self.commands) {
					Some(_) => {
						self.tab = CenterTab::ChannelRack;
						self.notify(format!("{name} added to the channel rack"));
					}
					None => self.notify("The channel rack is full"),
				}
			}
			UiAction::OpenEditorFile => {
				if let Some(path) = pick_wav() {
					self.edit_file(&path);
				}
			}
			UiAction::SaveEditorFile => self.save_editor_file(),
			UiAction::PreviewEditor { start, end } => {
				self.commands.push(EngineCommand::Preview(Some(PreviewRequest {
					clip: Arc::clone(self.editor.clip()),
					start,
					end,
				})));
			}
			UiAction::StopPreview => self.commands.push(EngineCommand::Preview(None)),
			UiAction::ShowTab(tab) => self.tab = tab,
			UiAction::ShowWindow(window) => self.windows.open(window),
			UiAction::RefreshBrowser => self.browser.refresh(&self.settings.browser.sample_folders),
		}
	}

	fn toggle_recording(&mut self) {
		if let Some(recorder) = self.recorder.take() {
			let clip = recorder.finish();
			self.recordings += 1;

			if self.started_playback_for_recording {
				self.commands.push(EngineCommand::Stop);
				self.started_playback_for_recording = false;
			}

			let seconds = clip.duration_seconds();
			self.editor
				.load(Arc::new(clip), format!("Recording {}", self.recordings));
			self.tab = CenterTab::SoundEditor;
			self.notify(format!("Recorded {seconds:.1} s"));

			return;
		}

		match Recorder::start(&self.settings.recording) {
			Ok(recorder) => {
				self.notify(format!("Recording from {}", recorder.info().device_name));
				self.recorder = Some(recorder);
				self.tab = CenterTab::SoundEditor;

				if self.settings.recording.play_while_recording {
					self.commands.push(EngineCommand::Stop);
					self.commands.push(EngineCommand::Play);
					self.started_playback_for_recording = true;
				}
			}
			Err(error) => self.report("Cannot start recording", error),
		}
	}

	fn load_sample(&mut self, path: &Path) {
		match wav::read(path) {
			Ok(clip) => {
				let name = file_stem(path);

				if self
					.project
					.add_sampler(&name, Arc::new(clip), &mut self.commands)
					.is_some()
				{
					self.notify(format!("{name} added to the channel rack"));
				} else {
					self.notify("The channel rack is full");
				}
			}
			Err(error) => self.report(&format!("Cannot open {}", path.display()), error),
		}
	}

	fn edit_file(&mut self, path: &Path) {
		match wav::read(path) {
			Ok(clip) => {
				self.editor.load(Arc::new(clip), file_stem(path));
				self.tab = CenterTab::SoundEditor;
			}
			Err(error) => self.report(&format!("Cannot open {}", path.display()), error),
		}
	}

	fn save_editor_file(&mut self) {
		let Some(path) = rfd::FileDialog::new()
			.add_filter(WAV_FILTER.0, WAV_FILTER.1)
			.set_file_name(format!("{}.wav", self.editor.name()))
			.save_file()
		else {
			return;
		};

		match wav::write(&path, self.editor.clip(), self.settings.export.format) {
			Ok(()) => self.notify(format!("Saved {}", path.display())),
			Err(error) => self.report("Cannot save", error),
		}
	}

	fn export_pattern(&mut self) {
		let Some(path) = rfd::FileDialog::new()
			.add_filter(WAV_FILTER.0, WAV_FILTER.1)
			.set_file_name("pattern.wav")
			.save_file()
		else {
			return;
		};

		let export = &self.settings.export;
		let clip = render_pattern(&self.settings, &self.project, export.loops, export.tail_seconds);

		match wav::write(&path, &clip, export.format) {
			Ok(()) => self.notify(format!(
				"Exported {:.1} s to {}",
				clip.duration_seconds(),
				path.display()
			)),
			Err(error) => self.report("Cannot export", error),
		}
	}

	fn save_settings(&mut self) {
		self.settings.ui.keyboard_octave = self.note_input.octave();

		let Some(path) = self.settings_path.clone() else {
			return;
		};

		match self.settings.save(&path) {
			Ok(()) => self.notify(format!("Settings saved to {}", path.display())),
			Err(error) => self.report("Cannot save settings", error),
		}
	}
}

impl eframe::App for ResonaApp {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let context = ui.ctx().clone();
		let status = self.transport_status();

		self.handle_keyboard(&context, status.playing);

		let input_peak = self.poll_recorder();
		self.update_meters(&context, input_peak);

		let preview_frame = self
			.audio
			.as_ref()
			.ok()
			.and_then(|session| session.handle.telemetry().preview_frame());
		let audio_status = match &self.audio {
			Ok(session) => AudioStatus::Running {
				info: session.output.info(),
				active_voices: session.handle.telemetry().active_voices(),
			},
			Err(message) => AudioStatus::Failed(message),
		};
		let input_info = self.recorder.as_ref().map(|recorder| recorder.info().clone());
		let selected_name = self
			.project
			.selected_channel()
			.map(|channel| channel.name.clone());
		let keyboard_octave = self.note_input.octave();
		let message = self.message.clone();

		let mut studio = Studio {
			settings: &mut self.settings,
			project: &mut self.project,
			meters: &mut self.meters,
			theme: &self.theme,
			status: &status,
			commands: &mut self.commands,
			actions: &mut self.actions,
		};

		egui::Panel::top("menu").show(ui, |ui| menu_bar::show(ui, &mut studio, self.tab));
		egui::Panel::top("toolbar").show(ui, |ui| toolbar::show(ui, &mut studio));

		egui::Panel::bottom("status").show(ui, |ui| {
			status_bar::show(
				ui,
				StatusLine {
					audio: audio_status,
					input: input_info.as_ref(),
					keyboard_octave,
					selected_channel: selected_name.as_deref(),
					message: message.as_deref(),
				},
			);
		});

		if studio.settings.ui.show_mixer {
			let height = studio.settings.ui.mixer_height;
			egui::Panel::bottom("mixer")
				.resizable(true)
				.default_size(height)
				.show(ui, |ui| mixer::show(ui, &mut studio));
		}

		if studio.settings.ui.show_browser {
			let width = studio.settings.ui.browser_width;
			egui::Panel::left("browser")
				.resizable(true)
				.default_size(width)
				.show(ui, |ui| self.browser.show(ui, &mut studio));
		}

		if studio.settings.ui.show_inspector {
			let width = studio.settings.ui.inspector_width;
			egui::Panel::right("inspector")
				.resizable(true)
				.default_size(width)
				.show(ui, |ui| crate::ui::inspector::show(ui, &mut studio));
		}

		egui::CentralPanel::default().show(ui, |ui| {
			let tab = &mut self.tab;
			let editor = &mut self.editor;
			let piano_roll_state = &mut self.piano_roll;

			ui.horizontal(|ui| {
				for candidate in CenterTab::ALL {
					ui.selectable_value(tab, candidate, RichText::new(candidate.label()).strong());
				}
			});
			ui.separator();

			match *tab {
				CenterTab::ChannelRack => channel_rack::show(ui, &mut studio),
				CenterTab::PianoRoll => piano_roll::show(ui, &mut studio, piano_roll_state),
				CenterTab::SoundEditor => editor.show(ui, &mut studio, preview_frame),
			}
		});

		if self.windows.show(&context, &mut self.settings) == Some(WindowRequest::Export) {
			self.actions.push(UiAction::ExportPattern);
		}

		self.handle_actions(&context);
		self.flush_commands();
		self.schedule_repaint(&context, &status);
	}

	fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
		self.settings.ui.keyboard_octave = self.note_input.octave();

		if let Some(path) = &self.settings_path
			&& let Err(error) = self.settings.save(path)
		{
			log::warn!("could not save settings to {}: {error}", path.display());
		}
	}
}

fn pick_wav() -> Option<PathBuf> {
	rfd::FileDialog::new()
		.add_filter(WAV_FILTER.0, WAV_FILTER.1)
		.pick_file()
}

fn file_stem(path: &Path) -> String {
	path.file_stem()
		.map(|stem| stem.to_string_lossy().into_owned())
		.unwrap_or_else(|| "Sample".to_owned())
}
