use std::f32::consts::FRAC_PI_4;

pub const PAN_RANGE: std::ops::RangeInclusive<f32> = -1.0..=1.0;

#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
	let angle = (pan.clamp(*PAN_RANGE.start(), *PAN_RANGE.end()) + 1.0) * FRAC_PI_4;

	(angle.cos(), angle.sin())
}
