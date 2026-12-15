use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{
	self, Align2, Button, CollapsingHeader, Color32, ComboBox, CornerRadius, FontId, Key, Modifiers, Rect,
	RichText, ScrollArea, Sense, Slider, Stroke, TextEdit, Ui, pos2, vec2,
};

use super::icons::{Icon, icon_button};
use super::inspector::param_control;
use super::motion::spring_from;
use super::surface::glass_card;
use super::widgets::{wide_button, wide_button_enabled};
use super::{Studio, Theme, UiAction, eq_graph};
use crate::config::EditorSettings;
use crate::dsp::units::gain_to_db;
use crate::effects::{EffectKind, ParamValues};
use crate::sound::{AudioClip, WaveformSummary, edit};

const TOOLS_WIDTH: f32 = 210.0;
const TOOL_BUTTON_HEIGHT: f32 = 24.0;
const TRANSPORT_BUTTON: egui::Vec2 = vec2(38.0, 30.0);
const RULER_HEIGHT: f32 = 20.0;
const LANE_GAP: f32 = 4.0;
const MIN_WAVEFORM_HEIGHT: f32 = 160.0;
const ZOOM_STEP: f64 = 1.25;
const MIN_VISIBLE_FRAMES: f64 = 64.0;
const RULER_TICK_SPACING: f32 = 90.0;
const RECORD_COLOR: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
const GAIN_RANGE: std::ops::RangeInclusive<f32> = -24.0..=24.0;
const ACTION_BAR_MARGIN: f32 = 14.0;
const ACTION_BAR_EDGE: f32 = 160.0;
const ACTION_BAR_RISE: f32 = 10.0;
const ACTION_BAR_OPS: [EditOp; 7] = [
	EditOp::Trim,
	EditOp::Silence,
	EditOp::FadeIn,
	EditOp::FadeOut,
	EditOp::Normalize,
	EditOp::Reverse,
	EditOp::Delete,
];
const TOAST_SECONDS: f32 = 1.4;
const TOAST_FADE: f32 = 0.18;
const TOAST_MARGIN: f32 = 18.0;
const TOAST_PADDING: egui::Vec2 = vec2(16.0, 8.0);
const LIVE_MARGIN: f32 = 14.0;
const LIVE_HEADER: f32 = 22.0;
const LIVE_PULSE_SPEED: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum EditOp {
	Trim,
	Delete,
	Silence,
	Normalize,
	Reverse,
	Invert,
	FadeIn,
	FadeOut,
	Gain(f32),
	Effect,
	Clear,
}

impl EditOp {
	const fn label(self) -> &'static str {
		match self {
			Self::Trim => "Trim to selection",
			Self::Delete => "Delete selection",
			Self::Silence => "Silence",
			Self::Normalize => "Normalize",
			Self::Reverse => "Reverse",
			Self::Invert => "Invert polarity",
			Self::FadeIn => "Fade in",
			Self::FadeOut => "Fade out",
			Self::Gain(_) => "Apply gain",
			Self::Effect => "Apply effect",
			Self::Clear => "Delete the whole sound",
		}
	}

	const fn done(self) -> &'static str {
		match self {
			Self::Trim => "Trimmed - Ctrl+Z to undo",
			Self::Delete => "Deleted - Ctrl+Z to undo",
			Self::Silence => "Silenced",
			Self::Normalize => "Normalized",
			Self::Reverse => "Reversed",
			Self::Invert => "Polarity inverted",
			Self::FadeIn => "Faded in",
			Self::FadeOut => "Faded out",
			Self::Gain(_) => "Gain applied",
			Self::Effect => "Effect applied",
			Self::Clear => "Sound deleted - Ctrl+Z to undo",
		}
	}

	const fn short_label(self) -> &'static str {
		match self {
			Self::Trim => "Trim",
			Self::Delete => "Delete",
			Self::Silence => "Silence",
			Self::Normalize => "Normalize",
			Self::Reverse => "Reverse",
			Self::Invert => "Invert",
			Self::FadeIn => "Fade in",
			Self::FadeOut => "Fade out",
			Self::Gain(_) => "Gain",
			Self::Effect => "Effect",
			Self::Clear => "Delete all",
		}
	}

	const fn needs_selection(self) -> bool {
		matches!(self, Self::Trim | Self::Delete)
	}
}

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
	redo: Vec<Arc<AudioClip>>,
	undo_levels: usize,
	summary_block_frames: usize,
	normalize_target_db: f32,
	gain_db: f32,
	effect: EffectKind,
	effect_values: ParamValues,
	recording_seconds: Option<f64>,
	live_peaks: Vec<f32>,
	toast: Option<Toast>,
}

#[derive(Clone, Debug)]
struct Toast {
	text: &'static str,
	shown_at: f64,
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
			redo: Vec::new(),
			undo_levels: settings.undo_levels,
			summary_block_frames: settings.summary_block_frames,
			normalize_target_db: settings.normalize_target_db,
			gain_db: settings.gain_step_db,
			effect: EffectKind::Filter,
			effect_values: EffectKind::Filter.default_values(),
			recording_seconds: None,
			live_peaks: Vec::new(),
			toast: None,
		}
	}

	pub fn load(&mut self, clip: Arc<AudioClip>, name: impl Into<String>) {
		self.clip = clip;
		self.name = name.into();
		self.selection = None;
		self.undo.clear();
		self.redo.clear();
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
		if seconds.is_some() && self.recording_seconds.is_none() {
			self.live_peaks.clear();
		}

		self.recording_seconds = seconds;
	}

	pub fn live_peaks_mut(&mut self) -> &mut Vec<f32> {
		&mut self.live_peaks
	}

	fn notify(&mut self, ui: &Ui, text: &'static str) {
		self.toast = Some(Toast {
			text,
			shown_at: ui.input(|input| input.time),
		});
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

		self.redo.clear();
		operation(Arc::make_mut(&mut self.clip));
		self.rebuild();
	}

	pub fn undo(&mut self) -> bool {
		match self.undo.pop_back() {
			Some(previous) => {
				self.redo.push(std::mem::replace(&mut self.clip, previous));
				self.rebuild();

				true
			}
			None => false,
		}
	}

	pub fn redo(&mut self) -> bool {
		match self.redo.pop() {
			Some(next) => {
				self.undo.push_back(std::mem::replace(&mut self.clip, next));
				self.rebuild();

				true
			}
			None => false,
		}
	}

	pub fn can_undo(&self) -> bool {
		!self.undo.is_empty()
	}

	pub fn can_redo(&self) -> bool {
		!self.redo.is_empty()
	}

	fn rebuild(&mut self) {
		self.summary = WaveformSummary::new(&self.clip, self.summary_block_frames);
		self.selection = self
			.selection
			.take()
			.map(|range| self.clip.clamp_range(range))
			.filter(|range| !range.is_empty());

		if self.view_start + self.view_frames > self.clip.len() as f64 || self.view_frames <= 0.0 {
			self.zoom_to_fit();
		}
	}

	fn zoom_to_fit(&mut self) {
		self.view_start = 0.0;
		self.view_frames = (self.clip.len() as f64).max(MIN_VISIBLE_FRAMES);
	}

	fn zoom(&mut self, factor: f64, anchor_ratio: f64) {
		let length = (self.clip.len() as f64).max(MIN_VISIBLE_FRAMES);
		let anchor = self.view_start + self.view_frames * anchor_ratio;

		self.view_frames = (self.view_frames * factor).clamp(MIN_VISIBLE_FRAMES, length);
		self.view_start =
			(anchor - self.view_frames * anchor_ratio).clamp(0.0, (length - self.view_frames).max(0.0));
	}

	fn run(&mut self, op: EditOp) {
		let range = self.target_range();

		match op {
			EditOp::Trim => {
				self.apply(|clip| *clip = edit::crop(clip, range));
				self.selection = None;
				self.zoom_to_fit();
			}
			EditOp::Delete => {
				self.apply(|clip| edit::delete(clip, range));
				self.selection = None;
			}
			EditOp::Silence => self.apply(|clip| edit::silence(clip, range)),
			EditOp::Normalize => {
				let target = self.normalize_target_db;
				self.apply(|clip| edit::normalize(clip, range, target));
			}
			EditOp::Reverse => self.apply(|clip| edit::reverse(clip, range)),
			EditOp::Invert => self.apply(|clip| edit::invert(clip, range)),
			EditOp::FadeIn => self.apply(|clip| edit::fade_in(clip, range)),
			EditOp::FadeOut => self.apply(|clip| edit::fade_out(clip, range)),
			EditOp::Gain(gain_db) => self.apply(|clip| edit::gain(clip, range, gain_db)),
			EditOp::Effect => {
				let (kind, values) = (self.effect, self.effect_values);
				self.apply(|clip| edit::apply_effect(clip, range, kind, &values));
			}
			EditOp::Clear => {
				self.apply(|clip| {
					let everything = 0..clip.len();
					edit::delete(clip, everything);
				});
				self.selection = None;
				self.zoom_to_fit();
			}
		}
	}

	fn can_run(&self, op: EditOp) -> bool {
		!self.clip.is_empty() && (!op.needs_selection() || self.selection.is_some())
	}

	pub fn show(&mut self, ui: &mut Ui, studio: &mut Studio<'_>, preview_frame: Option<u64>) {
		self.handle_shortcuts(ui);
		self.top_bar(ui, studio);
		ui.separator();

		ui.horizontal_top(|ui| {
			ui.vertical(|ui| {
				ui.set_width(TOOLS_WIDTH);
				ScrollArea::vertical()
					.id_salt("editor_tools")
					.auto_shrink([false, false])
					.show(ui, |ui| self.tools(ui, studio));
			});
			ui.separator();
			ui.vertical(|ui| self.waveform(ui, studio.theme, preview_frame));
		});
	}

	fn handle_shortcuts(&mut self, ui: &Ui) {
		if ui.ctx().egui_wants_keyboard_input() {
			return;
		}

		let (undo, redo, select_all, delete) = ui.input_mut(|input| {
			(
				input.consume_key(Modifiers::COMMAND, Key::Z),
				input.consume_key(Modifiers::COMMAND, Key::Y)
					|| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
				input.consume_key(Modifiers::COMMAND, Key::A),
				input.consume_key(Modifiers::NONE, Key::Delete),
			)
		});

		if undo && self.undo() {
			self.notify(ui, "Undone");
		}

		if redo && self.redo() {
			self.notify(ui, "Redone");
		}

		if select_all && !self.clip.is_empty() {
			self.selection = Some(0..self.clip.len());
			self.notify(ui, "Selected all");
		}

		if delete && self.can_run(EditOp::Delete) {
			self.run(EditOp::Delete);
			self.notify(ui, EditOp::Delete.done());
		}
	}

	fn top_bar(&mut self, ui: &mut Ui, studio: &mut Studio<'_>) {
		ui.horizontal(|ui| {
			let recording = self.recording_seconds.is_some();

			if icon_button(ui, Icon::Record, TRANSPORT_BUTTON, recording, RECORD_COLOR)
				.on_hover_text(if recording {
					"Stop recording"
				} else {
					"Record from the microphone"
				})
				.clicked()
			{
				studio.actions.push(UiAction::ToggleRecording);
			}

			let range = self.target_range();
			let playable = !self.clip.is_empty();

			if icon_button(ui, Icon::Play, TRANSPORT_BUTTON, false, studio.theme.accent)
				.on_hover_text("Play the selection, or the whole sound")
				.clicked()
				&& playable
			{
				studio.actions.push(UiAction::PreviewEditor {
					start: range.start,
					end: range.end,
				});
			}

			let deletes_selection = self.can_run(EditOp::Delete);
			let stop_hint = if deletes_selection {
				"Delete the selection (Ctrl+Z to undo)"
			} else {
				"Stop playback"
			};

			if icon_button(ui, Icon::Stop, TRANSPORT_BUTTON, false, ui.visuals().text_color())
				.on_hover_text(stop_hint)
				.clicked()
			{
				studio.actions.push(UiAction::StopPreview);

				if deletes_selection {
					self.run(EditOp::Delete);
					self.notify(ui, EditOp::Delete.done());
				}
			}

			let clearable = self.can_run(EditOp::Clear);

			if icon_button(ui, Icon::Trash, TRANSPORT_BUTTON, false, studio.theme.meter_high)
				.on_hover_text(EditOp::Clear.label())
				.clicked()
				&& clearable
			{
				studio.actions.push(UiAction::StopPreview);
				self.run(EditOp::Clear);
				self.notify(ui, EditOp::Clear.done());
			}

			ui.separator();
			self.time_display(ui, studio.theme);
			ui.separator();

			if ui.button("-").on_hover_text("Zoom out (mouse wheel)").clicked() {
				self.zoom(ZOOM_STEP, 0.5);
			}

			if ui.button("+").on_hover_text("Zoom in (mouse wheel)").clicked() {
				self.zoom(1.0 / ZOOM_STEP, 0.5);
			}

			if ui.button("Fit").on_hover_text("Show the whole sound").clicked() {
				self.zoom_to_fit();
			}

			ui.separator();

			if ui
				.add_enabled(self.can_undo(), Button::new("Undo"))
				.on_hover_text("Ctrl+Z")
				.clicked()
			{
				self.undo();
			}

			if ui
				.add_enabled(self.can_redo(), Button::new("Redo"))
				.on_hover_text("Ctrl+Y")
				.clicked()
			{
				self.redo();
			}

			ui.separator();

			if ui.button("Open…").clicked() {
				studio.actions.push(UiAction::OpenEditorFile);
			}

			if ui.add_enabled(playable, Button::new("Save…")).clicked() {
				studio.actions.push(UiAction::SaveEditorFile);
			}

			let send = Button::new(RichText::new("Send to project").strong())
				.fill(studio.theme.accent.gamma_multiply(0.6));

			if ui
				.add_enabled(playable, send)
				.on_hover_text("Create a sampler channel and an audio clip for the playlist")
				.clicked()
			{
				studio.actions.push(UiAction::SendEditorToRack);
			}
		});
	}

	fn time_display(&self, ui: &mut Ui, theme: &Theme) {
		let rate = f64::from(self.clip.sample_rate().max(1));
		let seconds = |frames: usize| frames as f64 / rate;

		ui.vertical(|ui| {
			ui.spacing_mut().item_spacing.y = 0.0;

			if let Some(seconds) = self.recording_seconds {
				ui.label(
					RichText::new(format!("REC {}", clock(seconds)))
						.monospace()
						.strong()
						.color(RECORD_COLOR),
				);
			} else {
				ui.label(
					RichText::new(clock(seconds(self.clip.len())))
						.monospace()
						.size(16.0)
						.color(theme.accent),
				);
			}

			let detail = match &self.selection {
				Some(range) => format!(
					"Selection {} - {} ({})",
					clock(seconds(range.start)),
					clock(seconds(range.end)),
					clock(seconds(range.len()))
				),
				None => format!("{} Hz · stereo · no selection", self.clip.sample_rate()),
			};

			ui.label(RichText::new(detail).monospace().small().weak());
		});
	}

	fn tools(&mut self, ui: &mut Ui, studio: &mut Studio<'_>) {
		let full = vec2(TOOLS_WIDTH - 12.0, TOOL_BUTTON_HEIGHT);

		ui.label(RichText::new("Sound").strong());
		ui.add(TextEdit::singleline(&mut self.name).desired_width(TOOLS_WIDTH - 12.0));

		if !self.clip.is_empty() {
			let peak = gain_to_db(self.clip.peak(0..self.clip.len()));
			ui.label(RichText::new(format!("Peak {peak:.1} dB")).small().weak());
		}

		ui.add_space(6.0);

		CollapsingHeader::new("Edit").default_open(true).show(ui, |ui| {
			for op in [EditOp::Trim, EditOp::Delete, EditOp::Silence] {
				self.tool_button(ui, op, full);
			}

			if wide_button(ui, full, "Select all")
				.on_hover_text("Ctrl+A")
				.clicked()
			{
				self.selection = (!self.clip.is_empty()).then_some(0..self.clip.len());
			}

			if wide_button(ui, full, "Clear selection").clicked() {
				self.selection = None;
			}
		});

		CollapsingHeader::new("Process")
			.default_open(true)
			.show(ui, |ui| {
				for op in [EditOp::Normalize, EditOp::Reverse, EditOp::Invert] {
					self.tool_button(ui, op, full);
				}

				ui.add(
					Slider::new(&mut self.gain_db, GAIN_RANGE)
						.suffix(" dB")
						.text("Gain"),
				);
				self.tool_button(ui, EditOp::Gain(self.gain_db), full);
			});

		CollapsingHeader::new("Fades").default_open(true).show(ui, |ui| {
			for op in [EditOp::FadeIn, EditOp::FadeOut] {
				self.tool_button(ui, op, full);
			}
		});

		CollapsingHeader::new("Effect").default_open(true).show(ui, |ui| {
			let previous = self.effect;

			ComboBox::from_id_salt("editor_effect")
				.width(TOOLS_WIDTH - 12.0)
				.selected_text(self.effect.label())
				.show_ui(ui, |ui| {
					for kind in EffectKind::ALL {
						ui.selectable_value(&mut self.effect, kind, kind.label());
					}
				});

			if previous != self.effect {
				self.effect_values = self.effect.default_values();
			}

			let sample_rate = self.clip.sample_rate() as f32;
			let graph_id = ui.scope_id().with("editor_eq");

			for (param, value) in eq_graph::show(
				ui,
				studio.theme,
				self.effect,
				&self.effect_values,
				sample_rate,
				graph_id,
				None,
			) {
				self.effect_values.set(param, value);
			}

			ui.horizontal_wrapped(|ui| {
				for (param, spec) in self.effect.params().iter().enumerate() {
					if let Some(value) =
						param_control(ui, spec, self.effect_values.get(param), ("editor", param))
					{
						self.effect_values.set(param, value);
					}
				}
			});

			self.tool_button(ui, EditOp::Effect, full);
		});

		let _ = studio;
	}

	fn tool_button(&mut self, ui: &mut Ui, op: EditOp, size: egui::Vec2) {
		let hint = if op.needs_selection() {
			"Needs a selection"
		} else {
			"Works on the selection, or the whole sound"
		};

		if wide_button_enabled(ui, self.can_run(op), size, op.label())
			.on_hover_text(hint)
			.clicked()
		{
			self.run(op);
		}
	}

	fn waveform(&mut self, ui: &mut Ui, theme: &Theme, preview_frame: Option<u64>) {
		let height = ui.available_height().max(MIN_WAVEFORM_HEIGHT);
		let (area, response) =
			ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
		let painter = ui.painter_at(area);

		painter.rect_filled(area, CornerRadius::same(4), ui.visuals().extreme_bg_color);

		if let Some(seconds) = self.recording_seconds {
			paint_live_recording(ui, &painter, area, &self.live_peaks, seconds, theme);
			ui.ctx().request_repaint();

			return;
		}

		if self.clip.is_empty() {
			let message = if self.recording_seconds.is_some() {
				"Recording… press the record button again to stop"
			} else {
				"Press the red record button to capture the microphone, or open a WAV file"
			};

			painter.text(
				area.center(),
				Align2::CENTER_CENTER,
				message,
				FontId::proportional(15.0),
				ui.visuals().weak_text_color(),
			);

			return;
		}

		self.handle_zoom(ui, &response, area);

		let ruler = Rect::from_min_max(area.min, pos2(area.right(), area.top() + RULER_HEIGHT));
		let lanes = Rect::from_min_max(pos2(area.left(), ruler.bottom()), area.max);
		let frames_per_pixel = self.view_frames / f64::from(area.width().max(1.0));
		let frame_at = |x: f32| -> usize {
			(self.view_start + f64::from(x - area.left()) * frames_per_pixel)
				.clamp(0.0, self.clip.len() as f64) as usize
		};
		let x_of = |frame: f64| area.left() + ((frame - self.view_start) / frames_per_pixel) as f32;

		self.paint_ruler(ui, &painter, ruler, frames_per_pixel);

		if let Some(selection) = &self.selection {
			let selected = Rect::from_min_max(
				pos2(x_of(selection.start as f64).max(area.left()), lanes.top()),
				pos2(x_of(selection.end as f64).min(area.right()), lanes.bottom()),
			);
			painter.rect_filled(selected, CornerRadius::ZERO, theme.selection);
		}

		let lane_height = (lanes.height() - LANE_GAP) / 2.0;
		let channels: [(&[f32], f32); 2] = [
			(self.clip.left(), lanes.top()),
			(self.clip.right(), lanes.top() + lane_height + LANE_GAP),
		];

		for (samples, top) in channels {
			let center = top + lane_height / 2.0;
			let half = lane_height * 0.46;

			painter.line_segment(
				[pos2(area.left(), center), pos2(area.right(), center)],
				Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
			);

			for column in 0..area.width() as usize {
				let x = area.left() + column as f32;
				let start = frame_at(x);
				let end = frame_at(x + 1.0).max(start + 1).min(samples.len());

				if start >= end {
					continue;
				}

				let (low, high) = if end - start > self.summary.block_frames() * 2 {
					self.summary.range(&self.clip, start..end)
				} else {
					samples[start..end]
						.iter()
						.fold((f32::MAX, f32::MIN), |(low, high), &sample| {
							(low.min(sample), high.max(sample))
						})
				};

				painter.line_segment(
					[
						pos2(x + 0.5, center - high.clamp(-1.0, 1.0) * half),
						pos2(x + 0.5, center - low.clamp(-1.0, 1.0) * half),
					],
					Stroke::new(1.0, theme.waveform),
				);
			}
		}

		if let Some(frame) = preview_frame {
			let x = x_of(frame as f64);

			if area.x_range().contains(x) {
				painter.line_segment(
					[pos2(x, area.top()), pos2(x, area.bottom())],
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

		if let Some(selection) = self.selection.clone()
			&& self.drag_anchor.is_none()
			&& selection.end > selection.start
		{
			let left = x_of(selection.start as f64).max(area.left());
			let right = x_of(selection.end as f64).min(area.right());
			let center = ((left + right) * 0.5)
				.min(area.right() - ACTION_BAR_EDGE)
				.max(area.left() + ACTION_BAR_EDGE);
			let anchor = pos2(center, lanes.bottom() - ACTION_BAR_MARGIN);

			if let Some(op) = self.action_bar(ui, theme, anchor, area) {
				self.run(op);
				self.notify(ui, op.done());
			}
		}

		self.paint_toast(ui, &painter, area, theme);

		response.context_menu(|ui| {
			for op in [
				EditOp::Trim,
				EditOp::Delete,
				EditOp::Silence,
				EditOp::Normalize,
				EditOp::Reverse,
				EditOp::FadeIn,
				EditOp::FadeOut,
				EditOp::Invert,
			] {
				if ui
					.add_enabled(self.can_run(op), Button::new(op.label()))
					.clicked()
				{
					self.run(op);
					self.notify(ui, op.done());
					ui.close();
				}
			}

			ui.separator();

			if ui.button("Select all").clicked() {
				self.selection = Some(0..self.clip.len());
				ui.close();
			}
		});
	}

	fn paint_ruler(&self, ui: &Ui, painter: &egui::Painter, ruler: Rect, frames_per_pixel: f64) {
		let rate = f64::from(self.clip.sample_rate().max(1));
		let seconds_per_pixel = frames_per_pixel / rate;
		let raw_interval = seconds_per_pixel * f64::from(RULER_TICK_SPACING);
		let interval = [
			0.001, 0.005, 0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0,
		]
		.into_iter()
		.find(|&interval| interval >= raw_interval)
		.unwrap_or(120.0);
		let start_seconds = self.view_start / rate;
		let end_seconds = (self.view_start + self.view_frames) / rate;
		let mut tick = (start_seconds / interval).ceil() * interval;

		painter.rect_filled(ruler, CornerRadius::ZERO, ui.visuals().window_fill);

		while tick <= end_seconds {
			let x = ruler.left() + ((tick * rate - self.view_start) / frames_per_pixel) as f32;

			painter.line_segment(
				[pos2(x, ruler.bottom() - 5.0), pos2(x, ruler.bottom())],
				Stroke::new(1.0, ui.visuals().text_color()),
			);
			painter.text(
				pos2(x + 3.0, ruler.center().y),
				Align2::LEFT_CENTER,
				clock(tick),
				FontId::monospace(10.0),
				ui.visuals().weak_text_color(),
			);

			tick += interval;
		}
	}

	fn handle_zoom(&mut self, ui: &Ui, response: &egui::Response, rect: Rect) {
		if !response.hovered() {
			return;
		}

		let (scroll, pointer, shift) = ui.input(|input| {
			(
				input.smooth_scroll_delta,
				input.pointer.hover_pos(),
				input.modifiers.shift,
			)
		});

		if scroll.y != 0.0 && !shift {
			let anchor_ratio = pointer.map_or(0.5, |position| {
				f64::from((position.x - rect.left()) / rect.width())
			});
			let factor = if scroll.y > 0.0 {
				1.0 / ZOOM_STEP
			} else {
				ZOOM_STEP
			};

			self.zoom(factor, anchor_ratio);
		}

		let pan = if shift { scroll.y + scroll.x } else { scroll.x };

		if pan != 0.0 {
			let length = (self.clip.len() as f64).max(MIN_VISIBLE_FRAMES);
			self.view_start = (self.view_start - f64::from(pan) * self.view_frames / f64::from(rect.width()))
				.clamp(0.0, (length - self.view_frames).max(0.0));
		}
	}
}

impl SoundEditor {
	fn action_bar(&self, ui: &Ui, theme: &Theme, anchor: egui::Pos2, bounds: Rect) -> Option<EditOp> {
		let context = ui.ctx();
		let id = ui.scope_id().with("selection_actions");
		let appear = spring_from(context, id.with("appear"), 0.0, 1.0, theme.glass.spring);
		let mut chosen = None;
		egui::Area::new(id)
			.order(egui::Order::Middle)
			.pivot(Align2::CENTER_BOTTOM)
			.constrain_to(bounds)
			.fixed_pos(anchor + vec2(0.0, (1.0 - appear) * ACTION_BAR_RISE))
			.show(context, |ui| {
				ui.multiply_opacity(appear.clamp(0.0, 1.0));

				glass_card(ui, theme, |ui| {
					ui.horizontal(|ui| {
						ui.spacing_mut().item_spacing.x = 4.0;

						for op in ACTION_BAR_OPS {
							let text = if op == EditOp::Delete {
								RichText::new(op.short_label()).color(theme.meter_high)
							} else {
								RichText::new(op.short_label())
							};

							if ui
								.add_enabled(self.can_run(op), Button::new(text).frame(false))
								.on_hover_text(op.label())
								.clicked()
							{
								chosen = Some(op);
							}
						}
					});
				});
			});

		chosen
	}

	fn paint_toast(&mut self, ui: &Ui, painter: &egui::Painter, area: Rect, theme: &Theme) {
		let Some(toast) = &self.toast else {
			return;
		};
		let age = (ui.input(|input| input.time) - toast.shown_at) as f32;

		if age > TOAST_SECONDS {
			self.toast = None;

			return;
		}

		let fade_in = (age / TOAST_FADE).min(1.0);
		let fade_out = ((TOAST_SECONDS - age) / TOAST_FADE).min(1.0);
		let opacity = fade_in.min(fade_out).clamp(0.0, 1.0);
		let font = FontId::proportional(13.5);
		let galley = painter.layout_no_wrap(toast.text.to_owned(), font, Color32::WHITE);
		let size = galley.size() + TOAST_PADDING * 2.0;
		let center = pos2(
			area.center().x,
			area.bottom() - TOAST_MARGIN - size.y * 0.5 + (1.0 - fade_in) * 8.0,
		);
		let rect = Rect::from_center_size(center, size);
		let fill = theme.window.gamma_multiply(0.95 * opacity);

		painter.rect_filled(
			rect.translate(vec2(0.0, 4.0)),
			CornerRadius::same(255),
			Color32::from_black_alpha((90.0 * opacity) as u8),
		);
		painter.rect_filled(rect, CornerRadius::same(255), fill);
		painter.rect_stroke(
			rect,
			CornerRadius::same(255),
			Stroke::new(1.0, Color32::from_white_alpha((30.0 * opacity) as u8)),
			egui::StrokeKind::Inside,
		);
		painter.galley(
			rect.min + TOAST_PADDING,
			galley,
			Color32::WHITE.gamma_multiply(opacity),
		);
		ui.ctx().request_repaint();
	}
}

fn paint_live_recording(
	ui: &Ui,
	painter: &egui::Painter,
	area: Rect,
	peaks: &[f32],
	seconds: f64,
	theme: &Theme,
) {
	let lane = area.shrink2(vec2(LIVE_MARGIN, LIVE_MARGIN + LIVE_HEADER));
	let center = lane.center().y;
	let half = lane.height() * 0.46;
	let columns = lane.width().max(1.0) as usize;
	let per_column = peaks.len().div_ceil(columns).max(1);
	let shown = peaks.len().div_ceil(per_column);
	let time = ui.input(|input| input.time) as f32;
	let pulse = 0.55 + 0.45 * (time * LIVE_PULSE_SPEED).sin();

	painter.line_segment(
		[pos2(lane.left(), center), pos2(lane.right(), center)],
		Stroke::new(1.0, Color32::from_white_alpha(14)),
	);

	for (column, group) in peaks.chunks(per_column).enumerate() {
		let peak = group.iter().copied().fold(0.0f32, f32::max).clamp(0.0, 1.0);
		let x = lane.left() + column as f32 + 0.5;
		let height = (peak * half).max(0.75);

		painter.line_segment(
			[pos2(x, center - height), pos2(x, center + height)],
			Stroke::new(1.0, theme.waveform),
		);
	}

	let cursor = lane.left() + shown as f32;

	painter.line_segment(
		[pos2(cursor, lane.top()), pos2(cursor, lane.bottom())],
		Stroke::new(1.5, RECORD_COLOR),
	);
	painter.circle_filled(pos2(cursor, lane.top()), 4.0, RECORD_COLOR);

	let dot = pos2(
		area.left() + LIVE_MARGIN + 6.0,
		area.top() + LIVE_MARGIN + LIVE_HEADER * 0.5,
	);

	painter.circle_filled(dot, 9.0, RECORD_COLOR.gamma_multiply(0.25 * pulse));
	painter.circle_filled(dot, 5.0, RECORD_COLOR.gamma_multiply(0.6 + 0.4 * pulse));
	painter.text(
		dot + vec2(14.0, 0.0),
		Align2::LEFT_CENTER,
		format!("Recording  {}", clock(seconds)),
		FontId::proportional(14.0),
		ui.visuals().strong_text_color(),
	);
	painter.text(
		pos2(area.right() - LIVE_MARGIN, dot.y),
		Align2::RIGHT_CENTER,
		"Press record again to stop",
		FontId::proportional(12.0),
		ui.visuals().weak_text_color(),
	);
}

fn clock(seconds: f64) -> String {
	let total_millis = (seconds.max(0.0) * 1000.0).round() as u64;

	format!(
		"{}:{:02}.{:03}",
		total_millis / 60_000,
		(total_millis / 1000) % 60,
		total_millis % 1000
	)
}
