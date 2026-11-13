use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, Color32, ComboBox, CornerRadius, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::inspector::param_control;
use super::{Studio, UiAction};
use crate::config::EditorSettings;
use crate::effects::{EffectKind, ParamValues};
use crate::sound::{AudioClip, WaveformSummary, edit};

const MIN_WAVEFORM_HEIGHT: f32 = 160.0;
const ZOOM_STEP: f64 = 1.2;
const MIN_VISIBLE_FRAMES: f64 = 64.0;

#[derive(Debug)]
pub struct SoundEditor {
	clip: Arc<AudioClip>,
	name: String,
	summary: WaveformSummary,
	selection: Option<Range<usize>>,
	view_start: f64,
	view_frames: f64,
	drag_anchor: Option<usize>,
	undo: VecDeque<Arc<AudioClip>>,
	undo_levels: usize,
	summary_block_frames: usize,
	normalize_target_db: f32,
	gain_step_db: f32,
	effect: EffectKind,
	effect_values: ParamValues,
	recording_seconds: Option<f64>,
}

impl SoundEditor {
	pub fn new(settings: &EditorSettings, sample_rate: u32) -> Self {
		let clip = Arc::new(AudioClip::new(sample_rate));

		Self {
			summary: WaveformSummary::new(&clip, settings.summary_block_frames),
			clip,
			name: "Untitled".to_owned(),
			selection: None,
			view_start: 0.0,
			view_frames: 0.0,
			drag_anchor: None,
			undo: VecDeque::new(),
			undo_levels: settings.undo_levels,
			summary_block_frames: settings.summary_block_frames,
			normalize_target_db: settings.normalize_target_db,
			gain_step_db: settings.gain_step_db,
			effect: EffectKind::Filter,
			effect_values: EffectKind::Filter.default_values(),
			recording_seconds: None,
		}
	}

	pub fn load(&mut self, clip: Arc<AudioClip>, name: impl Into<String>) {
		self.clip = clip;
		self.name = name.into();
		self.selection = None;
		self.undo.clear();
		self.rebuild();
		self.zoom_to_fit();
	}

	pub fn clip(&self) -> &Arc<AudioClip> {
		&self.clip
	}

	pub fn name(&self) -> &str {
		&self.name
	}

	pub fn set_recording(&mut self, seconds: Option<f64>) {
		self.recording_seconds = seconds;
	}

	pub fn target_range(&self) -> Range<usize> {
		self.selection
			.clone()
			.filter(|range| !range.is_empty())
			.unwrap_or(0..self.clip.len())
	}

	pub fn apply(&mut self, operation: impl FnOnce(&mut AudioClip)) {
		if self.undo_levels > 0 {
			if self.undo.len() >= self.undo_levels {
				self.undo.pop_front();
			}

			self.undo.push_back(Arc::clone(&self.clip));
		}

		operation(Arc::make_mut(&mut self.clip));
		self.rebuild();
	}

	pub fn undo(&mut self) -> bool {
		match self.undo.pop_back() {
			Some(previous) => {
				self.clip = previous;
				self.rebuild();

				true
			}
			None => false,
		}
	}

	pub fn can_undo(&self) -> bool {
		!self.undo.is_empty()
	}

	fn rebuild(&mut self) {
		self.summary = WaveformSummary::new(&self.clip, self.summary_block_frames);
		self.selection = self
			.selection
			.take()
			.map(|range| self.clip.clamp_range(range))
			.filter(|range| !range.is_empty());

		let length = self.clip.len() as f64;
		if self.view_start + self.view_frames > length {
			self.zoom_to_fit();
		}
	}

	fn zoom_to_fit(&mut self) {
		self.view_start = 0.0;
		self.view_frames = (self.clip.len() as f64).max(MIN_VISIBLE_FRAMES);
	}

	pub fn show(&mut self, ui: &mut Ui, studio: &mut Studio<'_>, preview_frame: Option<u64>) {
		self.transport_row(ui, studio);
		self.edit_row(ui);
		self.effect_row(ui);
		self.info_row(ui);
		ui.separator();
		self.waveform(ui, studio, preview_frame);
	}

	fn transport_row(&mut self, ui: &mut Ui, studio: &mut Studio<'_>) {
		ui.horizontal_wrapped(|ui| {
			let recording = self.recording_seconds.is_some();
			let record_label = if recording { "Stop recording" } else { "Record" };

			if ui.button(record_label).clicked() {
				studio.actions.push(UiAction::ToggleRecording);
			}

			ui.separator();

			let range = self.target_range();
			if ui
				.add_enabled(!self.clip.is_empty(), egui::Button::new("Play"))
				.clicked()
			{
				studio.actions.push(UiAction::PreviewEditor {
					start: range.start,
					end: range.end,
				});
			}

			if ui.button("Stop").clicked() {
				studio.actions.push(UiAction::StopPreview);
			}

			ui.separator();

			if ui.button("Open…").clicked() {
				studio.actions.push(UiAction::OpenEditorFile);
			}

			if ui
				.add_enabled(!self.clip.is_empty(), egui::Button::new("Save…"))
				.clicked()
			{
				studio.actions.push(UiAction::SaveEditorFile);
			}

			if ui
				.add_enabled(self.can_undo(), egui::Button::new("Undo"))
				.clicked()
			{
				self.undo();
			}

			ui.separator();

			if ui
				.add_enabled(!self.clip.is_empty(), egui::Button::new("To channel rack"))
				.on_hover_text("Create a sampler channel that plays this sound")
				.clicked()
			{
				studio.actions.push(UiAction::SendEditorToRack);
			}
		});
	}

	fn edit_row(&mut self, ui: &mut Ui) {
		let enabled = !self.clip.is_empty();
		let range = self.target_range();
		let has_selection = self.selection.is_some();
		let normalize_db = self.normalize_target_db;
		let gain_db = self.gain_step_db;

		ui.add_enabled_ui(enabled, |ui| {
			ui.horizontal_wrapped(|ui| {
				if ui
					.add_enabled(has_selection, egui::Button::new("Trim"))
					.on_hover_text("Keep only the selection")
					.clicked()
				{
					let kept = range.clone();
					self.apply(|clip| *clip = edit::crop(clip, kept));
					self.selection = None;
					self.zoom_to_fit();
				}

				if ui
					.add_enabled(has_selection, egui::Button::new("Delete"))
					.clicked()
				{
					let removed = range.clone();
					self.apply(|clip| edit::delete(clip, removed));
					self.selection = None;
				}

				let mut operation = |label: &str, hint: &str, action: fn(&mut AudioClip, Range<usize>)| {
					if ui.button(label).on_hover_text(hint).clicked() {
						let target = range.clone();
						self.apply(|clip| action(clip, target));
					}
				};

				operation("Silence", "Replace with silence", edit::silence);
				operation("Reverse", "Play backwards", edit::reverse);
				operation("Fade in", "Fade in linearly", edit::fade_in);
				operation("Fade out", "Fade out linearly", edit::fade_out);
				operation("Invert", "Flip polarity", edit::invert);

				if ui
					.button("Normalize")
					.on_hover_text(format!("Peak to {normalize_db} dB"))
					.clicked()
				{
					let target = range.clone();
					self.apply(|clip| edit::normalize(clip, target, normalize_db));
				}

				if ui.button(format!("+{gain_db} dB")).clicked() {
					let target = range.clone();
					self.apply(|clip| edit::gain(clip, target, gain_db));
				}

				if ui.button(format!("-{gain_db} dB")).clicked() {
					let target = range.clone();
					self.apply(|clip| edit::gain(clip, target, -gain_db));
				}

				ui.separator();

				if ui.button("Select all").clicked() {
					self.selection = Some(0..self.clip.len());
				}

				if ui.button("Zoom to fit").clicked() {
					self.zoom_to_fit();
				}
			});
		});
	}

	fn effect_row(&mut self, ui: &mut Ui) {
		ui.add_enabled_ui(!self.clip.is_empty(), |ui| {
			ui.horizontal_wrapped(|ui| {
				ui.label("Effect");

				let previous = self.effect;
				ComboBox::from_id_salt("editor_effect")
					.selected_text(self.effect.label())
					.show_ui(ui, |ui| {
						for kind in EffectKind::ALL {
							ui.selectable_value(&mut self.effect, kind, kind.label());
						}
					});

				if previous != self.effect {
					self.effect_values = self.effect.default_values();
				}

				for (param, spec) in self.effect.params().iter().enumerate() {
					if let Some(value) =
						param_control(ui, spec, self.effect_values.get(param), ("editor", param))
					{
						self.effect_values.set(param, value);
					}
				}

				if ui
					.button("Apply")
					.on_hover_text("Process the selection with this effect")
					.clicked()
				{
					let (kind, values, target) = (self.effect, self.effect_values, self.target_range());
					self.apply(|clip| edit::apply_effect(clip, target, kind, &values));
				}
			});
		});
	}

	fn info_row(&self, ui: &mut Ui) {
		ui.horizontal(|ui| {
			ui.label(RichText::new(&self.name).strong());
			ui.label(format!(
				"{:.3} s · {} Hz · {} frames",
				self.clip.duration_seconds(),
				self.clip.sample_rate(),
				self.clip.len()
			));

			if let Some(selection) = &self.selection {
				let rate = f64::from(self.clip.sample_rate().max(1));
				ui.label(format!(
					"Selection {:.3}–{:.3} s",
					selection.start as f64 / rate,
					selection.end as f64 / rate
				));
			}

			if let Some(seconds) = self.recording_seconds {
				ui.label(
					RichText::new(format!("REC {seconds:.1} s")).color(Color32::from_rgb(0xE5, 0x39, 0x35)),
				);
			}
		});
	}

	fn waveform(&mut self, ui: &mut Ui, studio: &mut Studio<'_>, preview_frame: Option<u64>) {
		let height = ui.available_height().max(MIN_WAVEFORM_HEIGHT);
		let (rect, response) =
			ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
		let painter = ui.painter_at(rect);
		let theme = studio.theme;

		painter.rect_filled(rect, CornerRadius::same(4), ui.visuals().extreme_bg_color);

		if self.clip.is_empty() {
			painter.text(
				rect.center(),
				egui::Align2::CENTER_CENTER,
				"Press Record to capture the microphone, or open a WAV file",
				egui::FontId::proportional(14.0),
				ui.visuals().weak_text_color(),
			);

			return;
		}

		self.handle_zoom(ui, &response, rect);

		let frames_per_pixel = self.view_frames / f64::from(rect.width().max(1.0));
		let frame_at = |x: f32| -> usize {
			(self.view_start + f64::from(x - rect.left()) * frames_per_pixel)
				.clamp(0.0, self.clip.len() as f64) as usize
		};
		let x_of = |frame: f64| rect.left() + ((frame - self.view_start) / frames_per_pixel) as f32;

		if let Some(selection) = &self.selection {
			let selected = Rect::from_min_max(
				pos2(x_of(selection.start as f64).max(rect.left()), rect.top()),
				pos2(x_of(selection.end as f64).min(rect.right()), rect.bottom()),
			);
			painter.rect_filled(selected, CornerRadius::ZERO, theme.selection);
		}

		let center = rect.center().y;
		let half = rect.height() * 0.45;
		painter.line_segment(
			[pos2(rect.left(), center), pos2(rect.right(), center)],
			Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
		);

		let stroke = Stroke::new(1.0, theme.waveform);
		let columns = rect.width() as usize;

		for column in 0..columns {
			let x = rect.left() + column as f32;
			let start = frame_at(x);
			let end = frame_at(x + 1.0).max(start + 1);
			let (low, high) = self.summary.range(&self.clip, start..end);

			painter.line_segment(
				[
					pos2(x + 0.5, center - high.clamp(-1.0, 1.0) * half),
					pos2(x + 0.5, center - low.clamp(-1.0, 1.0) * half),
				],
				stroke,
			);
		}

		if let Some(frame) = preview_frame {
			let x = x_of(frame as f64);

			if rect.x_range().contains(x) {
				painter.line_segment(
					[pos2(x, rect.top()), pos2(x, rect.bottom())],
					Stroke::new(1.5, theme.playhead),
				);
			}
		}

		if response.drag_started()
			&& let Some(position) = response.interact_pointer_pos()
		{
			self.drag_anchor = Some(frame_at(position.x));
		}

		if response.dragged()
			&& let (Some(anchor), Some(position)) = (self.drag_anchor, response.interact_pointer_pos())
		{
			let current = frame_at(position.x);
			self.selection = Some(anchor.min(current)..anchor.max(current));
		}

		if response.drag_stopped() {
			self.drag_anchor = None;
		}

		if response.clicked() {
			self.selection = None;
		}
	}

	fn handle_zoom(&mut self, ui: &Ui, response: &egui::Response, rect: Rect) {
		if !response.hovered() {
			return;
		}

		let (scroll, pointer) = ui.input(|input| (input.smooth_scroll_delta, input.pointer.hover_pos()));
		let length = (self.clip.len() as f64).max(MIN_VISIBLE_FRAMES);

		if scroll.y != 0.0 {
			let anchor_ratio = pointer.map_or(0.5, |position| {
				f64::from((position.x - rect.left()) / rect.width())
			});
			let anchor_frame = self.view_start + self.view_frames * anchor_ratio;
			let factor = if scroll.y > 0.0 {
				1.0 / ZOOM_STEP
			} else {
				ZOOM_STEP
			};

			self.view_frames = (self.view_frames * factor).clamp(MIN_VISIBLE_FRAMES, length);
			self.view_start = anchor_frame - self.view_frames * anchor_ratio;
		}

		if scroll.x != 0.0 {
			self.view_start -= f64::from(scroll.x) * self.view_frames / f64::from(rect.width());
		}

		self.view_start = self.view_start.clamp(0.0, (length - self.view_frames).max(0.0));
	}
}
