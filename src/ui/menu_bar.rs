use eframe::egui::{Ui, containers::menu::MenuBar};

use super::{CenterTab, Studio, UiAction, Window};
use crate::engine::EngineCommand;

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, tab: CenterTab) {
	MenuBar::new().ui(ui, |ui| {
		ui.menu_button("File", |ui| {
			item(ui, studio, "New project", UiAction::NewProject);
			ui.separator();
			item(ui, studio, "Import audio to channel rack…", UiAction::ImportAudio);
			item(
				ui,
				studio,
				"Open audio in sound editor…",
				UiAction::OpenEditorFile,
			);
			item(ui, studio, "Save sound editor audio…", UiAction::SaveEditorFile);
			ui.separator();
			item(
				ui,
				studio,
				"Export pattern to WAV…",
				UiAction::ShowWindow(Window::Export),
			);
			ui.separator();
			item(ui, studio, "Save settings", UiAction::SaveSettings);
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
		});

		ui.menu_button("Options", |ui| {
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
				"Play pattern while recording",
			);
			ui.separator();
			item(
				ui,
				studio,
				"Audio devices…",
				UiAction::ShowWindow(Window::AudioDevices),
			);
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
