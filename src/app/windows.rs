use eframe::egui::{self, ComboBox, DragValue, Grid, RichText};

use crate::config::{APP_NAME, Settings};
use crate::sound::wav::WavFormat;
use crate::ui::Window;

#[derive(Clone, Debug, Default)]
pub struct OpenWindows {
	pub audio_devices: bool,
	pub shortcuts: bool,
	pub about: bool,
	pub export: bool,
	pub output_devices: Vec<String>,
	pub input_devices: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRequest {
	Export,
}

impl OpenWindows {
	pub fn open(&mut self, window: Window) {
		match window {
			Window::AudioDevices => {
				self.output_devices = crate::audio::output_device_names();
				self.input_devices = crate::audio::input_device_names();
				self.audio_devices = true;
			}
			Window::Shortcuts => self.shortcuts = true,
			Window::About => self.about = true,
			Window::Export => self.export = true,
		}
	}

	pub fn show(&mut self, context: &egui::Context, settings: &mut Settings) -> Option<WindowRequest> {
		let mut request = None;

		egui::Window::new("Export pattern")
			.open(&mut self.export)
			.collapsible(false)
			.resizable(false)
			.show(context, |ui| {
				Grid::new("export").num_columns(2).show(ui, |ui| {
					ui.label("Loops");
					ui.add(DragValue::new(&mut settings.export.loops).range(1..=1000));
					ui.end_row();

					ui.label("Tail");
					ui.add(
						DragValue::new(&mut settings.export.tail_seconds)
							.range(0.0..=30.0)
							.suffix(" s"),
					);
					ui.end_row();

					ui.label("Format");
					ComboBox::from_id_salt("export_format")
						.selected_text(settings.export.format.label())
						.show_ui(ui, |ui| {
							for format in WavFormat::ALL {
								ui.selectable_value(&mut settings.export.format, format, format.label());
							}
						});
					ui.end_row();
				});

				if ui.button("Export WAV…").clicked() {
					request = Some(WindowRequest::Export);
				}
			});

		egui::Window::new("Audio devices")
			.open(&mut self.audio_devices)
			.collapsible(false)
			.show(context, |ui| {
				ui.label(RichText::new("Output changes apply after a restart").weak());
				device_picker(
					ui,
					"Output",
					&self.output_devices,
					&mut settings.audio.output_device,
				);
				device_picker(
					ui,
					"Input",
					&self.input_devices,
					&mut settings.recording.input_device,
				);

				ui.horizontal(|ui| {
					ui.label("Buffer");
					let mut frames = settings.audio.buffer_frames.unwrap_or(0);

					if ui
						.add(DragValue::new(&mut frames).range(0..=8192).suffix(" frames"))
						.on_hover_text("0 lets the driver decide")
						.changed()
					{
						settings.audio.buffer_frames = (frames > 0).then_some(frames);
					}
				});
			});

		egui::Window::new("Keyboard shortcuts")
			.open(&mut self.shortcuts)
			.collapsible(false)
			.show(context, |ui| {
				Grid::new("shortcuts")
					.num_columns(2)
					.striped(true)
					.show(ui, |ui| {
						for (keys, action) in [
							(settings.keyboard.play_stop.as_str(), "Play / stop"),
							(settings.keyboard.octave_down.as_str(), "Keyboard octave down"),
							(settings.keyboard.octave_up.as_str(), "Keyboard octave up"),
							("Z … M, Q … P", "Play notes on the selected channel"),
							("Double-click a channel", "Open it in the piano roll"),
							("Mouse wheel", "Zoom the sound editor"),
							("Shift + drag a knob", "Fine adjustment"),
							("Double-click a knob", "Reset to default"),
						] {
							ui.label(RichText::new(keys).monospace());
							ui.label(action);
							ui.end_row();
						}
					});
			});

		egui::Window::new(format!("About {APP_NAME}"))
			.open(&mut self.about)
			.collapsible(false)
			.resizable(false)
			.show(context, |ui| {
				ui.heading(APP_NAME);
				ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
				ui.label("A lightweight cross-platform digital audio workstation.");
				ui.label(RichText::new("Licensed under MIT OR Apache-2.0").weak());
			});

		request
	}
}

fn device_picker(ui: &mut egui::Ui, label: &str, devices: &[String], selected: &mut Option<String>) {
	ui.horizontal(|ui| {
		ui.label(label);

		ComboBox::from_id_salt(label)
			.selected_text(selected.as_deref().unwrap_or("System default"))
			.width(260.0)
			.show_ui(ui, |ui| {
				ui.selectable_value(selected, None, "System default");

				for device in devices {
					ui.selectable_value(selected, Some(device.clone()), device);
				}
			});
	});
}
