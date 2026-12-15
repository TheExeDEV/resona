use serde::{Deserialize, Serialize};

use super::{AppearanceSettings, BackdropStyle, Rgb, ThemeSettings};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreset {
	#[default]
	Studio,
	Aurora,
	Tide,
	Vinyl,
}

#[derive(Clone, Copy, Debug)]
struct PresetColors {
	backdrop: BackdropStyle,
	base: Rgb,
	lights: [Rgb; 3],
	accent: Rgb,
	note: Rgb,
	waveform: Rgb,
	selection: Rgb,
	song_playhead: Rgb,
	idle_light: f32,
	glass_tint: f32,
	depth_grid: bool,
}

impl ThemePreset {
	pub const ALL: [Self; 4] = [Self::Studio, Self::Aurora, Self::Tide, Self::Vinyl];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Studio => "Studio",
			Self::Aurora => "Aurora",
			Self::Tide => "Tide",
			Self::Vinyl => "Vinyl",
		}
	}

	pub const fn description(self) -> &'static str {
		match self {
			Self::Studio => "Stage lights that follow the low, mid and high frequencies over a floor grid",
			Self::Aurora => "A slow mesh gradient that drifts and warps like the northern lights",
			Self::Tide => "Lines of light that swell with the music",
			Self::Vinyl => "A record that turns with the tempo, light sliding over its grooves",
		}
	}

	pub fn swatches(self) -> [Rgb; 4] {
		let colors = self.colors();

		[colors.base, colors.lights[0], colors.lights[1], colors.lights[2]]
	}

	pub fn apply(self, theme: &mut ThemeSettings, appearance: &mut AppearanceSettings) {
		let colors = self.colors();

		appearance.preset = self;
		appearance.backdrop = colors.backdrop;
		appearance.base = colors.base;
		appearance.light_low = colors.lights[0];
		appearance.light_mid = colors.lights[1];
		appearance.light_high = colors.lights[2];
		appearance.idle_light = colors.idle_light;
		appearance.glass_tint = colors.glass_tint;
		appearance.depth_grid = colors.depth_grid;
		theme.accent = colors.accent;
		theme.note = colors.note;
		theme.waveform = colors.waveform;
		theme.selection = colors.selection;
		theme.song_playhead = colors.song_playhead;
		theme.background = colors.base;
	}

	fn colors(self) -> PresetColors {
		match self {
			Self::Studio => PresetColors {
				backdrop: BackdropStyle::Stage,
				base: Rgb::new(0x0B, 0x0E, 0x14),
				lights: [
					Rgb::new(0xFF, 0x5A, 0x36),
					Rgb::new(0xFF, 0xB5, 0x47),
					Rgb::new(0x46, 0xC8, 0xFF),
				],
				accent: Rgb::new(0x5C, 0xCB, 0xFF),
				note: Rgb::new(0x5C, 0xCB, 0xFF),
				waveform: Rgb::new(0x8F, 0xD8, 0xFF),
				selection: Rgb::new(0x24, 0x50, 0x6A),
				song_playhead: Rgb::new(0xFF, 0xB5, 0x47),
				idle_light: 0.16,
				glass_tint: 0.72,
				depth_grid: true,
			},
			Self::Aurora => PresetColors {
				backdrop: BackdropStyle::Mesh,
				base: Rgb::new(0x0B, 0x0A, 0x1A),
				lights: [
					Rgb::new(0x4B, 0x2F, 0xD6),
					Rgb::new(0x0E, 0x8F, 0xA8),
					Rgb::new(0xB1, 0x30, 0x7E),
				],
				accent: Rgb::new(0xA8, 0x98, 0xFF),
				note: Rgb::new(0xA8, 0x98, 0xFF),
				waveform: Rgb::new(0xB9, 0xAE, 0xFF),
				selection: Rgb::new(0x3B, 0x2F, 0x8F),
				song_playhead: Rgb::new(0x5F, 0xE3, 0xD0),
				idle_light: 0.8,
				glass_tint: 0.58,
				depth_grid: false,
			},
			Self::Tide => PresetColors {
				backdrop: BackdropStyle::Waves,
				base: Rgb::new(0x05, 0x07, 0x0C),
				lights: [
					Rgb::new(0xC4, 0xF0, 0x1E),
					Rgb::new(0x2F, 0x6B, 0xFF),
					Rgb::new(0x5C, 0xE1, 0xFF),
				],
				accent: Rgb::new(0xC4, 0xF0, 0x1E),
				note: Rgb::new(0xC4, 0xF0, 0x1E),
				waveform: Rgb::new(0xD8, 0xFF, 0x6A),
				selection: Rgb::new(0x3B, 0x4A, 0x12),
				song_playhead: Rgb::new(0x5C, 0xE1, 0xFF),
				idle_light: 0.6,
				glass_tint: 0.7,
				depth_grid: false,
			},
			Self::Vinyl => PresetColors {
				backdrop: BackdropStyle::Vinyl,
				base: Rgb::new(0x10, 0x0B, 0x08),
				lights: [
					Rgb::new(0x3A, 0x24, 0x18),
					Rgb::new(0xF2, 0xC4, 0x8D),
					Rgb::new(0xD9, 0x66, 0x3A),
				],
				accent: Rgb::new(0xF0, 0xA8, 0x68),
				note: Rgb::new(0xF0, 0xA8, 0x68),
				waveform: Rgb::new(0xF6, 0xC8, 0x9A),
				selection: Rgb::new(0x5A, 0x3A, 0x22),
				song_playhead: Rgb::new(0xF0, 0xA8, 0x68),
				idle_light: 0.5,
				glass_tint: 0.68,
				depth_grid: false,
			},
		}
	}
}
