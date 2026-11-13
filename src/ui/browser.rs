use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{CollapsingHeader, RichText, ScrollArea, Ui};

use super::{Studio, UiAction};
use crate::effects::EffectKind;
use crate::instruments::InstrumentKind;

const AUDIO_EXTENSIONS: [&str; 1] = ["wav"];
const MAX_DEPTH: usize = 3;
const MAX_FILES: usize = 2_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleFile {
	pub name: String,
	pub path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct Browser {
	files: Vec<SampleFile>,
	filter: String,
}

impl Browser {
	pub fn refresh(&mut self, folders: &[PathBuf]) {
		self.files.clear();

		for folder in folders {
			collect(folder, 0, &mut self.files);
		}

		self.files.sort_by_key(|file| file.name.to_lowercase());
	}

	pub fn files(&self) -> &[SampleFile] {
		&self.files
	}

	pub fn show(&mut self, ui: &mut Ui, studio: &mut Studio<'_>) {
		ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
			CollapsingHeader::new(RichText::new("Instruments").strong())
				.default_open(true)
				.show(ui, |ui| {
					for kind in InstrumentKind::ALL {
						if ui
							.selectable_label(false, format!("+ {}", kind.label()))
							.on_hover_text("Add to the channel rack")
							.clicked()
						{
							studio.project.add_channel(kind, studio.commands);
						}
					}
				});

			CollapsingHeader::new(RichText::new("Effects").strong())
				.default_open(true)
				.show(ui, |ui| {
					for kind in EffectKind::ALL {
						if ui
							.selectable_label(false, format!("+ {}", kind.label()))
							.on_hover_text("Add to the selected mixer track")
							.clicked()
						{
							let target = studio.project.mixer_target();
							studio.project.add_insert(target, kind, studio.commands);
						}
					}
				});

			CollapsingHeader::new(RichText::new("Samples").strong())
				.default_open(true)
				.show(ui, |ui| self.samples(ui, studio));
		});
	}

	fn samples(&mut self, ui: &mut Ui, studio: &mut Studio<'_>) {
		ui.horizontal(|ui| {
			ui.text_edit_singleline(&mut self.filter).on_hover_text("Filter");

			if ui
				.small_button("Rescan")
				.on_hover_text("Rescan sample folders")
				.clicked()
			{
				studio.actions.push(UiAction::RefreshBrowser);
			}
		});

		if self.files.is_empty() {
			ui.label(RichText::new("No WAV files in the sample folders").weak());

			for folder in &studio.settings.browser.sample_folders {
				ui.label(RichText::new(folder.display().to_string()).small().weak());
			}

			return;
		}

		let filter = self.filter.to_lowercase();

		for file in self
			.files
			.iter()
			.filter(|file| filter.is_empty() || file.name.to_lowercase().contains(&filter))
		{
			ui.horizontal(|ui| {
				if ui
					.selectable_label(false, &file.name)
					.on_hover_text(file.path.display().to_string())
					.clicked()
				{
					studio.actions.push(UiAction::LoadSampleFile(file.path.clone()));
				}

				if ui
					.small_button("Edit")
					.on_hover_text("Open in the sound editor")
					.clicked()
				{
					studio.actions.push(UiAction::EditFile(file.path.clone()));
				}
			});
		}
	}
}

fn collect(folder: &Path, depth: usize, files: &mut Vec<SampleFile>) {
	if depth > MAX_DEPTH || files.len() >= MAX_FILES {
		return;
	}

	let Ok(entries) = fs::read_dir(folder) else {
		return;
	};

	for entry in entries.flatten() {
		let path = entry.path();

		if path.is_dir() {
			collect(&path, depth + 1, files);
		} else if is_audio(&path) && files.len() < MAX_FILES {
			files.push(SampleFile {
				name: path
					.file_stem()
					.map(|stem| stem.to_string_lossy().into_owned())
					.unwrap_or_default(),
				path,
			});
		}
	}
}

pub fn is_audio(path: &Path) -> bool {
	path.extension()
		.and_then(|extension| extension.to_str())
		.is_some_and(|extension| {
			AUDIO_EXTENSIONS
				.iter()
				.any(|known| known.eq_ignore_ascii_case(extension))
		})
}
