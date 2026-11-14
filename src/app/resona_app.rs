use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Event, Key, Modifiers, RichText};

use super::export::render_project;
use super::settings_window::{SettingsRequest, SettingsWindow};
use super::windows::{OpenWindows, WindowRequest};
use super::{AudioSession, NoteInput, Recorder};
use crate::config::{APP_NAME, Settings};
use crate::engine::{EngineCommand, PreviewRequest};
use crate::instruments::InstrumentKind;
use crate::project::{ClipSource, PROJECT_EXTENSION, Project, ProjectSetup, project_file_in};
use crate::sound::wav;
use crate::ui::browser::Browser;
use crate::ui::piano_roll::PianoRollState;
use crate::ui::playlist::PlaylistState;
use crate::ui::start_screen::{StartAction, StartScreen, Template};
use crate::ui::status_bar::{AudioStatus, StatusLine};
use crate::ui::{
	CenterTab, Keymap, Meters, SoundEditor, Spectrum, Studio, Theme, TransportStatus, UiAction, Window,
	channel_rack, menu_bar, mixer, piano_roll, playlist, status_bar, toolbar,
};

const FALLBACK_SAMPLE_RATE: u32 = 48_000;
const COMMAND_BUFFER_CAPACITY: usize = 256;
const WAV_FILTER: (&str, &[&str]) = ("WAV audio", &["wav"]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
	Start,
	Studio,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
	StartScreen,
	Open(PathBuf),
	Quit,
}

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
	spectrum: Spectrum,
	browser: Browser,
	editor: SoundEditor,
	piano_roll: PianoRollState,
	playlist: PlaylistState,
	start: StartScreen,
	screen: Screen,
	tab: CenterTab,
	recorder: Option<Recorder>,
	started_playback_for_recording: bool,
	recordings: u32,
	windows: OpenWindows,
	settings_window: SettingsWindow,
	pending: Option<Pending>,
	allow_close: bool,
	theme_changed: bool,
	title: String,
	message: Option<String>,
	commands: Vec<EngineCommand>,
	actions: Vec<UiAction>,
	last_frame_time: Option<f64>,
	elapsed: f32,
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

		let (sample_rate, max_channels) = engine_shape(&audio, &settings);
		let mut commands = Vec::with_capacity(COMMAND_BUFFER_CAPACITY);
		let project = Project::from_settings(&settings, max_channels, sample_rate, &mut commands);
		let mut browser = Browser::default();
		browser.refresh(&settings.browser.sample_folders);

		Self {
			theme,
			keymap: Keymap::from_settings(&settings.keyboard),
			note_input: NoteInput::new(settings.ui.keyboard_octave, settings.synth.default_velocity),
			meters: Meters::new(&settings.ui, max_channels),
			spectrum: Spectrum::new(&settings.ui, sample_rate),
			editor: SoundEditor::new(&settings.editor, sample_rate as u32),
			playlist: PlaylistState::new(settings.ui.playlist_step_width, settings.ui.playlist_track_height),
			start: StartScreen::new(&settings.project),
			screen: if settings.project.show_start_screen {
				Screen::Start
			} else {
				Screen::Studio
			},
			settings_window: SettingsWindow::new(&settings),
			browser,
			project,
			piano_roll: PianoRollState::default(),
			tab: CenterTab::default(),
			recorder: None,
			started_playback_for_recording: false,
			recordings: 0,
			windows: OpenWindows::default(),
			pending: None,
			allow_close: false,
			theme_changed: false,
			title: String::new(),
			message: None,
			commands,
			actions: Vec::new(),
			last_frame_time: None,
			elapsed: 0.0,
			settings,
			settings_path,
			audio,
		}
	}

	fn setup(&self) -> ProjectSetup {
		let (sample_rate, max_channels) = engine_shape(&self.audio, &self.settings);

		ProjectSetup::from_settings(&self.settings, max_channels, sample_rate)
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
		let shortcuts = [
			(
				Modifiers::COMMAND | Modifiers::SHIFT,
				Key::S,
				UiAction::SaveProjectAs,
			),
			(Modifiers::COMMAND, Key::S, UiAction::SaveProject),
			(Modifiers::COMMAND, Key::O, UiAction::OpenProject),
			(Modifiers::COMMAND, Key::N, UiAction::ShowStartScreen),
			(Modifiers::NONE, Key::F5, UiAction::ShowTab(CenterTab::Playlist)),
			(
				Modifiers::NONE,
				Key::F6,
				UiAction::ShowTab(CenterTab::ChannelRack),
			),
			(Modifiers::NONE, Key::F7, UiAction::ShowTab(CenterTab::PianoRoll)),
			(
				Modifiers::NONE,
				Key::F8,
				UiAction::ShowTab(CenterTab::SoundEditor),
			),
			(Modifiers::NONE, Key::F10, UiAction::ShowWindow(Window::Settings)),
		];

		for (modifiers, key, action) in shortcuts {
			if context.input_mut(|input| input.consume_key(modifiers, key)) {
				self.actions.push(action);
			}
		}

		if context.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F9)) {
			self.settings.ui.show_mixer = !self.settings.ui.show_mixer;
		}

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
		self.elapsed = self.last_frame_time.map_or(0.0, |last| (now - last) as f32);
		let telemetry = self.audio.as_ref().ok().map(|session| session.handle.telemetry());

		self.last_frame_time = Some(now);
		self.meters.update(telemetry, input_peak, self.elapsed);

		if let Ok(session) = &mut self.audio {
			session.handle.drain_analysis(self.spectrum.incoming_mut());
		}

		self.spectrum.update(self.elapsed);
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
			|| self.settings_window.is_testing()
			|| self.meters.is_animating()
			|| self.spectrum.is_active()
			|| self.note_input.any_held();

		if animating {
			let interval = 1.0 / self.settings.ui.refresh_rate_hz.max(1) as f32;

			context.request_repaint_after(Duration::from_secs_f32(interval));
		}
	}

	fn update_title(&mut self, context: &egui::Context) {
		let title = match self.screen {
			Screen::Start => APP_NAME.to_owned(),
			Screen::Studio => format!(
				"{}{} - {APP_NAME}",
				self.project.name(),
				if self.project.is_dirty() { " *" } else { "" }
			),
		};

		if title != self.title {
			context.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
			self.title = title;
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
			UiAction::ShowStartScreen => self.guard(Pending::StartScreen, context),
			UiAction::OpenProject => {
				if let Some(path) = pick_project() {
					self.guard(Pending::Open(path), context);
				}
			}
			UiAction::OpenRecent(path) => self.guard(Pending::Open(path), context),
			UiAction::SaveProject => {
				self.save_project(false);
			}
			UiAction::SaveProjectAs => {
				self.save_project(true);
			}
			UiAction::ImportAudio => {
				if let Some(path) = pick_wav() {
					self.load_sample(&path);
				}
			}
			UiAction::ExportProject => self.export_project(),
			UiAction::SaveSettings => self.save_settings(),
			UiAction::Quit => self.guard(Pending::Quit, context),
			UiAction::ToggleRecording => self.toggle_recording(),
			UiAction::LoadSampleFile(path) => self.load_sample(&path),
			UiAction::EditFile(path) => self.edit_file(&path),
			UiAction::EditClip { clip, name } => {
				self.editor.load(clip, name);
				self.tab = CenterTab::SoundEditor;
			}
			UiAction::SendEditorToRack => self.send_editor_to_project(),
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
			UiAction::SelectPattern(index) => self.project.select_pattern(index, &mut self.commands),
			UiAction::ShowTab(tab) => self.tab = tab,
			UiAction::ShowWindow(Window::Settings) => self.settings_window.open(),
			UiAction::ShowWindow(window) => self.windows.open(window),
			UiAction::RefreshBrowser => self.browser.refresh(&self.settings.browser.sample_folders),
		}
	}

	fn guard(&mut self, pending: Pending, context: &egui::Context) {
		if self.screen == Screen::Studio && self.project.is_dirty() {
			self.pending = Some(pending);
		} else {
			self.proceed(pending, context);
		}
	}

	fn proceed(&mut self, pending: Pending, context: &egui::Context) {
		match pending {
			Pending::StartScreen => {
				self.commands.push(EngineCommand::Stop);
				self.start = StartScreen::new(&self.settings.project);
				self.screen = Screen::Start;
			}
			Pending::Open(path) => self.open_project(&path),
			Pending::Quit => {
				self.allow_close = true;
				context.send_viewport_cmd(egui::ViewportCommand::Close);
			}
		}
	}

	fn new_project(&mut self, name: &str, folder: &Path, template: Template) {
		let path = project_file_in(folder, name);

		if path.exists() {
			self.start.error = Some(format!("{} already exists", path.display()));

			return;
		}

		let kinds: Vec<InstrumentKind> = match template {
			Template::Beat => self.settings.project.default_channels.clone(),
			Template::Empty => Vec::new(),
		};

		self.commands.push(EngineCommand::Stop);
		self.project = Project::new(self.setup());
		self.project.reset(&kinds, &mut self.commands);

		match self.project.save(&path) {
			Ok(()) => {
				self.settings.project.remember(&path);
				self.screen = Screen::Studio;
				self.tab = CenterTab::Playlist;
				self.notify(format!("Created {}", path.display()));
			}
			Err(error) => self.start.error = Some(error.to_string()),
		}
	}

	fn open_project(&mut self, path: &Path) {
		let mut commands = Vec::new();

		match Project::load(path, self.setup(), &mut commands) {
			Ok(project) => {
				self.commands.push(EngineCommand::Stop);
				self.commands.extend(commands);
				self.project = project;
				self.settings.project.remember(path);
				self.screen = Screen::Studio;
				self.tab = CenterTab::Playlist;
				self.notify(format!("Opened {}", path.display()));
			}
			Err(error) => {
				self.start.error = Some(error.to_string());
				self.report(&format!("Cannot open {}", path.display()), error);
			}
		}
	}

	fn save_project(&mut self, choose_path: bool) -> bool {
		let path = match (self.project.path(), choose_path) {
			(Some(path), false) => path.to_path_buf(),
			_ => {
				let Some(path) = rfd::FileDialog::new()
					.add_filter("Resona project", &[PROJECT_EXTENSION])
					.set_directory(&self.settings.project.projects_folder)
					.set_file_name(format!("{}.{PROJECT_EXTENSION}", self.project.name()))
					.save_file()
				else {
					return false;
				};

				path
			}
		};

		match self.project.save(&path) {
			Ok(()) => {
				self.settings.project.remember(&path);
				self.notify(format!("Saved {}", path.display()));

				true
			}
			Err(error) => {
				self.report("Cannot save the project", error);

				false
			}
		}
	}

	fn handle_start(&mut self, action: StartAction) {
		match action {
			StartAction::Create {
				name,
				folder,
				template,
			} => self.new_project(&name, &folder, template),
			StartAction::Browse => {
				if let Some(path) = pick_project() {
					self.open_project(&path);
				}
			}
			StartAction::Open(path) => self.open_project(&path),
			StartAction::Forget(path) => self.settings.project.forget(&path),
			StartAction::ChooseFolder => {
				if let Some(folder) = rfd::FileDialog::new()
					.set_directory(&self.start.folder)
					.pick_folder()
				{
					self.start.set_folder(folder);
				}
			}
			StartAction::Continue => {
				self.commands.push(EngineCommand::Stop);
				self.project = Project::new(self.setup());
				let kinds = self.settings.project.default_channels.clone();
				self.project.reset(&kinds, &mut self.commands);
				self.screen = Screen::Studio;
			}
		}
	}

	fn handle_settings(&mut self, request: SettingsRequest) {
		match request {
			SettingsRequest::ApplyAudio => self.restart_audio(),
			SettingsRequest::Save => self.save_settings(),
			SettingsRequest::ApplyTheme => {
				self.theme = Theme::from_settings(&self.settings.theme);
				self.theme_changed = true;
			}
			SettingsRequest::ChooseProjectsFolder => {
				if let Some(folder) = rfd::FileDialog::new().pick_folder() {
					self.settings.project.projects_folder = folder;
				}
			}
			SettingsRequest::AddSampleFolder => {
				if let Some(folder) = rfd::FileDialog::new().pick_folder()
					&& !self.settings.browser.sample_folders.contains(&folder)
				{
					self.settings.browser.sample_folders.push(folder);
					self.browser.refresh(&self.settings.browser.sample_folders);
				}
			}
			SettingsRequest::RemoveSampleFolder(folder) => {
				self.settings
					.browser
					.sample_folders
					.retain(|existing| existing != &folder);
				self.browser.refresh(&self.settings.browser.sample_folders);
			}
		}
	}

	fn restart_audio(&mut self) {
		self.recorder = None;
		self.commands.clear();
		self.audio = Err("Restarting audio".to_owned());
		self.audio = AudioSession::start(&self.settings).map_err(|error| error.to_string());

		match &self.audio {
			Ok(session) => {
				let sample_rate = session.handle.sample_rate();
				let max_channels = session.handle.max_channels();
				let device = session.output.info().device_name.clone();

				self.project.set_sample_rate(sample_rate);
				self.project.set_max_channels(max_channels);
				self.meters = Meters::new(&self.settings.ui, max_channels);
				self.spectrum = Spectrum::new(&self.settings.ui, sample_rate);
				self.project.sync_all(&mut self.commands);
				self.commands
					.push(EngineCommand::SetMetronome(self.settings.metronome.enabled));
				self.notify(format!("Audio restarted on {device} at {sample_rate} Hz"));
			}
			Err(error) => {
				let error = error.clone();
				self.report("Cannot restart audio", error);
			}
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
			self.notify(format!(
				"Recorded {seconds:.1} s - edit it, then press “Send to project”"
			));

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

	fn send_editor_to_project(&mut self) {
		let clip = Arc::clone(self.editor.clip());
		let name = self.editor.name().to_owned();

		let Some(index) = self.project.add_sampler(&name, clip, &mut self.commands) else {
			self.notify("The channel rack is full");

			return;
		};

		let Some(slot) = self.project.channel(index).map(|channel| channel.slot) else {
			return;
		};

		let source = ClipSource::Audio(slot);
		let track = (0..self.project.playlist().tracks.len())
			.find(|track| {
				!self
					.project
					.playlist()
					.clips
					.iter()
					.any(|clip| clip.track == *track)
			})
			.unwrap_or(0);

		self.project.add_clip(track, 0, source, &mut self.commands);
		self.playlist.set_brush(source);
		self.tab = CenterTab::Playlist;
		self.notify(format!("{name} added to the channel rack and the playlist"));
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

	fn export_project(&mut self) {
		let Some(path) = rfd::FileDialog::new()
			.add_filter(WAV_FILTER.0, WAV_FILTER.1)
			.set_file_name(format!("{}.wav", self.project.name()))
			.save_file()
		else {
			return;
		};

		let export = &self.settings.export;
		let clip = render_project(&self.settings, &self.project, export.loops, export.tail_seconds);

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

	fn unsaved_prompt(&mut self, context: &egui::Context) {
		let Some(pending) = self.pending.clone() else {
			return;
		};

		let mut decision = None;

		egui::Modal::new(egui::Id::unique("unsaved_changes")).show(context, |ui| {
			ui.heading("Save changes?");
			ui.label(format!("“{}” has unsaved changes.", self.project.name()));
			ui.add_space(8.0);

			ui.horizontal(|ui| {
				if ui.button(RichText::new("Save").strong()).clicked() {
					decision = Some(true);
				}

				if ui.button("Don't save").clicked() {
					decision = Some(false);
				}

				if ui.button("Cancel").clicked() {
					self.pending = None;
				}
			});
		});

		match decision {
			Some(true) => {
				if self.save_project(false) {
					self.pending = None;
					self.proceed(pending, context);
				}
			}
			Some(false) => {
				self.pending = None;
				self.proceed(pending, context);
			}
			None => {}
		}
	}

	fn handle_close_request(&mut self, context: &egui::Context) {
		if context.input(|input| input.viewport().close_requested())
			&& !self.allow_close
			&& self.screen == Screen::Studio
			&& self.project.is_dirty()
		{
			context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
			self.pending = Some(Pending::Quit);
		}
	}

	fn studio(&mut self, ui: &mut egui::Ui, status: &TransportStatus) {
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
			spectrum: &self.spectrum,
			theme: &self.theme,
			status,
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

			ui.horizontal(|ui| {
				for candidate in CenterTab::ALL {
					ui.selectable_value(tab, candidate, RichText::new(candidate.label()).strong())
						.on_hover_text(candidate.shortcut());
				}

				ui.separator();
				ui.toggle_value(&mut studio.settings.ui.show_mixer, "Mixer")
					.on_hover_text("F9");
				ui.toggle_value(&mut studio.settings.ui.show_browser, "Browser");
				ui.toggle_value(&mut studio.settings.ui.show_inspector, "Inspector");
			});
			ui.separator();

			match *tab {
				CenterTab::Playlist => playlist::show(ui, &mut studio, &mut self.playlist),
				CenterTab::ChannelRack => channel_rack::show(ui, &mut studio),
				CenterTab::PianoRoll => piano_roll::show(ui, &mut studio, &mut self.piano_roll),
				CenterTab::SoundEditor => self.editor.show(ui, &mut studio, preview_frame),
			}
		});
	}
}

impl eframe::App for ResonaApp {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let context = ui.ctx().clone();
		let status = self.transport_status();

		self.handle_close_request(&context);

		let input_peak = self.poll_recorder();
		self.update_meters(&context, input_peak);

		match self.screen {
			Screen::Start => {
				let action = self.start.show(ui, &self.theme, &mut self.settings.project);

				if let Some(action) = action {
					self.handle_start(action);
				}
			}
			Screen::Studio => {
				self.handle_keyboard(&context, status.playing);
				self.studio(ui, &status);

				if self
					.windows
					.show(&context, &mut self.settings, self.project.mode())
					== Some(WindowRequest::Export)
				{
					self.actions.push(UiAction::ExportProject);
				}
			}
		}

		if let Some(request) =
			self.settings_window
				.show(&context, &mut self.settings, &self.theme, self.elapsed)
		{
			self.handle_settings(request);
		}

		self.handle_actions(&context);

		if std::mem::take(&mut self.theme_changed) {
			self.theme.apply(&context);
		}

		self.unsaved_prompt(&context);
		self.update_title(&context);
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

fn engine_shape(audio: &Result<AudioSession, String>, settings: &Settings) -> (f32, usize) {
	match audio {
		Ok(session) => (session.handle.sample_rate(), session.handle.max_channels()),
		Err(_) => (FALLBACK_SAMPLE_RATE as f32, settings.engine.max_channels),
	}
}

fn pick_wav() -> Option<PathBuf> {
	rfd::FileDialog::new()
		.add_filter(WAV_FILTER.0, WAV_FILTER.1)
		.pick_file()
}

fn pick_project() -> Option<PathBuf> {
	rfd::FileDialog::new()
		.add_filter("Resona project", &[PROJECT_EXTENSION])
		.pick_file()
}

fn file_stem(path: &Path) -> String {
	path.file_stem()
		.map(|stem| stem.to_string_lossy().into_owned())
		.unwrap_or_else(|| "Sample".to_owned())
}
