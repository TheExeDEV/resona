use std::path::PathBuf;

use eframe::egui::{self, ComboBox, DragValue, Grid, RichText, Slider, Ui, vec2};

use super::Recorder;
use crate::audio::{input_device_names, output_device_names};
use crate::config::{BackdropStyle, GpuBackend, Rgb, Settings, ThemePreset};
use crate::ui::surface::glass_window;
use crate::ui::{LevelMeter, Theme};

const THEME_CARD_SIZE: egui::Vec2 = vec2(152.0, 104.0);
const THEME_PREVIEW_HEIGHT: f32 = 72.0;
const THEME_CARD_RADIUS: u8 = 12;
const THEME_CARD_INSET: f32 = 4.0;
const THEME_SWATCH_START: f32 = 28.0;
const THEME_SWATCH_STEP: f32 = 34.0;
const THEME_SWATCH_RADIUS: f32 = 9.0;
const SAMPLE_RATES: [Option<u32>; 5] = [None, Some(44_100), Some(48_000), Some(88_200), Some(96_000)];
const BUFFER_SIZES: [Option<u32>; 8] = [
	None,
	Some(32),
	Some(64),
	Some(128),
	Some(256),
	Some(512),
	Some(1024),
	Some(2048),
];
const METER_SIZE: egui::Vec2 = vec2(260.0, 12.0);
const WINDOW_SIZE: [f32; 2] = [560.0, 460.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
	#[default]
	Audio,
	Microphone,
	Projects,
	Interface,
	Appearance,
}

impl Tab {
	const ALL: [Self; 5] = [
		Self::Audio,
		Self::Microphone,
		Self::Projects,
		Self::Interface,
		Self::Appearance,
	];

	const fn label(self) -> &'static str {
		match self {
			Self::Audio => "Audio",
			Self::Microphone => "Microphone",
			Self::Projects => "Projects",
			Self::Interface => "Interface",
			Self::Appearance => "Appearance",
		}
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsRequest {
	ApplyAudio,
	Save,
	ApplyTheme,
	ChooseProjectsFolder,
	AddSampleFolder,
	RemoveSampleFolder(PathBuf),
}

#[derive(Debug)]
pub struct SettingsWindow {
	pub open: bool,
	tab: Tab,
	outputs: Vec<String>,
	inputs: Vec<String>,
	test: Option<Recorder>,
	test_meter: LevelMeter,
	test_error: Option<String>,
}

impl SettingsWindow {
	pub fn new(settings: &Settings) -> Self {
		Self {
			open: false,
			tab: Tab::default(),
			outputs: Vec::new(),
			inputs: Vec::new(),
			test: None,
			test_meter: LevelMeter::new(&settings.ui),
			test_error: None,
		}
	}

	pub fn open(&mut self) {
		self.outputs = output_device_names();
		self.inputs = input_device_names();
		self.open = true;
	}

	pub fn is_testing(&self) -> bool {
		self.test.is_some()
	}

	pub fn stop_test(&mut self) {
		self.test = None;
	}

	pub fn show(
		&mut self,
		context: &egui::Context,
		settings: &mut Settings,
		theme: &Theme,
		elapsed: f32,
	) -> Option<SettingsRequest> {
		if !self.open {
			self.stop_test();

			return None;
		}

		if let Some(test) = &mut self.test {
			let peak = test.poll();
			self.test_meter.update(peak, elapsed);
		}

		let mut request = None;
		let mut open = self.open;

		let window = egui::Window::new("Settings").default_size(WINDOW_SIZE);

		glass_window(context, "Settings", &mut open, theme, window, |ui| {
			ui.horizontal(|ui| {
				for tab in Tab::ALL {
					ui.selectable_value(&mut self.tab, tab, RichText::new(tab.label()).strong());
				}
			});
			ui.separator();

			match self.tab {
				Tab::Audio => self.audio(ui, settings, &mut request),
				Tab::Microphone => self.microphone(ui, settings, theme),
				Tab::Projects => projects(ui, settings, &mut request),
				Tab::Interface => interface(ui, settings, &mut request),
				Tab::Appearance => appearance(ui, settings, theme, &mut request),
			}

			ui.separator();

			if ui.button("Save settings").clicked() {
				request = Some(SettingsRequest::Save);
			}
		});

		self.open = open;

		if !self.open || self.tab != Tab::Microphone {
			self.stop_test();
		}

		request
	}

	fn audio(&mut self, ui: &mut Ui, settings: &mut Settings, request: &mut Option<SettingsRequest>) {
		Grid::new("audio_settings")
			.num_columns(2)
			.spacing([16.0, 8.0])
			.show(ui, |ui| {
				ui.label("Output device");
				device_picker(
					ui,
					"output_device",
					&self.outputs,
					&mut settings.audio.output_device,
				);
				ui.end_row();

				ui.label("Sample rate");
				ComboBox::from_id_salt("sample_rate")
					.selected_text(rate_label(settings.audio.sample_rate))
					.show_ui(ui, |ui| {
						for rate in SAMPLE_RATES {
							ui.selectable_value(&mut settings.audio.sample_rate, rate, rate_label(rate));
						}
					});
				ui.end_row();

				ui.label("Buffer size");
				ComboBox::from_id_salt("buffer_size")
					.selected_text(buffer_label(settings.audio.buffer_frames))
					.show_ui(ui, |ui| {
						for frames in BUFFER_SIZES {
							ui.selectable_value(
								&mut settings.audio.buffer_frames,
								frames,
								buffer_label(frames),
							);
						}
					});
				ui.end_row();
			});

		ui.label(
			RichText::new("Smaller buffers lower the latency but need a faster computer")
				.weak()
				.small(),
		);
		ui.add_space(8.0);

		if ui.button("Apply and restart audio").clicked() {
			*request = Some(SettingsRequest::ApplyAudio);
		}
	}

	fn microphone(&mut self, ui: &mut Ui, settings: &mut Settings, theme: &Theme) {
		Grid::new("microphone_settings")
			.num_columns(2)
			.spacing([16.0, 8.0])
			.show(ui, |ui| {
				ui.label("Microphone");
				let before = settings.recording.input_device.clone();
				device_picker(
					ui,
					"input_device",
					&self.inputs,
					&mut settings.recording.input_device,
				);

				if before != settings.recording.input_device {
					self.stop_test();
				}

				ui.end_row();

				ui.label("Input buffer");
				ui.add(Slider::new(&mut settings.recording.buffer_seconds, 0.5..=30.0).suffix(" s"));
				ui.end_row();

				ui.label("While recording");
				ui.checkbox(&mut settings.recording.play_while_recording, "Play the project");
				ui.end_row();
			});

		ui.add_space(8.0);

		ui.horizontal(|ui| {
			let testing = self.test.is_some();

			if ui
				.button(if testing { "Stop test" } else { "Test microphone" })
				.clicked()
			{
				if testing {
					self.stop_test();
				} else {
					match Recorder::start(&settings.recording) {
						Ok(recorder) => {
							self.test = Some(recorder);
							self.test_error = None;
						}
						Err(error) => self.test_error = Some(error.to_string()),
					}
				}
			}

			self.test_meter.show(ui, theme, METER_SIZE);
		});

		if let Some(test) = &self.test {
			ui.label(RichText::new(format!("Listening to {}", test.info().device_name)).weak());
		}

		if let Some(error) = &self.test_error {
			ui.colored_label(ui.visuals().error_fg_color, error);
		}
	}
}

fn projects(ui: &mut Ui, settings: &mut Settings, request: &mut Option<SettingsRequest>) {
	Grid::new("project_settings")
		.num_columns(2)
		.spacing([16.0, 8.0])
		.show(ui, |ui| {
			ui.label("Projects folder");
			ui.horizontal(|ui| {
				ui.label(RichText::new(settings.project.projects_folder.display().to_string()).small());

				if ui.small_button("Change…").clicked() {
					*request = Some(SettingsRequest::ChooseProjectsFolder);
				}
			});
			ui.end_row();

			ui.label("Default tempo");
			ui.add(
				DragValue::new(&mut settings.engine.tempo_bpm)
					.range(crate::engine::TEMPO_RANGE)
					.suffix(" BPM"),
			);
			ui.end_row();

			ui.label("Pattern length");
			ui.add(
				DragValue::new(&mut settings.sequencer.pattern_steps)
					.range(1..=256)
					.suffix(" steps"),
			);
			ui.end_row();

			ui.label("Playlist tracks");
			ui.add(DragValue::new(&mut settings.project.playlist_tracks).range(1..=500));
			ui.end_row();

			ui.label("Start screen");
			ui.checkbox(&mut settings.project.show_start_screen, "Show at startup");
			ui.end_row();
		});

	ui.add_space(8.0);
	ui.label(RichText::new("Sample folders").strong());

	for folder in settings.browser.sample_folders.clone() {
		ui.horizontal(|ui| {
			ui.label(folder.display().to_string());

			if ui.small_button("x").clicked() {
				*request = Some(SettingsRequest::RemoveSampleFolder(folder.clone()));
			}
		});
	}

	if ui.small_button("+ Add folder…").clicked() {
		*request = Some(SettingsRequest::AddSampleFolder);
	}
}

fn interface(ui: &mut Ui, settings: &mut Settings, request: &mut Option<SettingsRequest>) {
	Grid::new("interface_settings")
		.num_columns(2)
		.spacing([16.0, 8.0])
		.show(ui, |ui| {
			ui.label("Accent color");
			let accent = &mut settings.theme.accent;
			let mut rgb = [accent.red, accent.green, accent.blue];

			if ui.color_edit_button_srgb(&mut rgb).changed() {
				*accent = Rgb::new(rgb[0], rgb[1], rgb[2]);
				*request = Some(SettingsRequest::ApplyTheme);
			}
			ui.end_row();

			ui.label("Refresh rate");
			ui.add(Slider::new(&mut settings.ui.refresh_rate_hz, 10..=240).suffix(" Hz"));
			ui.end_row();

			ui.label("Meter falloff");
			ui.add(Slider::new(&mut settings.ui.meter_falloff_db_per_second, 1.0..=96.0).suffix(" dB/s"));
			ui.end_row();

			ui.label("Open maximized");
			ui.checkbox(&mut settings.ui.start_maximized, "");
			ui.end_row();
		});
}

fn appearance(ui: &mut Ui, settings: &mut Settings, theme: &Theme, request: &mut Option<SettingsRequest>) {
	if let Some(preset) = theme_picker(ui, settings.appearance.preset, theme) {
		preset.apply(&mut settings.theme, &mut settings.appearance);
		*request = Some(SettingsRequest::ApplyTheme);
	}

	ui.add_space(16.0);

	let appearance = &mut settings.appearance;
	let mut changed = false;

	Grid::new("appearance_settings")
		.num_columns(2)
		.spacing([16.0, 8.0])
		.show(ui, |ui| {
			ui.label("Graphics");
			ComboBox::from_id_salt("gpu_backend")
				.selected_text(appearance.gpu_backend.label())
				.show_ui(ui, |ui| {
					for backend in GpuBackend::ALL {
						ui.selectable_value(&mut appearance.gpu_backend, backend, backend.label());
					}
				})
				.response
				.on_hover_text("Applies after a restart");
			ui.end_row();

			ui.label("Living stage");
			changed |= ui
				.checkbox(&mut appearance.ambient_motion, "Let the background drift")
				.changed();
			ui.end_row();

			ui.label("");
			changed |= ui
				.checkbox(&mut appearance.audio_reactive, "Light the stage with the music")
				.changed();
			ui.end_row();

			ui.label("");
			changed |= ui
				.checkbox(&mut appearance.depth_grid, "Show the floor grid")
				.changed();
			ui.end_row();

			ui.label("Light when silent");
			changed |= ui
				.add(Slider::new(&mut appearance.idle_light, 0.0..=1.0))
				.changed();
			ui.end_row();

			ui.label("Background");
			ComboBox::from_id_salt("backdrop_style")
				.selected_text(appearance.backdrop.label())
				.show_ui(ui, |ui| {
					for style in BackdropStyle::ALL {
						changed |= ui
							.selectable_value(&mut appearance.backdrop, style, style.label())
							.changed();
					}
				});
			ui.end_row();

			ui.label("Frosted glass");
			changed |= ui.add(Slider::new(&mut appearance.frost, 0.0..=160.0)).changed();
			ui.end_row();

			ui.label("Glass refraction");
			changed |= ui
				.add(Slider::new(&mut appearance.refraction, 0.0..=60.0))
				.changed();
			ui.end_row();

			ui.label("Color fringe");
			changed |= ui
				.add(Slider::new(&mut appearance.dispersion, 0.0..=1.0))
				.changed();
			ui.end_row();

			ui.label("Edge depth");
			changed |= ui.add(Slider::new(&mut appearance.bevel, 1.0..=48.0)).changed();
			ui.end_row();

			ui.label("Highlights");
			changed |= ui.add(Slider::new(&mut appearance.specular, 0.0..=1.0)).changed();
			ui.end_row();

			ui.label("Glass darkness");
			changed |= ui
				.add(Slider::new(&mut appearance.glass_tint, 0.0..=1.0))
				.changed();
			ui.end_row();

			ui.label("Depth on pointer");
			changed |= ui
				.add(Slider::new(&mut appearance.parallax, 0.0..=120.0))
				.changed();
			ui.end_row();

			ui.label("Panel corners");
			changed |= ui
				.add(Slider::new(&mut appearance.panel_radius, 0.0..=40.0))
				.changed();
			ui.end_row();

			ui.label("Background frame rate");
			changed |= ui
				.add(Slider::new(&mut appearance.ambient_fps, 5..=120).suffix(" fps"))
				.changed();
			ui.end_row();
		});

	if changed {
		*request = Some(SettingsRequest::ApplyTheme);
	}
}

fn device_picker(ui: &mut Ui, id: &str, devices: &[String], selected: &mut Option<String>) {
	ComboBox::from_id_salt(id)
		.width(300.0)
		.selected_text(selected.as_deref().unwrap_or("System default"))
		.show_ui(ui, |ui| {
			ui.selectable_value(selected, None, "System default");

			for device in devices {
				ui.selectable_value(selected, Some(device.clone()), device);
			}
		});
}

fn rate_label(rate: Option<u32>) -> String {
	rate.map_or_else(|| "Device default".to_owned(), |rate| format!("{rate} Hz"))
}

fn buffer_label(frames: Option<u32>) -> String {
	frames.map_or_else(
		|| "Driver default".to_owned(),
		|frames| format!("{frames} frames"),
	)
}

fn theme_picker(ui: &mut Ui, current: ThemePreset, theme: &Theme) -> Option<ThemePreset> {
	let mut chosen = None;

	ui.horizontal_wrapped(|ui| {
		for preset in ThemePreset::ALL {
			let (rect, response) = ui.allocate_exact_size(THEME_CARD_SIZE, egui::Sense::click());
			let painter = ui.painter();
			let selected = preset == current;
			let swatches = preset
				.swatches()
				.map(|rgb| egui::Color32::from_rgb(rgb.red, rgb.green, rgb.blue));
			let radius = egui::CornerRadius::same(THEME_CARD_RADIUS);
			let border = if selected {
				egui::Stroke::new(2.0, theme.accent)
			} else if response.hovered() {
				egui::Stroke::new(1.0, egui::Color32::from_white_alpha(60))
			} else {
				egui::Stroke::new(1.0, egui::Color32::from_white_alpha(18))
			};
			let preview = egui::Rect::from_min_size(rect.min, vec2(rect.width(), THEME_PREVIEW_HEIGHT));

			painter.rect_filled(rect, radius, egui::Color32::from_white_alpha(6));
			painter.rect_filled(
				preview.shrink(THEME_CARD_INSET),
				egui::CornerRadius::same(THEME_CARD_RADIUS - THEME_CARD_INSET as u8),
				swatches[0],
			);

			for (index, color) in swatches[1..].iter().enumerate() {
				let center =
					preview.left_center() + vec2(THEME_SWATCH_START + index as f32 * THEME_SWATCH_STEP, 0.0);

				painter.circle_filled(center, THEME_SWATCH_RADIUS + 4.0, color.gamma_multiply(0.25));
				painter.circle_filled(center, THEME_SWATCH_RADIUS, *color);
			}

			painter.text(
				egui::pos2(rect.left() + THEME_CARD_INSET * 2.0, preview.bottom() + 6.0),
				egui::Align2::LEFT_TOP,
				preset.label(),
				egui::FontId::proportional(14.0),
				ui.visuals().strong_text_color(),
			);
			painter.rect_stroke(rect, radius, border, egui::StrokeKind::Inside);

			if response.on_hover_text(preset.description()).clicked() {
				chosen = Some(preset);
			}
		}
	});

	chosen
}
