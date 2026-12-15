use eframe::egui::{
	self, Color32, Context, CornerRadius, Frame, Id, InnerResponse, LayerId, Margin, Painter, Pos2, Rect,
	RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, emath::TSTransform, epaint::RectShape, vec2,
};
use eframe::egui_wgpu::Callback;

use super::Theme;
use super::gpu::{BLOB_COUNT, SceneUniform, SurfaceCallback, SurfaceUniform};
use super::motion::{spring, spring_from};
use crate::config::BackdropStyle;

const GPU_READY_ID: &str = "resona_gpu_ready";
const KIND_BACKDROP: f32 = 0.0;
const KIND_GLASS: f32 = 1.0;
const KIND_LED: f32 = 2.0;
const KIND_GLOW: f32 = 3.0;
const KIND_CAPSULE: f32 = 4.0;
const SHADOW_PADDING: f32 = 8.0;
const CONTENT_BLEED: f32 = 4.0;
const RAIL_RADIUS: f32 = 0.8;
const RAIL_REACH: f32 = 0.3;
const RAIL_FROST: f32 = 0.75;
const RAIL_TINT: f32 = 1.12;
const STAGE_PADDING: i8 = 12;
const RAIL_PADDING: i8 = 8;
const CARD_PADDING: i8 = 12;
const LED_RADIUS: f32 = 8.0;
const CAPSULE_RADIUS: f32 = 9.0;
const LED_PADDING: Margin = Margin::symmetric(12, 3);
const DRIFT_CELLS_PER_SECOND: f32 = 0.025;
const GRID_CELLS_PER_BEAT: f64 = 0.25;
const BEAT_DECAY: f32 = 5.0;
const PARALLAX_FOLLOW: f32 = 4.0;
const ENERGY_ATTACK: f32 = 6.0;
const ENERGY_RELEASE: f32 = 1.5;
const LIGHT_DRIFT: f32 = 0.035;
const LIGHT_DRIFT_SPEED: f32 = 0.05;
const BAND_LIGHT: f32 = 0.42;
const BAND_BLOOM: f32 = 0.08;
const BEAT_LIGHT: f32 = 0.06;
const MESH_SPEED: f32 = 0.06;
const MESH_REACH: f32 = 0.38;
const MESH_BAND_LIGHT: f32 = 0.5;
const WINDOW_OPEN_SCALE: f32 = 0.94;
const WINDOW_CLOSE_SIZE: f32 = 22.0;
const WINDOW_OPEN_RISE: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
	Glass,
	Led,
	Glow,
	Capsule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTier {
	Stage,
	Rail,
	Bare,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceStyle {
	pub kind: SurfaceKind,
	pub radius: f32,
	pub lift: f32,
	pub hover: f32,
	pub frost: f32,
	pub reach: f32,
	pub tint: Color32,
	pub tint2: Color32,
}

impl SurfaceStyle {
	pub fn glass(theme: &Theme) -> Self {
		Self {
			kind: SurfaceKind::Glass,
			radius: theme.glass.radius,
			lift: 0.0,
			hover: 0.0,
			frost: 1.0,
			reach: theme.glass.elevation,
			tint: with_alpha(theme.panel, (theme.glass.tint * 255.0) as u8),
			tint2: Color32::TRANSPARENT,
		}
	}

	pub fn panel(theme: &Theme, tier: PanelTier) -> Self {
		let stage = Self::glass(theme);

		match tier {
			PanelTier::Stage | PanelTier::Bare => stage,
			PanelTier::Rail => Self {
				radius: theme.glass.radius * RAIL_RADIUS,
				reach: theme.glass.elevation * RAIL_REACH,
				frost: RAIL_FROST,
				tint: with_alpha(
					theme.panel,
					(theme.glass.tint * 255.0 * RAIL_TINT).min(255.0) as u8,
				),
				..stage
			},
		}
	}

	pub fn led(theme: &Theme, glow: Color32) -> Self {
		Self {
			kind: SurfaceKind::Led,
			radius: LED_RADIUS,
			lift: 0.0,
			hover: 0.0,
			frost: 0.0,
			reach: 1.0,
			tint: theme.background,
			tint2: glow,
		}
	}

	pub fn capsule(theme: &Theme, glow: Color32) -> Self {
		Self {
			kind: SurfaceKind::Capsule,
			radius: CAPSULE_RADIUS,
			lift: 0.0,
			hover: 0.0,
			frost: 0.0,
			reach: 1.0,
			tint: theme.panel,
			tint2: glow,
		}
	}

	pub fn glow(from: Color32, to: Color32, radius: f32, reach: f32) -> Self {
		Self {
			kind: SurfaceKind::Glow,
			radius,
			lift: 0.0,
			hover: 0.0,
			frost: 0.0,
			reach,
			tint: from,
			tint2: to,
		}
	}

	pub fn with_lift(mut self, lift: f32) -> Self {
		self.lift = lift;
		self
	}

	pub fn with_hover(mut self, hover: f32) -> Self {
		self.hover = hover;
		self
	}

	pub fn with_radius(mut self, radius: f32) -> Self {
		self.radius = radius;
		self
	}

	pub fn with_frost(mut self, frost: f32) -> Self {
		self.frost = frost;
		self
	}

	fn margin(&self) -> f32 {
		match self.kind {
			SurfaceKind::Glass => self.reach + SHADOW_PADDING,
			SurfaceKind::Glow => self.reach,
			SurfaceKind::Led | SurfaceKind::Capsule => 1.0,
		}
	}

	fn kind_code(&self) -> f32 {
		match self.kind {
			SurfaceKind::Glass => KIND_GLASS,
			SurfaceKind::Led => KIND_LED,
			SurfaceKind::Glow => KIND_GLOW,
			SurfaceKind::Capsule => KIND_CAPSULE,
		}
	}
}

pub fn set_gpu_ready(context: &Context, ready: bool) {
	context.data_mut(|data| data.insert_temp(Id::unique(GPU_READY_ID), ready));
}

pub fn is_gpu_ready(context: &Context) -> bool {
	context.data(|data| data.get_temp::<bool>(Id::unique(GPU_READY_ID)).unwrap_or(false))
}

pub fn surface_shape(context: &Context, rect: Rect, style: SurfaceStyle) -> Shape {
	surface_shape_transformed(context, rect, style, TSTransform::IDENTITY)
}

pub fn surface_shape_transformed(
	context: &Context,
	rect: Rect,
	style: SurfaceStyle,
	transform: TSTransform,
) -> Shape {
	if !is_gpu_ready(context) {
		return fallback_shape(rect, style);
	}

	let margin = style.margin();
	let outer = rect.expand(margin);
	let placed = transform.mul_rect(outer);
	let uniform = SurfaceUniform {
		rect: [placed.left(), placed.top(), placed.width(), placed.height()],
		geometry: [
			margin * transform.scaling,
			style.radius * transform.scaling,
			0.0,
			0.0,
		],
		style: [style.kind_code(), style.lift, style.hover, style.frost],
		tint: rgba(style.tint),
		tint2: rgba(style.tint2),
	};
	let callback = SurfaceCallback::new(context.cumulative_frame_nr(), None, uniform);

	Shape::Callback(Callback::new_paint_callback(outer, callback))
}

pub fn paint_surface(painter: &Painter, rect: Rect, style: SurfaceStyle) {
	painter.add(surface_shape(painter.ctx(), rect, style));
}

pub fn panel_frame(theme: &Theme, tier: PanelTier) -> Frame {
	let gap = (theme.glass.gap * 0.5).round() as i8;
	let padding = match tier {
		PanelTier::Stage => STAGE_PADDING,
		PanelTier::Rail | PanelTier::Bare => RAIL_PADDING,
	};

	Frame::NONE
		.inner_margin(Margin::same(padding))
		.outer_margin(Margin::same(gap))
}

pub fn glass_panel<R>(
	ui: &mut Ui,
	panel: egui::Panel,
	theme: &Theme,
	tier: PanelTier,
	add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
	let frame = panel_frame(theme, tier);
	let mut slot = None;
	let response = panel.frame(frame).show_separator_line(false).show(ui, |ui| {
		slot = Some((ui.painter().add(Shape::Noop), confine(ui, frame)));
		add_contents(ui)
	});

	if let Some((slot, rect)) = slot
		&& tier != PanelTier::Bare
	{
		let shape = surface_shape(ui.ctx(), rect, SurfaceStyle::panel(theme, tier));

		ui.ctx()
			.layer_painter(response.response.layer_id)
			.set(slot, shape);
	}

	response.inner
}

pub fn glass_central<R>(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
	let frame = panel_frame(theme, PanelTier::Stage);
	let mut slot = None;
	let response = egui::CentralPanel::default().frame(frame).show(ui, |ui| {
		slot = Some((ui.painter().add(Shape::Noop), confine(ui, frame)));
		add_contents(ui)
	});

	if let Some((slot, rect)) = slot {
		let shape = surface_shape(
			ui.ctx(),
			rect,
			SurfaceStyle::panel(theme, PanelTier::Stage).with_lift(1.0),
		);

		ui.ctx()
			.layer_painter(response.response.layer_id)
			.set(slot, shape);
	}

	response.inner
}

fn confine(ui: &mut Ui, frame: Frame) -> Rect {
	let content = ui.max_rect();
	let clip = content.expand(CONTENT_BLEED).intersect(ui.clip_rect());

	ui.set_clip_rect(clip);

	content + frame.inner_margin
}

pub fn glass_card<R>(
	ui: &mut Ui,
	theme: &Theme,
	add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
	let slot = ui.painter().add(Shape::Noop);
	let response = Frame::NONE
		.inner_margin(Margin::same(CARD_PADDING))
		.show(ui, add_contents);
	let rect = response.response.rect;
	let style = SurfaceStyle::glass(theme)
		.with_radius(theme.glass.radius * 0.7)
		.with_frost(1.4);

	ui.painter().set(slot, surface_shape(ui.ctx(), rect, style));

	response
}

pub fn led<R>(
	ui: &mut Ui,
	theme: &Theme,
	glow: Color32,
	add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
	let slot = ui.painter().add(Shape::Noop);
	let response = Frame::NONE
		.inner_margin(LED_PADDING)
		.show(ui, |ui| ui.horizontal_centered(add_contents).inner);

	ui.painter().set(
		slot,
		surface_shape(ui.ctx(), response.response.rect, SurfaceStyle::led(theme, glow)),
	);

	response
}

pub fn glass_window<R>(
	context: &Context,
	title: &str,
	open: &mut bool,
	theme: &Theme,
	window: egui::Window<'_>,
	add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
	if !*open {
		return None;
	}

	let id = Id::unique(("resona_window", title));
	let appear = spring_from(context, id.with("appear"), 0.0, 1.0, theme.glass.spring);
	let mut slot = None;
	let mut close = false;
	let window = window
		.id(id)
		.title_bar(false)
		.frame(Frame::NONE.inner_margin(Margin::same(STAGE_PADDING)));
	let response = window.show(context, |ui| {
		slot = Some(ui.painter().add(Shape::Noop));
		close = window_header(ui, title, theme);
		ui.add_space(4.0);
		add_contents(ui)
	})?;
	let rect = response.response.rect;
	let layer = response.response.layer_id;

	let scale = WINDOW_OPEN_SCALE + (1.0 - WINDOW_OPEN_SCALE) * appear;
	let center = rect.center().to_vec2();
	let transform = TSTransform::from_translation(center + vec2(0.0, (1.0 - appear) * WINDOW_OPEN_RISE))
		* TSTransform::from_scaling(scale)
		* TSTransform::from_translation(-center);

	if let Some(slot) = slot {
		let style = SurfaceStyle::glass(theme)
			.with_frost(1.6)
			.with_lift(1.0)
			.with_hover(1.0);

		context
			.layer_painter(layer)
			.set(slot, surface_shape_transformed(context, rect, style, transform));
	}

	context.set_transform_layer(layer, transform);

	if close {
		*open = false;
	}

	response.inner
}

fn window_header(ui: &mut Ui, title: &str, theme: &Theme) -> bool {
	ui.horizontal(|ui| {
		ui.label(RichText::new(title).strong().size(15.0));

		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			let (rect, response) = ui.allocate_exact_size(Vec2::splat(WINDOW_CLOSE_SIZE), Sense::click());
			let hover = spring(
				ui.ctx(),
				response.id.with("hover"),
				f32::from(response.hovered()),
				theme.glass.spring,
			);
			let fill = Color32::from_white_alpha(14).lerp_to_gamma(theme.meter_high, hover * 0.8);
			let painter = ui.painter();
			let center = rect.center();
			let arm = 4.0;
			let stroke = Stroke::new(1.5, Color32::from_white_alpha(200));

			painter.circle_filled(center, rect.width() * 0.5, fill);
			painter.line_segment([center + vec2(-arm, -arm), center + vec2(arm, arm)], stroke);
			painter.line_segment([center + vec2(-arm, arm), center + vec2(arm, -arm)], stroke);

			response.on_hover_text("Close").clicked()
		})
		.inner
	})
	.inner
}

pub fn neumorphic(painter: &Painter, rect: Rect, radius: f32, fill: Color32, pressed: f32) {
	let corner = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
	let raised = 1.0 - pressed;
	let dark_offset = vec2(2.0, 3.0) * raised + vec2(0.5, 0.5);
	let light_offset = vec2(-1.5, -1.5) * raised;

	painter.add(
		RectShape::filled(
			rect.translate(dark_offset),
			corner,
			Color32::from_black_alpha(150),
		)
		.with_blur_width(8.0 * raised + 2.0),
	);
	painter.add(
		RectShape::filled(
			rect.translate(light_offset),
			corner,
			Color32::from_white_alpha(10),
		)
		.with_blur_width(6.0 * raised),
	);
	painter.rect_filled(rect, corner, fill);

	let sheen = Color32::from_white_alpha((22.0 * raised + 6.0) as u8);
	let shade = Color32::from_black_alpha((60.0 * pressed) as u8);

	painter.rect_stroke(
		rect.shrink(0.5),
		corner,
		Stroke::new(1.0, sheen),
		StrokeKind::Inside,
	);

	if pressed > 0.0 {
		painter.add(
			RectShape::stroke(
				rect.shrink(1.0),
				corner,
				Stroke::new(3.0, shade),
				StrokeKind::Inside,
			)
			.with_blur_width(4.0),
		);
	}
}

#[derive(Debug, Default)]
pub struct Backdrop {
	time: f32,
	bands: [f32; 3],
	pulse: f32,
	scroll: f32,
	parallax: Vec2,
}

impl Backdrop {
	pub fn update(
		&mut self,
		context: &Context,
		theme: &Theme,
		seconds: f32,
		bands: [f32; 3],
		beats: Option<f64>,
	) {
		let glass = &theme.glass;
		let seconds = seconds.clamp(0.0, 0.25);

		if glass.ambient_motion {
			self.time += seconds;
		}

		for (current, target) in self.bands.iter_mut().zip(bands) {
			let target = if glass.audio_reactive {
				target.clamp(0.0, 1.0)
			} else {
				0.0
			};
			let rate = if target > *current {
				ENERGY_ATTACK
			} else {
				ENERGY_RELEASE
			};

			*current += (target - *current) * (1.0 - (-rate * seconds).exp());
		}

		match beats {
			Some(beats) => {
				self.scroll = (beats * GRID_CELLS_PER_BEAT).rem_euclid(1024.0) as f32;
				self.pulse = (-(beats.fract() as f32) * BEAT_DECAY).exp() * f32::from(glass.audio_reactive);
			}
			None => {
				if glass.ambient_motion {
					self.scroll += seconds * DRIFT_CELLS_PER_SECOND;
				}

				self.pulse *= (-BEAT_DECAY * seconds).exp();
			}
		}

		let screen = context.viewport_rect();
		let target = context
			.pointer_hover_pos()
			.map(|pointer| {
				(screen.center() - pointer) / (screen.size() * 0.5).max(Vec2::splat(1.0)) * glass.parallax
			})
			.unwrap_or(Vec2::ZERO);

		self.parallax += (target - self.parallax) * (1.0 - (-PARALLAX_FOLLOW * seconds).exp());
	}

	pub fn is_moving(&self, theme: &Theme) -> bool {
		theme.glass.ambient_motion || self.pulse > 0.001 || self.bands.iter().any(|band| *band > 0.001)
	}

	pub fn paint(&self, context: &Context, theme: &Theme) {
		let screen = context.viewport_rect();
		let painter = context.layer_painter(LayerId::background());

		if !is_gpu_ready(context) {
			painter.rect_filled(screen, CornerRadius::ZERO, theme.glass.base);

			return;
		}

		let scene = self.scene(context, theme, screen);
		let uniform = SurfaceUniform {
			rect: [screen.left(), screen.top(), screen.width(), screen.height()],
			geometry: [0.0; 4],
			style: [KIND_BACKDROP, 0.0, 0.0, 0.0],
			tint: [0.0; 4],
			tint2: [0.0; 4],
		};
		let callback = SurfaceCallback::new(context.cumulative_frame_nr(), Some(scene), uniform);

		painter.add(Shape::Callback(Callback::new_paint_callback(screen, callback)));
	}

	fn scene(&self, context: &Context, theme: &Theme, screen: Rect) -> SceneUniform {
		let glass = &theme.glass;
		let size = screen.size();
		let pointer = context
			.pointer_hover_pos()
			.unwrap_or(Pos2::new(-10_000.0, -10_000.0));
		let mut blobs = [[0.0; 4]; BLOB_COUNT];
		let mut colors = [[0.0; 4]; BLOB_COUNT];

		match glass.backdrop {
			BackdropStyle::Stage => self.place_stage_lights(theme, screen, &mut blobs, &mut colors),
			BackdropStyle::Mesh => self.place_mesh_points(theme, screen, &mut blobs, &mut colors),
			BackdropStyle::Waves | BackdropStyle::Vinyl => {
				for (index, color) in glass.lights.iter().enumerate() {
					colors[index] = with_intensity(
						*color,
						glass.idle_light + self.bands[index] * (1.0 - glass.idle_light),
					);
				}
			}
		}

		SceneUniform {
			screen: [size.x, size.y, self.time, context.pixels_per_point()],
			pointer: [pointer.x, pointer.y, self.parallax.x, self.parallax.y],
			params: [glass.frost, glass.grain, glass.reveal_radius, glass.elevation],
			motion: [self.pulse, self.scroll, f32::from(glass.depth_grid), glass.tint],
			base: rgba(glass.base),
			audio: [
				self.bands[0],
				self.bands[1],
				self.bands[2],
				glass.backdrop.shader_code(),
			],
			material: [glass.refraction, glass.dispersion, glass.bevel, glass.specular],
			blobs,
			colors,
		}
	}

	fn place_stage_lights(
		&self,
		theme: &Theme,
		screen: Rect,
		blobs: &mut [[f32; 4]; BLOB_COUNT],
		colors: &mut [[f32; 4]; BLOB_COUNT],
	) {
		let glass = &theme.glass;
		let size = screen.size();
		let short = size.min_elem().max(1.0);

		for (index, light) in STAGE_LIGHTS.iter().enumerate() {
			let phase = index as f32 * 2.1;
			let angle = self.time * LIGHT_DRIFT_SPEED * (1.0 + index as f32 * 0.17) + phase;
			let x = (light.anchor.x + LIGHT_DRIFT * angle.cos()) * size.x;
			let y = (light.anchor.y + LIGHT_DRIFT * (angle * 1.3).sin()) * size.y;
			let band = self.bands[light.band];
			let kick = if light.band == 0 {
				self.pulse * BEAT_LIGHT
			} else {
				0.0
			};
			let intensity = glass.idle_light + (band * BAND_LIGHT + kick) * (1.0 - glass.idle_light);
			let radius = short * light.radius * (1.0 + band * BAND_BLOOM);

			blobs[index] = [screen.left() + x, screen.top() + y, radius, light.depth];
			colors[index] = with_intensity(glass.lights[light.band], intensity);
		}
	}

	fn place_mesh_points(
		&self,
		theme: &Theme,
		screen: Rect,
		blobs: &mut [[f32; 4]; BLOB_COUNT],
		colors: &mut [[f32; 4]; BLOB_COUNT],
	) {
		let glass = &theme.glass;
		let size = screen.size();
		let palette = [
			glass.lights[0],
			glass.lights[1],
			glass.lights[2],
			glass.lights[0].lerp_to_gamma(glass.lights[2], 0.5),
			glass.lights[1].lerp_to_gamma(glass.base, 0.5),
		];

		for (index, color) in palette.iter().enumerate() {
			let phase = index as f32 * 1.9;
			let angle = self.time * MESH_SPEED * (1.0 + index as f32 * 0.21) + phase;
			let x = 0.5 + MESH_REACH * angle.cos() * (1.0 - index as f32 * 0.08);
			let y = 0.5 + MESH_REACH * (angle * 1.37 + phase).sin() * 0.9;
			let band = self.bands[index % self.bands.len()];

			blobs[index] = [screen.left() + x * size.x, screen.top() + y * size.y, 0.0, 0.0];
			colors[index] = with_intensity(
				*color,
				glass.idle_light + band * (1.0 - glass.idle_light) * MESH_BAND_LIGHT,
			);
		}
	}
}

#[derive(Clone, Copy, Debug)]
struct StageLight {
	band: usize,
	anchor: Pos2,
	radius: f32,
	depth: f32,
}

const STAGE_LIGHTS: [StageLight; BLOB_COUNT] = [
	StageLight {
		band: 0,
		anchor: Pos2::new(0.16, 0.95),
		radius: 0.46,
		depth: 0.25,
	},
	StageLight {
		band: 0,
		anchor: Pos2::new(0.86, 0.90),
		radius: 0.40,
		depth: 0.3,
	},
	StageLight {
		band: 1,
		anchor: Pos2::new(0.36, 0.56),
		radius: 0.30,
		depth: 0.55,
	},
	StageLight {
		band: 1,
		anchor: Pos2::new(0.72, 0.46),
		radius: 0.26,
		depth: 0.6,
	},
	StageLight {
		band: 2,
		anchor: Pos2::new(0.24, 0.08),
		radius: 0.24,
		depth: 0.85,
	},
	StageLight {
		band: 2,
		anchor: Pos2::new(0.80, 0.12),
		radius: 0.22,
		depth: 0.9,
	},
];

fn fallback_shape(rect: Rect, style: SurfaceStyle) -> Shape {
	let corner = CornerRadius::same(style.radius.round().clamp(0.0, 255.0) as u8);
	let shadow = RectShape::filled(
		rect.translate(vec2(0.0, 6.0)),
		corner,
		Color32::from_black_alpha(110),
	)
	.with_blur_width(style.reach.max(2.0));
	let body = RectShape::new(
		rect,
		corner,
		style.tint,
		Stroke::new(1.0, Color32::from_white_alpha(18)),
		StrokeKind::Inside,
	);

	Shape::Vec(vec![shadow.into(), body.into()])
}

fn rgba(color: Color32) -> [f32; 4] {
	let [red, green, blue, alpha] = color.to_srgba_unmultiplied();

	[
		f32::from(red) / 255.0,
		f32::from(green) / 255.0,
		f32::from(blue) / 255.0,
		f32::from(alpha) / 255.0,
	]
}

fn with_intensity(color: Color32, intensity: f32) -> [f32; 4] {
	let [red, green, blue, _] = rgba(color);

	[red, green, blue, intensity]
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
	Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}
