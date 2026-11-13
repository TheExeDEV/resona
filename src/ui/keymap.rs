use eframe::egui::Key;

use crate::config::KeyboardSettings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
	pub play_stop: Option<Key>,
	pub octave_down: Option<Key>,
	pub octave_up: Option<Key>,
	notes: Vec<(Key, u8)>,
}

impl Keymap {
	pub fn from_settings(settings: &KeyboardSettings) -> Self {
		let notes = settings
			.note_keys
			.iter()
			.enumerate()
			.filter_map(|(offset, name)| {
				let key = parse_key(name)?;
				let offset = u8::try_from(offset).ok()?;

				Some((key, offset))
			})
			.collect();

		Self {
			play_stop: parse_key(&settings.play_stop),
			octave_down: parse_key(&settings.octave_down),
			octave_up: parse_key(&settings.octave_up),
			notes,
		}
	}

	pub fn note_offset(&self, key: Key) -> Option<u8> {
		self.notes
			.iter()
			.find_map(|&(bound, offset)| (bound == key).then_some(offset))
	}

	pub fn note_count(&self) -> usize {
		self.notes.len()
	}
}

fn parse_key(name: &str) -> Option<Key> {
	let key = Key::from_name(name.trim());

	if key.is_none() {
		log::warn!("unknown key name '{name}' in keyboard settings");
	}

	key
}
