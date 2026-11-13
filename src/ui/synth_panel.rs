use eframe::egui::{Grid, Slider, Ui};

use crate::config::SynthSettings;
use crate::dsp::{EnvelopeParams, Waveform};
use crate::engine::EngineCommand;

const GRID_SPACING: [f32; 2] = [16.0, 8.0];

pub fn show(ui: &mut Ui, settings: &mut SynthSettings, commands: &mut Vec<EngineCommand>) {
	ui.heading("Synth");
	ui.add_space(4.0);

	Grid::new("synth_controls")
		.num_columns(2)
		.spacing(GRID_SPACING)
		.show(ui, |ui| {
			ui.label("Waveform");
			waveform_picker(ui, settings, commands);
			ui.end_row();

			if envelope_controls(ui, &mut settings.envelope) {
				commands.push(EngineCommand::SetEnvelope(settings.envelope));
			}
		});
}

fn waveform_picker(ui: &mut Ui, settings: &mut SynthSettings, commands: &mut Vec<EngineCommand>) {
	ui.horizontal(|ui| {
		for waveform in Waveform::ALL {
			if ui
				.selectable_value(&mut settings.waveform, waveform, waveform.label())
				.changed()
			{
				commands.push(EngineCommand::SetWaveform(waveform));
			}
		}
	});
}

fn envelope_controls(ui: &mut Ui, envelope: &mut EnvelopeParams) -> bool {
	let mut changed = false;

	changed |= time_row(ui, "Attack", &mut envelope.attack_seconds);
	changed |= time_row(ui, "Decay", &mut envelope.decay_seconds);

	ui.label("Sustain");
	changed |= ui
		.add(Slider::new(&mut envelope.sustain_level, 0.0..=1.0).fixed_decimals(2))
		.changed();
	ui.end_row();

	changed |= time_row(ui, "Release", &mut envelope.release_seconds);

	changed
}

fn time_row(ui: &mut Ui, label: &str, seconds: &mut f32) -> bool {
	ui.label(label);

	let slider = Slider::new(seconds, EnvelopeParams::TIME_RANGE)
		.logarithmic(true)
		.smallest_positive(0.001)
		.suffix(" s")
		.max_decimals(3);
	let changed = ui.add(slider).changed();

	ui.end_row();

	changed
}
