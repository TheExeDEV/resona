use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipSource {
	Pattern(usize),
	Audio(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistClip {
	pub track: usize,
	pub start: u32,
	pub length: u32,
	pub source: ClipSource,
}

impl PlaylistClip {
	pub fn end(&self) -> u32 {
		self.start + self.length.max(1)
	}

	pub fn covers(&self, track: usize, step: u32) -> bool {
		self.track == track && (self.start..self.end()).contains(&step)
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
	pub name: String,
	#[serde(default)]
	pub muted: bool,
	pub color: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
	pub tracks: Vec<Track>,
	pub clips: Vec<PlaylistClip>,
}

impl Playlist {
	pub fn new(track_count: usize) -> Self {
		Self {
			tracks: (0..track_count)
				.map(|index| Track {
					name: format!("Track {}", index + 1),
					muted: false,
					color: index,
				})
				.collect(),
			clips: Vec::new(),
		}
	}

	pub fn song_steps(&self) -> u32 {
		self.clips.iter().map(PlaylistClip::end).max().unwrap_or(0)
	}

	pub fn clip_at(&self, track: usize, step: u32) -> Option<usize> {
		self.clips.iter().rposition(|clip| clip.covers(track, step))
	}

	pub fn add(&mut self, clip: PlaylistClip) -> usize {
		self.clips.push(clip);
		self.clips.len() - 1
	}

	pub fn remove(&mut self, index: usize) -> Option<PlaylistClip> {
		(index < self.clips.len()).then(|| self.clips.remove(index))
	}

	pub fn place(&mut self, index: usize, track: usize, start: u32) {
		let tracks = self.tracks.len();

		if let Some(clip) = self.clips.get_mut(index) {
			clip.track = track.min(tracks.saturating_sub(1));
			clip.start = start;
		}
	}

	pub fn resize(&mut self, index: usize, length: u32) {
		if let Some(clip) = self.clips.get_mut(index) {
			clip.length = length.max(1);
		}
	}

	pub fn remove_source(&mut self, source: ClipSource) {
		self.clips.retain(|clip| clip.source != source);
	}

	pub fn remove_pattern(&mut self, pattern: usize) {
		self.remove_source(ClipSource::Pattern(pattern));

		for clip in &mut self.clips {
			if let ClipSource::Pattern(index) = &mut clip.source
				&& *index > pattern
			{
				*index -= 1;
			}
		}
	}

	pub fn is_track_muted(&self, track: usize) -> bool {
		self.tracks.get(track).is_some_and(|track| track.muted)
	}
}
