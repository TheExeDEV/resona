use eframe::egui::{RichText, Ui};

use crate::audio::OutputInfo;

#[derive(Clone, Copy, Debug)]
pub enum AudioStatus<'a> {
	Running {
		info: &'a OutputInfo,
		active_voices: u32,
	},
	Failed(&'a str),
}

pub fn show(ui: &mut Ui, status: AudioStatus<'_>, base_octave: u8) {
	ui.horizontal(|ui| match status {
		AudioStatus::Running { info, active_voices } => {
			ui.label(RichText::new(&info.device_name).strong());
			ui.separator();
			ui.label(format!(
				"{} Hz · {} ch · {}",
				info.sample_rate, info.channels, info.sample_format
			));

			if let (Some(frames), Some(latency)) = (info.buffer_frames, info.latency_ms()) {
				ui.separator();
				ui.label(format!("{frames} frames · {latency:.1} ms"));
			}

			ui.separator();
			ui.label(format!("Voices: {active_voices}"));
			ui.separator();
			ui.label(format!("Octave: {base_octave}"));
		}
		AudioStatus::Failed(message) => {
			ui.colored_label(
				ui.visuals().error_fg_color,
				format!("Audio unavailable: {message}"),
			);
		}
	});
}
