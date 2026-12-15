use eframe::egui::{RichText, Ui};

use crate::audio::{InputInfo, OutputInfo};

#[derive(Clone, Copy, Debug)]
pub enum AudioStatus<'a> {
	Running {
		info: &'a OutputInfo,
		active_voices: u32,
	},
	Failed(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub struct StatusLine<'a> {
	pub audio: AudioStatus<'a>,
	pub input: Option<&'a InputInfo>,
	pub keyboard_octave: u8,
	pub selected_channel: Option<&'a str>,
	pub message: Option<&'a str>,
}

pub fn show(ui: &mut Ui, status: StatusLine<'_>) {
	ui.horizontal(|ui| {
		match status.audio {
			AudioStatus::Running { info, active_voices } => {
				ui.label(RichText::new(&info.device_name).strong());
				ui.label(format!(
					"{} Hz   {} ch   {}",
					info.sample_rate, info.channels, info.sample_format
				));

				if let (Some(frames), Some(latency)) = (info.buffer_frames, info.latency_ms()) {
					ui.separator();
					ui.label(format!("{frames} frames   {latency:.1} ms"));
				}

				ui.separator();
				ui.label(format!("Voices: {active_voices}"));
			}
			AudioStatus::Failed(message) => {
				ui.colored_label(
					ui.visuals().error_fg_color,
					format!("Audio unavailable: {message}"),
				);
			}
		}

		if let Some(input) = status.input {
			ui.separator();
			ui.label(format!("Input: {}   {} Hz", input.device_name, input.sample_rate));
		}

		ui.separator();
		ui.label(format!("Keyboard octave: {}", status.keyboard_octave));

		if let Some(channel) = status.selected_channel {
			ui.separator();
			ui.label(format!("Playing: {channel}"));
		}

		if let Some(message) = status.message {
			ui.separator();
			ui.label(RichText::new(message).italics());
		}
	});
}
