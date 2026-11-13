use eframe::egui::{
	self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
	StrokeKind, Ui, pos2, vec2,
};

use super::{CenterTab, Studio, Theme, UiAction};
use crate::engine::{EngineCommand, frames_per_beat};
use crate::project::{ClipSource, PlayMode, PlaylistClip, Project};

const PICKER_WIDTH: f32 = 170.0;
const HEADER_WIDTH: f32 = 150.0;
const RULER_HEIGHT: f32 = 24.0;
const CLIP_TITLE_HEIGHT: f32 = 14.0;
const RESIZE_HANDLE: f32 = 7.0;
const MIN_STEP_WIDTH: f32 = 1.5;
const MAX_STEP_WIDTH: f32 = 48.0;
const ZOOM_FACTOR: f32 = 1.15;
const SCROLL_SPEED: f32 = 1.0;
const LABEL_FONT: f32 = 11.0;
const PREVIEW_SAMPLES_PER_COLUMN: usize = 48;
const AUDIO_PALETTE_OFFSET: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
	#[default]
	Beat,
	Bar,
	Step,
}

impl Snap {
	const ALL: [Self; 3] = [Self::Bar, Self::Beat, Self::Step];

	const fn label(self) -> &'static str {
		match self {
			Self::Bar => "Bar",
			Self::Beat => "Beat",
			Self::Step => "Step",
		}
	}

	fn steps(self, project: &Project) -> u32 {
		match self {
			Self::Bar => project.steps_per_bar(),
			Self::Beat => project.steps_per_beat(),
			Self::Step => 1,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
	Move { clip: usize, grab_steps: f32 },
	Resize { clip: usize },
	Seek,
}

#[derive(Clone, Debug)]
pub struct PlaylistState {
	step_width: f32,
	track_height: f32,
	scroll: egui::Vec2,
	snap: Snap,
	brush: Option<ClipSource>,
	drag: Option<Drag>,
}

impl PlaylistState {
	pub fn new(step_width: f32, track_height: f32) -> Self {
		Self {
			step_width: step_width.clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH),
			track_height: track_height.max(20.0),
			scroll: egui::Vec2::ZERO,
			snap: Snap::default(),
			brush: Some(ClipSource::Pattern(0)),
			drag: None,
		}
	}

	pub fn set_brush(&mut self, source: ClipSource) {
		self.brush = Some(source);
	}
}

struct Geometry {
	area: Rect,
	grid: Rect,
	step_width: f32,
	track_height: f32,
	scroll: egui::Vec2,
}

impl Geometry {
	fn x_of(&self, step: f32) -> f32 {
		self.grid.left() + step * self.step_width - self.scroll.x
	}

	fn y_of(&self, track: usize) -> f32 {
		self.grid.top() + track as f32 * self.track_height - self.scroll.y
	}

	fn step_at(&self, x: f32) -> f32 {
		((x - self.grid.left() + self.scroll.x) / self.step_width).max(0.0)
	}

	fn track_at(&self, y: f32) -> usize {
		((y - self.grid.top() + self.scroll.y) / self.track_height).max(0.0) as usize
	}

	fn clip_rect(&self, clip: &PlaylistClip) -> Rect {
		Rect::from_min_max(
			pos2(self.x_of(clip.start as f32), self.y_of(clip.track) + 1.0),
			pos2(
				self.x_of(clip.end() as f32),
				self.y_of(clip.track) + self.track_height - 1.0,
			),
		)
	}
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	header(ui, studio, state);
	ui.separator();

	ui.horizontal_top(|ui| {
		ui.vertical(|ui| {
			ui.set_width(PICKER_WIDTH);
			picker(ui, studio, state);
		});
		ui.separator();
		arrangement(ui, studio, state);
	});
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	ui.horizontal(|ui| {
		ui.heading("Playlist");
		ui.label(RichText::new("Arrangement").weak());
		ui.separator();
		ui.label("Snap");

		for snap in Snap::ALL {
			ui.selectable_value(&mut state.snap, snap, snap.label());
		}

		ui.separator();

		if ui.button("-").on_hover_text("Zoom out").clicked() {
			state.step_width = (state.step_width / ZOOM_FACTOR).max(MIN_STEP_WIDTH);
		}

		if ui.button("+").on_hover_text("Zoom in").clicked() {
			state.step_width = (state.step_width * ZOOM_FACTOR).min(MAX_STEP_WIDTH);
		}

		ui.separator();

		if studio.project.mode() != PlayMode::Song
			&& ui
				.button("Switch to SONG")
				.on_hover_text("Play the arrangement instead of the pattern")
				.clicked()
		{
			studio.project.set_mode(PlayMode::Song, studio.commands);
		}

		ui.label(
			RichText::new(
				"Click to paint · drag to move · drag the right edge to resize · right-click to delete",
			)
			.weak(),
		);
	});
}

fn picker(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	ScrollArea::vertical()
		.id_salt("playlist_picker")
		.auto_shrink([false, false])
		.show(ui, |ui| {
			ui.label(RichText::new("Patterns").strong());

			for (index, pattern) in studio.project.patterns().iter().enumerate() {
				let source = ClipSource::Pattern(index);
				let color = studio.theme.palette_color(pattern.color);

				if swatch_row(ui, &pattern.name, color, state.brush == Some(source)).clicked() {
					state.brush = Some(source);
					studio.actions.push(UiAction::SelectPattern(index));
				}
			}

			if ui.small_button("+ New pattern").clicked() {
				let index = studio.project.add_pattern(studio.commands);
				state.brush = Some(ClipSource::Pattern(index));
			}

			ui.add_space(8.0);
			ui.label(RichText::new("Audio clips").strong());

			let audio: Vec<(usize, String)> = studio
				.project
				.audio_sources()
				.map(|channel| (channel.slot, channel.name.clone()))
				.collect();

			if audio.is_empty() {
				ui.label(
					RichText::new("Record or import a sound to place it here")
						.weak()
						.small(),
				);
			}

			for (slot, name) in audio {
				let source = ClipSource::Audio(slot);
				let color = studio.theme.palette_color(slot + AUDIO_PALETTE_OFFSET);

				if swatch_row(ui, &name, color, state.brush == Some(source)).clicked() {
					state.brush = Some(source);
				}
			}
		});
}

fn swatch_row(ui: &mut Ui, label: &str, color: Color32, selected: bool) -> egui::Response {
	ui.horizontal(|ui| {
		let (rect, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
		ui.painter().rect_filled(rect, CornerRadius::same(2), color);
		ui.selectable_label(selected, label)
	})
	.inner
}

fn source_color(theme: &Theme, project: &Project, source: ClipSource) -> Color32 {
	match source {
		ClipSource::Pattern(index) => theme.palette_color(
			project
				.patterns()
				.get(index)
				.map_or(index, |pattern| pattern.color),
		),
		ClipSource::Audio(slot) => theme.palette_color(slot + AUDIO_PALETTE_OFFSET),
	}
}

fn arrangement(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	let size = ui.available_size();
	let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
	let geometry = Geometry {
		area,
		grid: Rect::from_min_max(
			pos2(area.left() + HEADER_WIDTH, area.top() + RULER_HEIGHT),
			area.max,
		),
		step_width: state.step_width,
		track_height: state.track_height,
		scroll: state.scroll,
	};

	handle_scroll(ui, &response, state, &geometry, studio.project);

	let geometry = Geometry {
		scroll: state.scroll,
		step_width: state.step_width,
		..geometry
	};
	let painter = ui.painter_at(area);

	painter.rect_filled(area, CornerRadius::ZERO, ui.visuals().extreme_bg_color);
	paint_grid(ui, &painter, &geometry, studio.project);
	paint_clips(ui, &painter, &geometry, studio);
	paint_playhead(&painter, &geometry, studio);
	paint_ruler(ui, &painter, &geometry, studio.project);
	paint_headers(ui, &painter, &geometry, studio);

	handle_pointer(ui, &response, &geometry, studio, state);
}

fn handle_scroll(
	ui: &Ui,
	response: &egui::Response,
	state: &mut PlaylistState,
	geometry: &Geometry,
	project: &Project,
) {
	if !response.hovered() {
		return;
	}

	let (delta, zoom, horizontal) = ui.input(|input| {
		(
			input.smooth_scroll_delta,
			input.modifiers.command,
			input.modifiers.shift,
		)
	});

	if zoom && delta.y != 0.0 {
		let pointer_step = ui
			.input(|input| input.pointer.hover_pos())
			.map(|position| geometry.step_at(position.x))
			.unwrap_or(0.0);
		let factor = if delta.y > 0.0 {
			ZOOM_FACTOR
		} else {
			1.0 / ZOOM_FACTOR
		};
		let old_x = pointer_step * state.step_width - state.scroll.x;

		state.step_width = (state.step_width * factor).clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH);
		state.scroll.x = pointer_step * state.step_width - old_x;
	} else if horizontal {
		state.scroll.x -= (delta.y + delta.x) * SCROLL_SPEED;
	} else {
		state.scroll.x -= delta.x * SCROLL_SPEED;
		state.scroll.y -= delta.y * SCROLL_SPEED;
	}

	let content_height = project.playlist().tracks.len() as f32 * state.track_height;
	let max_y = (content_height - geometry.grid.height()).max(0.0);

	state.scroll.x = state.scroll.x.max(0.0);
	state.scroll.y = state.scroll.y.clamp(0.0, max_y);
}

fn paint_grid(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, project: &Project) {
	let grid = geometry.grid;
	let steps_per_bar = project.steps_per_bar().max(1);
	let steps_per_beat = project.steps_per_beat().max(1);
	let first = geometry.step_at(grid.left()).floor() as u32;
	let last = geometry.step_at(grid.right()).ceil() as u32 + 1;
	let tracks = project.playlist().tracks.len();

	for track in 0..tracks {
		let top = geometry.y_of(track);

		if top > grid.bottom() || top + geometry.track_height < grid.top() {
			continue;
		}

		let row = Rect::from_min_max(
			pos2(grid.left(), top),
			pos2(grid.right(), top + geometry.track_height),
		);
		let fill = if track % 2 == 0 {
			ui.visuals().faint_bg_color
		} else {
			ui.visuals().extreme_bg_color
		};

		painter.rect_filled(row.intersect(grid), CornerRadius::ZERO, fill);
		painter.line_segment(
			[pos2(grid.left(), row.bottom()), pos2(grid.right(), row.bottom())],
			Stroke::new(1.0, Color32::from_black_alpha(90)),
		);
	}

	for step in first..last {
		let (alpha, every) = if step % steps_per_bar == 0 {
			(70, true)
		} else if step % steps_per_beat == 0 {
			(28, geometry.step_width * steps_per_beat as f32 > 6.0)
		} else {
			(12, geometry.step_width > 8.0)
		};

		if !every {
			continue;
		}

		let x = geometry.x_of(step as f32);
		painter.line_segment(
			[pos2(x, grid.top()), pos2(x, grid.bottom())],
			Stroke::new(1.0, Color32::from_white_alpha(alpha)),
		);
	}
}

fn paint_clips(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, studio: &Studio<'_>) {
	let project = &*studio.project;
	let grid_painter = painter.with_clip_rect(geometry.grid);

	for clip in &project.playlist().clips {
		let rect = geometry.clip_rect(clip);

		if !rect.intersects(geometry.grid) {
			continue;
		}

		let color = source_color(studio.theme, project, clip.source);
		let muted = project.playlist().is_track_muted(clip.track);
		let body = if muted {
			color.gamma_multiply(0.35)
		} else {
			color.gamma_multiply(0.55)
		};
		let title = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + CLIP_TITLE_HEIGHT));

		grid_painter.rect_filled(rect, CornerRadius::same(3), body);
		grid_painter.rect_filled(
			title,
			CornerRadius {
				nw: 3,
				ne: 3,
				sw: 0,
				se: 0,
			},
			color,
		);
		grid_painter.rect_stroke(
			rect,
			CornerRadius::same(3),
			Stroke::new(1.0, color),
			StrokeKind::Inside,
		);
		grid_painter.text(
			title.left_center() + vec2(4.0, 0.0),
			Align2::LEFT_CENTER,
			project.source_name(clip.source),
			FontId::proportional(LABEL_FONT),
			Color32::WHITE,
		);

		let content = Rect::from_min_max(
			pos2(rect.left() + 2.0, title.bottom() + 2.0),
			pos2(rect.right() - 2.0, rect.bottom() - 3.0),
		);
		let preview = Color32::from_white_alpha(if muted { 60 } else { 190 });

		match clip.source {
			ClipSource::Pattern(index) => {
				paint_pattern_preview(&grid_painter, geometry, project, index, clip, content, preview)
			}
			ClipSource::Audio(slot) => paint_audio_preview(&grid_painter, project, slot, content, preview),
		}
	}

	let _ = ui;
}

fn paint_pattern_preview(
	painter: &egui::Painter,
	geometry: &Geometry,
	project: &Project,
	index: usize,
	clip: &PlaylistClip,
	content: Rect,
	color: Color32,
) {
	let Some(pattern) = project.patterns().get(index) else {
		return;
	};

	let notes: Vec<_> = pattern.notes.values().flatten().collect();
	let (low, high) = notes.iter().fold((u8::MAX, u8::MIN), |(low, high), note| {
		(low.min(note.key), high.max(note.key))
	});
	let range = f32::from(high.saturating_sub(low).max(1));
	let mut offset = 0;

	while offset < clip.length {
		for note in &notes {
			let start = offset + note.start;

			if start >= clip.length || note.start >= pattern.steps {
				continue;
			}

			let length = note.length.max(1).min(clip.length - start);
			let y = if high > low {
				content.bottom() - (f32::from(note.key - low) / range) * content.height()
			} else {
				content.center().y
			};
			let left = geometry.x_of((clip.start + start) as f32);
			let right = geometry.x_of((clip.start + start + length) as f32) - 1.0;

			painter.line_segment(
				[pos2(left, y), pos2(right.max(left + 1.0), y)],
				Stroke::new(2.0, color),
			);
		}

		offset += pattern.steps.max(1);
	}
}

fn paint_audio_preview(
	painter: &egui::Painter,
	project: &Project,
	slot: usize,
	content: Rect,
	color: Color32,
) {
	let Some(clip) = project
		.index_of_slot(slot)
		.and_then(|index| project.channel(index))
		.and_then(|channel| channel.sample.as_ref())
	else {
		return;
	};

	if clip.is_empty() || content.width() < 1.0 {
		return;
	}

	let center = content.center().y;
	let half = content.height() / 2.0;
	let columns = content.width() as usize;
	let frames_per_column = (clip.len() as f32 / columns as f32).max(1.0);

	for column in 0..columns {
		let start = (column as f32 * frames_per_column) as usize;
		let end = (((column + 1) as f32 * frames_per_column) as usize).min(clip.len());
		let stride = ((end - start.min(end)) / PREVIEW_SAMPLES_PER_COLUMN).max(1);
		let peak = (start..end)
			.step_by(stride)
			.map(|frame| {
				let (left, right) = clip.frame(frame);
				left.abs().max(right.abs())
			})
			.fold(0.0f32, f32::max)
			.min(1.0);
		let x = content.left() + column as f32 + 0.5;

		painter.line_segment(
			[pos2(x, center - peak * half), pos2(x, center + peak * half)],
			Stroke::new(1.0, color),
		);
	}
}

fn song_step(studio: &Studio<'_>) -> Option<f32> {
	if studio.project.mode() != PlayMode::Song || studio.status.sample_rate <= 0.0 {
		return None;
	}

	let step_frames = step_frames(studio);
	let song_steps = studio.project.loop_steps() as f32;
	let step = (studio.status.playhead_frames as f64 / step_frames) as f32;

	Some(if song_steps > 0.0 { step % song_steps } else { step })
}

fn step_frames(studio: &Studio<'_>) -> f64 {
	frames_per_beat(studio.status.sample_rate, studio.project.tempo_bpm())
		/ f64::from(studio.project.steps_per_beat())
}

fn paint_playhead(painter: &egui::Painter, geometry: &Geometry, studio: &Studio<'_>) {
	let Some(step) = song_step(studio) else {
		return;
	};

	let x = geometry.x_of(step);

	if x < geometry.grid.left() || x > geometry.grid.right() {
		return;
	}

	let color = studio.theme.song_playhead;

	painter.line_segment(
		[pos2(x, geometry.area.top()), pos2(x, geometry.area.bottom())],
		Stroke::new(2.0, color),
	);
	painter.add(egui::Shape::convex_polygon(
		vec![
			pos2(x - 6.0, geometry.area.top() + 4.0),
			pos2(x + 6.0, geometry.area.top() + 4.0),
			pos2(x, geometry.area.top() + 14.0),
		],
		color,
		Stroke::NONE,
	));
}

fn paint_ruler(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, project: &Project) {
	let ruler = Rect::from_min_max(
		pos2(geometry.grid.left(), geometry.area.top()),
		pos2(geometry.area.right(), geometry.grid.top()),
	);
	let steps_per_bar = project.steps_per_bar().max(1);
	let bar_width = geometry.step_width * steps_per_bar as f32;
	let label_every = (40.0 / bar_width).ceil().max(1.0) as u32;
	let first_bar = (geometry.step_at(ruler.left()) / steps_per_bar as f32).floor() as u32;
	let last_bar = (geometry.step_at(ruler.right()) / steps_per_bar as f32).ceil() as u32 + 1;
	let ruler_painter = painter.with_clip_rect(ruler);

	ruler_painter.rect_filled(ruler, CornerRadius::ZERO, ui.visuals().window_fill);

	for bar in first_bar..last_bar {
		let x = geometry.x_of((bar * steps_per_bar) as f32);

		ruler_painter.line_segment(
			[pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())],
			Stroke::new(1.0, ui.visuals().text_color()),
		);

		if bar % label_every == 0 {
			ruler_painter.text(
				pos2(x + 3.0, ruler.center().y),
				Align2::LEFT_CENTER,
				(bar + 1).to_string(),
				FontId::monospace(LABEL_FONT),
				ui.visuals().text_color(),
			);
		}
	}
}

fn paint_headers(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, studio: &Studio<'_>) {
	let headers = Rect::from_min_max(
		pos2(geometry.area.left(), geometry.grid.top()),
		pos2(geometry.grid.left(), geometry.area.bottom()),
	);
	let corner = Rect::from_min_max(geometry.area.min, pos2(geometry.grid.left(), geometry.grid.top()));
	let header_painter = painter.with_clip_rect(headers);

	painter.rect_filled(corner, CornerRadius::ZERO, ui.visuals().window_fill);
	header_painter.rect_filled(headers, CornerRadius::ZERO, ui.visuals().panel_fill);

	for (index, track) in studio.project.playlist().tracks.iter().enumerate() {
		let top = geometry.y_of(index);
		let row = Rect::from_min_max(
			pos2(headers.left(), top),
			pos2(headers.right(), top + geometry.track_height),
		);

		if !row.intersects(headers) {
			continue;
		}

		let color = studio.theme.palette_color(track.color);
		let fill = if track.muted {
			color.gamma_multiply(0.3)
		} else {
			color.gamma_multiply(0.75)
		};

		header_painter.rect_filled(row.shrink2(vec2(2.0, 1.0)), CornerRadius::same(3), fill);
		header_painter.text(
			row.left_top() + vec2(8.0, 6.0),
			Align2::LEFT_TOP,
			&track.name,
			FontId::proportional(12.0),
			Color32::WHITE,
		);

		let led = mute_led_rect(row);
		let led_color = if track.muted {
			Color32::from_gray(60)
		} else {
			studio.theme.meter_low
		};
		header_painter.circle_filled(led.center(), led.width() / 2.0, led_color);
	}
}

fn mute_led_rect(row: Rect) -> Rect {
	Rect::from_center_size(pos2(row.right() - 14.0, row.bottom() - 12.0), vec2(10.0, 10.0))
}

fn snapped(step: f32, snap: u32) -> u32 {
	let snap = snap.max(1) as f32;

	((step / snap).floor() * snap).max(0.0) as u32
}

fn handle_pointer(
	ui: &Ui,
	response: &egui::Response,
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &mut PlaylistState,
) {
	let Some(pointer) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
		return;
	};

	let snap = state.snap.steps(studio.project);
	let in_grid = geometry.grid.contains(pointer);
	let in_ruler = pointer.y < geometry.grid.top() && pointer.x >= geometry.grid.left();
	let in_headers = pointer.x < geometry.grid.left() && pointer.y >= geometry.grid.top();
	let hovered_clip = in_grid
		.then(|| clip_under(studio.project, geometry, pointer))
		.flatten();

	if let Some((index, near_edge)) = hovered_clip
		&& state.drag.is_none()
	{
		ui.ctx().set_cursor_icon(if near_edge {
			CursorIcon::ResizeHorizontal
		} else {
			CursorIcon::Grab
		});
		let _ = index;
	}

	if ui.input(|input| input.pointer.secondary_down())
		&& in_grid
		&& let Some((index, _)) = hovered_clip
	{
		studio.project.remove_clip(index, studio.commands);

		return;
	}

	if response.double_clicked()
		&& let Some((index, _)) = hovered_clip
		&& let Some(ClipSource::Pattern(pattern)) =
			studio.project.playlist().clips.get(index).map(|clip| clip.source)
	{
		studio.actions.push(UiAction::SelectPattern(pattern));
		studio.actions.push(UiAction::ShowTab(CenterTab::ChannelRack));

		return;
	}

	if response.clicked() && in_headers {
		let track = geometry.track_at(pointer.y);
		let top = geometry.y_of(track);
		let row = Rect::from_min_max(
			pos2(geometry.area.left(), top),
			pos2(geometry.grid.left(), top + geometry.track_height),
		);

		if mute_led_rect(row).expand(4.0).contains(pointer)
			&& let Some(muted) = studio
				.project
				.playlist()
				.tracks
				.get(track)
				.map(|track| track.muted)
		{
			studio.project.set_track_muted(track, !muted, studio.commands);
		}

		return;
	}

	if response.drag_started() || (response.clicked() && state.drag.is_none()) {
		state.drag = start_drag(
			geometry,
			studio,
			state,
			pointer,
			in_grid,
			in_ruler,
			hovered_clip,
			snap,
		);
	}

	if response.dragged() || response.clicked() {
		continue_drag(geometry, studio, state, pointer, snap);
	}

	if response.drag_stopped() || response.clicked() {
		state.drag = None;
	}
}

#[allow(clippy::too_many_arguments)]
fn start_drag(
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &mut PlaylistState,
	pointer: Pos2,
	in_grid: bool,
	in_ruler: bool,
	hovered_clip: Option<(usize, bool)>,
	snap: u32,
) -> Option<Drag> {
	if in_ruler {
		return Some(Drag::Seek);
	}

	if !in_grid {
		return None;
	}

	if let Some((index, near_edge)) = hovered_clip {
		let clip = studio.project.playlist().clips[index];
		state.brush = Some(clip.source);

		return Some(if near_edge {
			Drag::Resize { clip: index }
		} else {
			Drag::Move {
				clip: index,
				grab_steps: geometry.step_at(pointer.x) - clip.start as f32,
			}
		});
	}

	let source = state.brush?;
	let track = geometry.track_at(pointer.y);
	let start = snapped(geometry.step_at(pointer.x), snap);

	studio
		.project
		.add_clip(track, start, source, studio.commands)
		.map(|clip| Drag::Move {
			clip,
			grab_steps: geometry.step_at(pointer.x) - start as f32,
		})
}

fn continue_drag(
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &PlaylistState,
	pointer: Pos2,
	snap: u32,
) {
	match state.drag {
		Some(Drag::Seek) => {
			let step = geometry.step_at(pointer.x).floor().max(0.0);
			let frames = (f64::from(step) * step_frames(studio)) as u64;

			if studio.project.mode() != PlayMode::Song {
				studio.project.set_mode(PlayMode::Song, studio.commands);
			}

			studio.commands.push(EngineCommand::Seek(frames));
		}
		Some(Drag::Move { clip, grab_steps }) => {
			let Some(current) = studio.project.playlist().clips.get(clip).copied() else {
				return;
			};

			let start = snapped(geometry.step_at(pointer.x) - grab_steps + snap as f32 / 2.0, snap);
			let track = geometry
				.track_at(pointer.y)
				.min(studio.project.playlist().tracks.len().saturating_sub(1));

			if start != current.start || track != current.track {
				studio.project.move_clip(clip, track, start, studio.commands);
			}
		}
		Some(Drag::Resize { clip }) => {
			let Some(current) = studio.project.playlist().clips.get(clip).copied() else {
				return;
			};

			let end = snapped(geometry.step_at(pointer.x) + snap as f32 / 2.0, snap);
			let length = end.saturating_sub(current.start).max(snap.max(1));

			if length != current.length {
				studio.project.resize_clip(clip, length, studio.commands);
			}
		}
		None => {}
	}
}

fn clip_under(project: &Project, geometry: &Geometry, pointer: Pos2) -> Option<(usize, bool)> {
	project
		.playlist()
		.clips
		.iter()
		.enumerate()
		.rev()
		.find(|(_, clip)| geometry.clip_rect(clip).contains(pointer))
		.map(|(index, clip)| {
			let rect = geometry.clip_rect(clip);

			(index, pointer.x >= rect.right() - RESIZE_HANDLE)
		})
}
