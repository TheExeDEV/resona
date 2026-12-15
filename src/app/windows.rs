use eframe::egui::{self, ComboBox, DragValue, Grid, RichText};

use crate::config::{APP_NAME, Settings};
use crate::project::PlayMode;
use crate::sound::wav::WavFormat;
use crate::ui::surface::glass_window;
use crate::ui::{Theme, Window};

#[derive(Clone, Debug, Default)]
pub struct OpenWindows {
	pub shortcuts: bool,
	pub about: bool,
	pub export: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRequest {
	Export,
}

impl OpenWindows {
	pub fn open(&mut self, window: Window) {
		match window {
			Window::Shortcuts => self.shortcuts = true,
			Window::About => self.about = true,
			Window::Export => self.export = true,
			Window::Settings => {}
		}
	}

	pub fn show(
		&mut self,
		context: &egui::Context,
		settings: &mut Settings,
		theme: &Theme,
		mode: PlayMode,
	) -> Option<WindowRequest> {
		let mut request = None;

		let export = egui::Window::new("Export to WAV").resizable(false);

		glass_window(context, "Export to WAV", &mut self.export, theme, export, |ui| {
			let what = match mode {
				PlayMode::Pattern => "the current pattern (PAT mode)",
				PlayMode::Song => "the playlist arrangement (SONG mode)",
			};

			ui.label(format!("Renders {what}"));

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

			if ui.button("Export WAV...").clicked() {
				request = Some(WindowRequest::Export);
			}
		});

		let shortcuts = egui::Window::new("Keyboard shortcuts");

		glass_window(
			context,
			"Keyboard shortcuts",
			&mut self.shortcuts,
			theme,
			shortcuts,
			|ui| {
				Grid::new("shortcuts")
					.num_columns(2)
					.striped(true)
					.show(ui, |ui| {
						for (keys, action) in [
							(settings.keyboard.play_stop.as_str(), "Play / stop"),
							("Ctrl+S", "Save project"),
							(settings.keyboard.octave_down.as_str(), "Keyboard octave down"),
							(settings.keyboard.octave_up.as_str(), "Keyboard octave up"),
							("Z … M, Q … P", "Play notes on the selected channel"),
							("Playlist: click", "Paint the selected pattern or audio clip"),
							("Playlist: drag", "Move a clip, or resize it by its right edge"),
							("Playlist: right-click", "Delete a clip"),
							("Playlist: Ctrl + wheel", "Zoom"),
							("Playlist: click the ruler", "Jump to a bar"),
							("Editor: drag", "Select"),
							(
								"Editor: Delete, Ctrl+Z, Ctrl+Y, Ctrl+A",
								"Delete, undo, redo, select all",
							),
							("Editor: wheel / Shift + wheel", "Zoom / scroll"),
							("Double-click a channel", "Open it in the piano roll"),
							("Shift + drag a knob", "Fine adjustment"),
							("Double-click a knob", "Reset to default"),
						] {
							ui.label(RichText::new(keys).monospace());
							ui.label(action);
							ui.end_row();
						}
					});
			},
		);

		let about_title = format!("About {APP_NAME}");
		let about = egui::Window::new(&about_title).resizable(false);

		glass_window(context, &about_title, &mut self.about, theme, about, |ui| {
			ui.heading(APP_NAME);
			ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
			ui.label("A lightweight cross-platform digital audio workstation.");
			ui.label(RichText::new("Licensed under MIT OR Apache-2.0").weak());
		});

		request
	}
}
