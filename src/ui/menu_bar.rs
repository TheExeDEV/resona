use eframe::egui::{Button, Ui, containers::menu::MenuBar};

use super::{CenterTab, Studio, UiAction, Window};
use crate::config::ThemePreset;
use crate::engine::EngineCommand;

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, tab: CenterTab) {
	MenuBar::new().ui(ui, |ui| {
		ui.menu_button("File", |ui| {
			item(
				ui,
				studio,
				"New or open… (start screen)",
				UiAction::ShowStartScreen,
			);
			item(ui, studio, "Open project…", UiAction::OpenProject);

			let recent = studio.settings.project.recent.clone();
			ui.add_enabled_ui(!recent.is_empty(), |ui| {
				ui.menu_button("Open recent", |ui| {
					for path in recent {
						let label = path
							.file_stem()
							.map(|stem| stem.to_string_lossy().into_owned())
							.unwrap_or_default();

						if ui
							.button(label)
							.on_hover_text(path.display().to_string())
							.clicked()
						{
							studio.actions.push(UiAction::OpenRecent(path.clone()));
							ui.close();
						}
					}
				});
			});

			ui.separator();
			shortcut_item(ui, studio, "Save project", "Ctrl+S", UiAction::SaveProject);
			item(ui, studio, "Save project as…", UiAction::SaveProjectAs);
			ui.separator();
			item(ui, studio, "Import audio…", UiAction::ImportAudio);
			item(
				ui,
				studio,
				"Open audio in sound editor…",
				UiAction::OpenEditorFile,
			);
			item(ui, studio, "Export to WAV…", UiAction::ShowWindow(Window::Export));
			ui.separator();
			item(ui, studio, "Exit", UiAction::Quit);
		});

		ui.menu_button("View", |ui| {
			for candidate in CenterTab::ALL {
				if ui.radio(tab == candidate, candidate.label()).clicked() {
					studio.actions.push(UiAction::ShowTab(candidate));
					ui.close();
				}
			}

			ui.separator();

			let panels = &mut studio.settings.ui;
			ui.checkbox(&mut panels.show_browser, "Browser");
			ui.checkbox(&mut panels.show_inspector, "Inspector");
			ui.checkbox(&mut panels.show_mixer, "Mixer");
			ui.separator();

			ui.menu_button("Theme", |ui| {
				let current = studio.settings.appearance.preset;

				for preset in ThemePreset::ALL {
					if ui
						.radio(current == preset, preset.label())
						.on_hover_text(preset.description())
						.clicked()
					{
						studio.actions.push(UiAction::ApplyPreset(preset));
						ui.close();
					}
				}
			});
		});

		ui.menu_button("Options", |ui| {
			item(ui, studio, "Settings…", UiAction::ShowWindow(Window::Settings));
			ui.separator();

			if ui
				.checkbox(&mut studio.settings.metronome.enabled, "Metronome")
				.changed()
			{
				studio
					.commands
					.push(EngineCommand::SetMetronome(studio.settings.metronome.enabled));
			}

			ui.checkbox(
				&mut studio.settings.recording.play_while_recording,
				"Play project while recording",
			);
			ui.separator();
			item(ui, studio, "Save settings", UiAction::SaveSettings);
		});

		ui.menu_button("Help", |ui| {
			item(
				ui,
				studio,
				"Keyboard shortcuts",
				UiAction::ShowWindow(Window::Shortcuts),
			);
			item(ui, studio, "About Resona", UiAction::ShowWindow(Window::About));
		});
	});
}

fn item(ui: &mut Ui, studio: &mut Studio<'_>, label: &str, action: UiAction) {
	if ui.button(label).clicked() {
		studio.actions.push(action);
		ui.close();
	}
}

fn shortcut_item(ui: &mut Ui, studio: &mut Studio<'_>, label: &str, shortcut: &str, action: UiAction) {
	if ui.add(Button::new(label).shortcut_text(shortcut)).clicked() {
		studio.actions.push(action);
		ui.close();
	}
}
