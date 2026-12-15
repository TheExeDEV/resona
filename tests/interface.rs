use resona::config::{AppearanceSettings, Settings, ThemeSettings};
use resona::ui::Theme;
use resona::ui::motion::{SpringParams, spring, spring_from};
use resona::ui::surface::{PanelTier, SurfaceStyle, set_gpu_ready, surface_shape};

use eframe::egui::{Context, Id, RawInput, Rect, Shape, pos2};

const SPRING: SpringParams = SpringParams {
	stiffness: 260.0,
	damping: 0.8,
};
const FRAMES: usize = 240;

fn theme() -> Theme {
	Theme::from_settings(&ThemeSettings::default(), &AppearanceSettings::default())
}

fn run_frames(context: &Context, frames: usize, mut frame: impl FnMut(&Context) -> f32) -> Vec<f32> {
	let mut values = Vec::with_capacity(frames);

	for _ in 0..frames {
		let mut value = 0.0;
		let mut output = context.run_ui(RawInput::default(), |ui| value = frame(ui.ctx()));
		output.textures_delta.clear();
		values.push(value);
	}

	values
}

#[test]
fn spring_starts_at_its_target_without_animating() {
	let context = Context::default();
	let values = run_frames(&context, 3, |context| {
		spring(context, Id::unique("still"), 5.0, SPRING)
	});

	assert!(values.iter().all(|value| (*value - 5.0).abs() < f32::EPSILON));
}

#[test]
fn spring_from_moves_from_the_initial_value_and_settles_on_the_target() {
	let context = Context::default();
	let values = run_frames(&context, FRAMES, |context| {
		spring_from(context, Id::unique("appear"), 0.0, 1.0, SPRING)
	});

	assert!(
		values[0] < 0.2,
		"first frame should start near the initial value, got {}",
		values[0]
	);
	assert!((values[FRAMES - 1] - 1.0).abs() < 1e-3);
}

#[test]
fn spring_follows_a_new_target() {
	let context = Context::default();
	let mut target = 0.0;
	let values = run_frames(&context, FRAMES, |context| {
		let value = spring(context, Id::unique("follow"), target, SPRING);
		target = 10.0;

		value
	});

	assert!(values[1] > 0.0 && values[1] < 10.0);
	assert!((values[FRAMES - 1] - 10.0).abs() < 1e-2);
}

#[test]
fn signal_color_runs_from_cold_to_hot() {
	let theme = theme();

	assert_eq!(theme.signal_color(f32::NEG_INFINITY), theme.meter_low);
	assert_eq!(theme.signal_color(theme.meter_mid_threshold_db), theme.meter_mid);
	assert_eq!(theme.signal_color(0.0), theme.meter_high);
}

#[test]
fn surfaces_use_the_gpu_only_when_it_is_ready() {
	let context = Context::default();
	let rect = Rect::from_min_max(pos2(10.0, 10.0), pos2(200.0, 120.0));
	let style = SurfaceStyle::panel(&theme(), PanelTier::Stage);
	let mut shapes = Vec::new();

	let mut output = context.run_ui(RawInput::default(), |ui| {
		set_gpu_ready(ui.ctx(), false);
		shapes.push(surface_shape(ui.ctx(), rect, style));
		set_gpu_ready(ui.ctx(), true);
		shapes.push(surface_shape(ui.ctx(), rect, style));
	});

	output.textures_delta.clear();

	assert!(!matches!(shapes[0], Shape::Callback(_)));
	assert!(matches!(&shapes[1], Shape::Callback(callback) if callback.rect.contains_rect(rect)));
}

#[test]
fn rails_are_quieter_than_the_stage() {
	let theme = theme();
	let stage = SurfaceStyle::panel(&theme, PanelTier::Stage);
	let rail = SurfaceStyle::panel(&theme, PanelTier::Rail);

	assert!(rail.radius < stage.radius);
	assert!(rail.reach < stage.reach);
	assert!(rail.frost < stage.frost);
}

#[test]
fn default_settings_build_a_theme() {
	let settings = Settings::default();
	let theme = Theme::from_settings(&settings.theme, &settings.appearance);

	assert_eq!(theme.glass.lights.len(), 3);
	assert!(theme.glass.idle_light < 0.5);
}

#[test]
fn every_preset_paints_a_distinct_background() {
	use resona::config::{BackdropStyle, ThemePreset};

	let mut seen = Vec::new();

	for preset in ThemePreset::ALL {
		let mut settings = Settings::default();
		preset.apply(&mut settings.theme, &mut settings.appearance);

		assert_eq!(settings.appearance.preset, preset);
		assert!(
			!seen.contains(&settings.appearance.backdrop),
			"{preset:?} repeats a background"
		);
		seen.push(settings.appearance.backdrop);
	}

	assert_eq!(seen.len(), BackdropStyle::ALL.len());
}

#[test]
fn presets_survive_sanitizing() {
	use resona::config::ThemePreset;

	let mut settings = Settings::default();
	ThemePreset::Tide.apply(&mut settings.theme, &mut settings.appearance);

	let sanitized = settings.clone().sanitized();

	assert_eq!(sanitized.appearance, settings.appearance);
	assert_eq!(sanitized.theme.accent, settings.theme.accent);
}

#[test]
fn the_interface_font_is_built_in() {
	use eframe::egui::{FontFamily, TextStyle};
	use resona::ui::fonts::{HEADING_FONT, install};

	let context = Context::default();
	install(&context);

	let mut output = context.run_ui(RawInput::default(), |ui| {
		let heading = TextStyle::Heading.resolve(ui.style());
		let body = TextStyle::Body.resolve(ui.style());

		assert_eq!(heading.family, FontFamily::Name(HEADING_FONT.into()));
		assert_eq!(body.family, FontFamily::Proportional);
		assert!(heading.size > body.size);
	});

	output.textures_delta.clear();
}
