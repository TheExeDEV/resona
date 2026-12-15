use eframe::egui::{Context, Id, Rect, pos2};

const MAX_FRAME_SECONDS: f32 = 0.1;
const MAX_STEP_SECONDS: f32 = 1.0 / 240.0;
const SETTLE_DISTANCE: f32 = 0.0005;
const SETTLE_SPEED: f32 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringParams {
	pub stiffness: f32,
	pub damping: f32,
}

impl SpringParams {
	pub fn scaled(self, stiffness_scale: f32) -> Self {
		Self {
			stiffness: self.stiffness * stiffness_scale,
			..self
		}
	}
}

#[derive(Clone, Copy, Debug)]
struct SpringState {
	value: f32,
	velocity: f32,
	frame: u64,
}

pub fn spring(context: &Context, id: Id, target: f32, params: SpringParams) -> f32 {
	animate(context, id, target, target, false, params)
}

pub fn spring_from(context: &Context, id: Id, initial: f32, target: f32, params: SpringParams) -> f32 {
	animate(context, id, initial, target, true, params)
}

pub fn spring_rect(context: &Context, id: Id, target: Rect, params: SpringParams) -> Rect {
	let left = spring(context, id.with("left"), target.left(), params);
	let top = spring(context, id.with("top"), target.top(), params);
	let right = spring(context, id.with("right"), target.right(), params);
	let bottom = spring(context, id.with("bottom"), target.bottom(), params);

	Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

fn animate(
	context: &Context,
	id: Id,
	initial: f32,
	target: f32,
	restart_when_stale: bool,
	params: SpringParams,
) -> f32 {
	let frame = context.cumulative_frame_nr();
	let stored = context.data(|data| data.get_temp::<SpringState>(id));
	let fresh = SpringState {
		value: initial,
		velocity: 0.0,
		frame,
	};
	let mut state = match stored {
		Some(state) if restart_when_stale && state.frame + 1 < frame => fresh,
		Some(state) => state,
		None => fresh,
	};

	if state.frame != frame {
		let seconds = context.input(|input| input.stable_dt).min(MAX_FRAME_SECONDS);

		step(&mut state, target, seconds, params);
		state.frame = frame;
	}

	let settled = (state.value - target).abs() < SETTLE_DISTANCE * target.abs().max(1.0)
		&& state.velocity.abs() < SETTLE_SPEED * target.abs().max(1.0);

	if settled {
		state.value = target;
		state.velocity = 0.0;
	} else {
		context.request_repaint();
	}

	context.data_mut(|data| data.insert_temp(id, state));

	state.value
}

fn step(state: &mut SpringState, target: f32, seconds: f32, params: SpringParams) {
	if seconds <= 0.0 {
		return;
	}

	let steps = (seconds / MAX_STEP_SECONDS).ceil().max(1.0);
	let interval = seconds / steps;
	let stiffness = params.stiffness.max(0.0);
	let friction = 2.0 * params.damping * stiffness.sqrt();

	for _ in 0..steps as u32 {
		let acceleration = -stiffness * (state.value - target) - friction * state.velocity;

		state.velocity += acceleration * interval;
		state.value += state.velocity * interval;
	}
}
