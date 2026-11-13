use std::ops::Range;

use super::AudioClip;
use crate::dsp::units::db_to_gain;
use crate::effects::{EffectKind, EffectUnit, ParamValues};

const EFFECT_BLOCK_FRAMES: usize = 1024;

pub fn crop(clip: &AudioClip, range: Range<usize>) -> AudioClip {
	clip.slice(range)
}

pub fn delete(clip: &mut AudioClip, range: Range<usize>) {
	let range = clip.clamp_range(range);
	let (left, right) = clip.channels_mut();

	left.drain(range.clone());
	right.drain(range);
}

pub fn insert(clip: &mut AudioClip, at: usize, other: &AudioClip) {
	let at = at.min(clip.len());
	let (left, right) = clip.channels_mut();

	left.splice(at..at, other.left().iter().copied());
	right.splice(at..at, other.right().iter().copied());
}

pub fn silence(clip: &mut AudioClip, range: Range<usize>) {
	for_each_sample(clip, range, |sample, _| *sample = 0.0);
}

pub fn gain(clip: &mut AudioClip, range: Range<usize>, gain_db: f32) {
	let gain = db_to_gain(gain_db);

	for_each_sample(clip, range, |sample, _| *sample *= gain);
}

pub fn normalize(clip: &mut AudioClip, range: Range<usize>, target_db: f32) {
	let peak = clip.peak(range.clone());

	if peak <= 0.0 {
		return;
	}

	let gain = db_to_gain(target_db) / peak;

	for_each_sample(clip, range, |sample, _| *sample *= gain);
}

pub fn reverse(clip: &mut AudioClip, range: Range<usize>) {
	let range = clip.clamp_range(range);
	let (left, right) = clip.channels_mut();

	left[range.clone()].reverse();
	right[range].reverse();
}

pub fn fade_in(clip: &mut AudioClip, range: Range<usize>) {
	let length = clip.clamp_range(range.clone()).len().max(1) as f32;

	for_each_sample(clip, range, |sample, position| {
		*sample *= position as f32 / length
	});
}

pub fn fade_out(clip: &mut AudioClip, range: Range<usize>) {
	let length = clip.clamp_range(range.clone()).len().max(1) as f32;

	for_each_sample(clip, range, |sample, position| {
		*sample *= 1.0 - position as f32 / length
	});
}

pub fn invert(clip: &mut AudioClip, range: Range<usize>) {
	for_each_sample(clip, range, |sample, _| *sample = -*sample);
}

pub fn apply_effect(clip: &mut AudioClip, range: Range<usize>, kind: EffectKind, values: &ParamValues) {
	let range = clip.clamp_range(range);
	let mut unit = EffectUnit::new(kind, values, clip.sample_rate() as f32);
	let (left, right) = clip.channels_mut();

	for (left_block, right_block) in left[range.clone()]
		.chunks_mut(EFFECT_BLOCK_FRAMES)
		.zip(right[range].chunks_mut(EFFECT_BLOCK_FRAMES))
	{
		unit.process(left_block, right_block);
	}
}

fn for_each_sample(clip: &mut AudioClip, range: Range<usize>, mut action: impl FnMut(&mut f32, usize)) {
	let range = clip.clamp_range(range);
	let (left, right) = clip.channels_mut();

	for channel in [&mut left[range.clone()], &mut right[range.clone()]] {
		for (position, sample) in channel.iter_mut().enumerate() {
			action(sample, position);
		}
	}
}
