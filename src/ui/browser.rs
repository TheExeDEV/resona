use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{self, CollapsingHeader, RichText, ScrollArea, Ui};

use super::{Studio, UiAction};
use crate::effects::EffectKind;
use crate::instruments::InstrumentKind;
use crate::plugins::{PluginFormat, PluginInfo, PluginRole, default_folders, scan_folders};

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
	plugins: Vec<PluginInfo>,
	plugin_problems: Vec<String>,
	plugins_scanned: bool,
}

impl Browser {
	pub fn refresh(&mut self, folders: &[PathBuf]) {
		self.files.clear();

		for folder in folders {
			collect(folder, 0, &mut self.files);
		}

		self.files.sort_by_key(|file| file.name.to_lowercase());
	}

	pub fn scan_plugins(&mut self, extra_folders: &[PathBuf]) {
		self.plugins.clear();
		self.plugin_problems.clear();

		for format in PluginFormat::ALL {
			let mut folders = default_folders(format);
			folders.extend(extra_folders.iter().cloned());

			let (found, problems) = scan_folders(format, &folders);
			self.plugins.extend(found);
			self.plugin_problems.extend(problems);
		}

		self.plugins
			.sort_by_key(|plugin| plugin.reference.name.to_lowercase());
		self.plugins_scanned = true;
	}

	pub fn plugins(&self) -> &[PluginInfo] {
		&self.plugins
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

			CollapsingHeader::new(RichText::new("Plugins").strong())
				.default_open(true)
				.show(ui, |ui| self.plugin_list(ui, studio));

			CollapsingHeader::new(RichText::new("Samples").strong())
				.default_open(true)
				.show(ui, |ui| self.samples(ui, studio));
		});
	}

	fn plugin_list(&self, ui: &mut Ui, studio: &mut Studio<'_>) {
		if !self.plugins_scanned {
			ui.label(RichText::new("Find the CLAP and VST3 plugins installed on this computer").weak());
			ui.label(
				RichText::new(format!(
					"Portable plugins can go in {}",
					crate::config::plugins_dir().display()
				))
				.small()
				.weak(),
			);

			if ui.button("Find plugins").clicked() {
				studio.actions.push(UiAction::ScanPlugins);
			}

			return;
		}

		ui.horizontal(|ui| {
			ui.label(RichText::new(format!("{} found", self.plugins.len())).weak());

			if ui.small_button("Rescan").clicked() {
				studio.actions.push(UiAction::ScanPlugins);
			}

			if !self.plugin_problems.is_empty() {
				ui.label(RichText::new(format!("{} skipped", self.plugin_problems.len())).weak())
					.on_hover_text(self.plugin_problems.join("\n"));
			}
		});

		for (title, roles) in [
			("Effects", &[PluginRole::Effect, PluginRole::Other][..]),
			("Instruments", &[PluginRole::Instrument][..]),
		] {
			let group: Vec<&PluginInfo> = self
				.plugins
				.iter()
				.filter(|plugin| roles.contains(&plugin.role))
				.collect();

			if group.is_empty() {
				continue;
			}

			ui.label(RichText::new(title).strong());

			for plugin in group {
				plugin_row(ui, studio, plugin);
			}
		}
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

fn plugin_row(ui: &mut Ui, studio: &mut Studio<'_>, plugin: &PluginInfo) {
	let reference = &plugin.reference;
	let usable = reference.format.is_hosted() && plugin.role != PluginRole::Instrument;
	let label = format!("+ {}", reference.name);
	let detail = if plugin.vendor.is_empty() {
		reference.format.label().to_owned()
	} else {
		format!("{}, {}", plugin.vendor, reference.format.label())
	};
	let hint = if !reference.format.is_hosted() {
		format!("{detail}\nVST3 loading arrives in the next update")
	} else if plugin.role == PluginRole::Instrument {
		format!("{detail}\nInstrument plugins arrive in the next update")
	} else {
		format!("{detail}\nAdd to the selected mixer track")
	};
	let response = ui
		.add_enabled(usable, egui::Button::selectable(false, label))
		.on_hover_text(&hint)
		.on_disabled_hover_text(&hint);

	if response.clicked() {
		studio.actions.push(UiAction::AddPlugin(reference.clone()));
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
