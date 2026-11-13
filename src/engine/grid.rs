#[derive(Clone, Copy, Debug)]
pub struct GridEvents {
	index: u64,
	interval: f64,
	start_frame: u64,
	end_frame: u64,
}

pub fn grid_events(start_frame: u64, frames: usize, interval: f64) -> GridEvents {
	let index = if start_frame == 0 || interval <= 0.0 {
		0
	} else {
		((start_frame - 1) as f64 / interval).floor() as u64 + 1
	};

	GridEvents {
		index,
		interval,
		start_frame,
		end_frame: if interval > 0.0 {
			start_frame + frames as u64
		} else {
			start_frame
		},
	}
}

impl Iterator for GridEvents {
	type Item = (usize, u64);

	fn next(&mut self) -> Option<Self::Item> {
		let frame = (self.index as f64 * self.interval).ceil() as u64;

		if frame >= self.end_frame {
			return None;
		}

		let event = ((frame - self.start_frame) as usize, self.index);
		self.index += 1;

		Some(event)
	}
}
