use std::collections::BTreeMap;

use super::{ChannelState, ClipSource, Pattern, Playlist};
use crate::engine::Note;

const AUDIO_CLIP_VELOCITY: f32 = 1.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
	pub notes: BTreeMap<usize, Vec<Note>>,
	pub steps: u32,
}

impl Song {
	pub fn notes(&self, slot: usize) -> &[Note] {
		self.notes.get(&slot).map_or(&[], Vec::as_slice)
	}
}

pub fn compile(
	patterns: &[Pattern],
	playlist: &Playlist,
	channels: &[ChannelState],
	minimum_steps: u32,
) -> Song {
	let mut song = Song {
		notes: BTreeMap::new(),
		steps: playlist.song_steps().max(minimum_steps).max(1),
	};

	for clip in &playlist.clips {
		if playlist.is_track_muted(clip.track) {
			continue;
		}

		match clip.source {
			ClipSource::Pattern(index) => {
				let Some(pattern) = patterns.get(index) else {
					continue;
				};

				for (&slot, notes) in &pattern.notes {
					let target = song.notes.entry(slot).or_default();
					let mut offset = 0;

					while offset < clip.length {
						for note in notes.iter().filter(|note| note.start < pattern.steps) {
							let position = offset + note.start;

							if position >= clip.length {
								continue;
							}

							target.push(Note {
								start: clip.start + position,
								length: note.length.max(1).min(clip.length - position),
								..*note
							});
						}

						offset += pattern.steps.max(1);
					}
				}
			}
			ClipSource::Audio(slot) => {
				let Some(channel) = channels.iter().find(|channel| channel.slot == slot) else {
					continue;
				};

				song.notes.entry(slot).or_default().push(Note {
					start: clip.start,
					length: clip.length,
					key: channel.root_note,
					velocity: AUDIO_CLIP_VELOCITY,
				});
			}
		}
	}

	song
}

pub fn steps_for_seconds(seconds: f64, tempo_bpm: f32, steps_per_beat: u32) -> u32 {
	let beats = seconds * f64::from(tempo_bpm) / 60.0;

	(beats * f64::from(steps_per_beat)).ceil().max(1.0) as u32
}
