const BLOB_COUNT: u32 = 6u;
const KIND_BACKDROP: f32 = 0.0;
const KIND_GLASS: f32 = 1.0;
const KIND_LED: f32 = 2.0;
const KIND_GLOW: f32 = 3.0;
const KIND_CAPSULE: f32 = 4.0;
const SQUIRCLE_POWER: f32 = 3.0;
const LIGHT_DIRECTION: vec2<f32> = vec2<f32>(-0.38, -0.92);
const HORIZON: f32 = 0.04;
const GRID_DENSITY: f32 = 1.6;
const GRID_DOT_RADIUS: f32 = 0.07;
const GRID_FOG: f32 = 0.22;
const LED_PITCH: f32 = 3.0;
const STYLE_MESH: f32 = 1.0;
const STYLE_WAVES: f32 = 2.0;
const STYLE_VINYL: f32 = 3.0;
const WAVE_LINES: u32 = 16u;
const WAVE_WIDTH: f32 = 0.0016;
const MESH_POINTS: u32 = 5u;
const VINYL_RADIUS: f32 = 0.92;
const VINYL_LABEL: f32 = 0.27;
const VINYL_GROOVES: f32 = 520.0;
const NORMAL_STEP: f32 = 0.75;

struct Scene {
	screen: vec4<f32>,
	pointer: vec4<f32>,
	params: vec4<f32>,
	motion: vec4<f32>,
	base: vec4<f32>,
	audio: vec4<f32>,
	material: vec4<f32>,
	blobs: array<vec4<f32>, 6>,
	colors: array<vec4<f32>, 6>,
};

struct Surface {
	rect: vec4<f32>,
	geometry: vec4<f32>,
	style: vec4<f32>,
	tint: vec4<f32>,
	tint2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> surface: Surface;

struct VertexOutput {
	@builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
	let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
	var output: VertexOutput;

	output.position = vec4<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);

	return output;
}

fn hash(point: vec2<f32>) -> f32 {
	return fract(sin(dot(point, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn noise(point: vec2<f32>) -> f32 {
	let cell = floor(point);
	let local = fract(point);
	let smooth_local = local * local * (3.0 - 2.0 * local);
	let a = hash(cell);
	let b = hash(cell + vec2<f32>(1.0, 0.0));
	let c = hash(cell + vec2<f32>(0.0, 1.0));
	let d = hash(cell + vec2<f32>(1.0, 1.0));

	return mix(mix(a, b, smooth_local.x), mix(c, d, smooth_local.x), smooth_local.y);
}

fn fbm(point: vec2<f32>) -> f32 {
	var total = 0.0;
	var amplitude = 0.5;
	var position = point;

	for (var octave = 0; octave < 4; octave = octave + 1) {
		total = total + noise(position) * amplitude;
		position = position * 2.03 + vec2<f32>(17.0, 31.0);
		amplitude = amplitude * 0.5;
	}

	return total;
}

fn screen_blend(base: vec3<f32>, layer: vec3<f32>) -> vec3<f32> {
	return 1.0 - (1.0 - base) * (1.0 - clamp(layer, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn aurora(point: vec2<f32>, blur: f32) -> vec3<f32> {
	var color = scene.base.rgb;

	for (var index = 0u; index < BLOB_COUNT; index = index + 1u) {
		let blob = scene.blobs[index];
		let tone = scene.colors[index];
		let center = blob.xy + scene.pointer.zw * blob.w;
		let radius_squared = blob.z * blob.z;
		let spread = radius_squared + blur * blur;
		let offset = point - center;
		let weight = (radius_squared / spread) * exp(-dot(offset, offset) / (2.0 * spread));

		color = screen_blend(color, tone.rgb * tone.a * weight);
	}

	return color;
}

fn depth_grid(point: vec2<f32>, blur: f32) -> f32 {
	let resolution = scene.screen.xy;
	let sway = scene.pointer.zw / max(resolution.y, 1.0) * 0.8;
	let uv = (point - 0.5 * resolution) / max(resolution.y, 1.0) + sway;
	let height = max(uv.y - HORIZON, 0.0001);
	let distance = 0.32 / height;
	let world = vec2<f32>(uv.x * distance, distance + scene.motion.y) * GRID_DENSITY;
	let cell = fract(world) - 0.5;
	let radius = length(cell);
	let smoothing = fwidth(radius) + blur * 0.004;
	let dots = 1.0 - smoothstep(GRID_DOT_RADIUS - smoothing, GRID_DOT_RADIUS + smoothing, radius);
	let fog = exp(-distance * GRID_FOG) * smoothstep(0.0, 0.08, uv.y - HORIZON);
	let fade = 1.0 / (1.0 + blur * 0.06);

	return dots * fog * fade * scene.motion.z;
}

fn stage(point: vec2<f32>, blur: f32) -> vec3<f32> {
	let field = aurora(point, blur);
	let grid = depth_grid(point, blur);
	let pulse = 1.0 + scene.motion.x * 0.6;

	return field + (field * 1.6 + vec3<f32>(0.10)) * grid * pulse;
}

fn mesh_gradient(point: vec2<f32>, blur: f32) -> vec3<f32> {
	let height = max(scene.screen.y, 1.0);
	let uv = point / height;
	let drift = scene.screen.z * 0.04;
	let warp = vec2<f32>(fbm(uv * 1.3 + drift), fbm(uv * 1.3 - drift + 5.2)) - 0.5;
	let warped = uv + warp * 0.55 + scene.pointer.zw / height * 0.4;
	let softness = 0.11 + blur / height * 0.6;
	var total = vec3<f32>(0.0);
	var weights = 0.0;

	for (var index = 0u; index < MESH_POINTS; index = index + 1u) {
		let center = scene.blobs[index].xy / height;
		let offset = warped - center;
		let weight = exp(-dot(offset, offset) / softness);

		total = total + scene.colors[index].rgb * scene.colors[index].a * weight;
		weights = weights + weight;
	}

	let blend = total / max(weights, 0.0001);
	let lift = 0.75 + 0.25 * scene.audio.x;

	return mix(scene.base.rgb, blend, clamp(0.35 + weights * 0.5, 0.0, 0.9) * lift);
}

fn waves(point: vec2<f32>, blur: f32) -> vec3<f32> {
	let height = max(scene.screen.y, 1.0);
	let uv = (point - 0.5 * scene.screen.xy) / height + scene.pointer.zw / height * 0.3;
	let time = scene.screen.z;
	let width = WAVE_WIDTH + blur / height * 0.5;
	let energy = WAVE_WIDTH / width;
	let edge_fade = 1.0 - smoothstep(0.55, 0.95, abs(uv.x) / max(scene.screen.x / height, 0.1));
	var color = scene.base.rgb;

	for (var index = 0u; index < WAVE_LINES; index = index + 1u) {
		let along = f32(index) / f32(WAVE_LINES - 1u);
		let band = mix(scene.audio.x, scene.audio.z, along);
		let frequency = 2.2 + along * 2.6;
		let phase = time * (0.22 + along * 0.18) + along * 6.283;
		let wobble = (noise(vec2<f32>(uv.x * 1.7 + time * 0.15, along * 9.0)) - 0.5) * 0.08;
		let amplitude = 0.05 + 0.035 * along + 0.06 * band;
		let line_y = -0.28 + along * 0.56 + sin(uv.x * frequency * 3.1416 + phase) * amplitude + wobble;
		let distance = uv.y - line_y;
		let line = exp(-distance * distance / (2.0 * width * width)) * energy;
		let tone = mix(scene.colors[0].rgb, scene.colors[1].rgb, along);

		color = color + tone * line * (0.55 + 0.45 * band) * edge_fade * scene.colors[0].a;
	}

	return color;
}

fn vinyl(point: vec2<f32>, blur: f32) -> vec3<f32> {
	let height = max(scene.screen.y, 1.0);
	let center = vec2<f32>(scene.screen.x * 0.74, height * 0.98) + scene.pointer.zw * 0.6;
	let relative = (point - center) / height;
	let radius = length(relative);
	let angle = atan2(relative.y, relative.x);
	let spin = scene.motion.y * 6.2832;
	let softness = 0.004 + blur / height;
	let record = 1.0 - smoothstep(VINYL_RADIUS - softness, VINYL_RADIUS + softness, radius);
	let label = 1.0 - smoothstep(VINYL_LABEL - softness, VINYL_LABEL + softness, radius);
	let groove_contrast = 1.0 / (1.0 + blur * 0.35);
	let grooves = (0.5 + 0.5 * sin(radius * VINYL_GROOVES)) * groove_contrast;
	let sheen = pow(abs(cos(angle - spin * 0.08 - 0.6)), 12.0) * (0.6 + 0.4 * scene.audio.y);
	let body = scene.colors[0].rgb * 0.18 + vec3<f32>(grooves * 0.035) + scene.colors[1].rgb * sheen * 0.45;
	let label_tone = scene.colors[2].rgb * (0.65 + 0.35 * scene.motion.x);
	let disc = mix(body, label_tone, label);
	let glow = scene.colors[1].rgb * exp(-max(radius - VINYL_RADIUS, 0.0) * 9.0) * 0.12 * (1.0 - record);

	return mix(scene.base.rgb + glow, disc, record);
}

fn environment(point: vec2<f32>, blur: f32) -> vec3<f32> {
	let style = scene.audio.w;

	if (style == STYLE_MESH) {
		return mesh_gradient(point, blur);
	}

	if (style == STYLE_WAVES) {
		return waves(point, blur);
	}

	if (style == STYLE_VINYL) {
		return vinyl(point, blur);
	}

	return stage(point, blur);
}

fn grain(point: vec2<f32>) -> f32 {
	let pixel = floor(point * scene.screen.w);

	return (hash(pixel + fract(scene.screen.z) * 61.0) - 0.5) * scene.params.y * 0.05;
}

fn squircle(offset: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
	let corner = abs(offset) - half_size + radius;
	let outside = max(corner, vec2<f32>(0.0));
	let rounded = pow(pow(outside.x, SQUIRCLE_POWER) + pow(outside.y, SQUIRCLE_POWER), 1.0 / SQUIRCLE_POWER);

	return rounded + min(max(corner.x, corner.y), 0.0) - radius;
}

fn shape_normal(offset: vec2<f32>, half_size: vec2<f32>, radius: f32) -> vec2<f32> {
	let step_x = vec2<f32>(NORMAL_STEP, 0.0);
	let step_y = vec2<f32>(0.0, NORMAL_STEP);
	let gradient = vec2<f32>(
		squircle(offset + step_x, half_size, radius) - squircle(offset - step_x, half_size, radius),
		squircle(offset + step_y, half_size, radius) - squircle(offset - step_y, half_size, radius),
	);

	return gradient / max(length(gradient), 0.0001);
}

fn reveal(point: vec2<f32>) -> f32 {
	let radius = max(scene.params.z, 1.0);
	let offset = point - scene.pointer.xy;

	return exp(-dot(offset, offset) / (radius * radius));
}

struct Shape {
	distance: f32,
	offset: vec2<f32>,
	half_size: vec2<f32>,
	radius: f32,
	coverage: f32,
};

fn shape_at(local: vec2<f32>) -> Shape {
	var shape: Shape;
	let margin = surface.geometry.x;
	let radius = surface.geometry.y;

	shape.half_size = max(surface.rect.zw * 0.5 - margin, vec2<f32>(0.5));
	shape.offset = local - surface.rect.zw * 0.5;
	shape.radius = min(radius, min(shape.half_size.x, shape.half_size.y));
	shape.distance = squircle(shape.offset, shape.half_size, shape.radius);
	shape.coverage = clamp(0.5 - shape.distance * scene.screen.w, 0.0, 1.0);

	return shape;
}

fn rim_light(shape: Shape, point: vec2<f32>, strength: f32) -> f32 {
	let band = 1.0 - smoothstep(0.0, 1.4, abs(shape.distance + 0.7));
	let normal = normalize(shape.offset / shape.half_size + vec2<f32>(0.0001));
	let facing = clamp(dot(normal, LIGHT_DIRECTION), 0.0, 1.0);

	return band * (0.07 + 0.22 * facing + strength * reveal(point));
}

fn drop_shadow(shape: Shape, local: vec2<f32>, lift: f32) -> f32 {
	let elevation = scene.params.w * (0.35 + 0.65 * lift);
	let shifted = squircle(shape.offset - vec2<f32>(0.0, elevation * 0.32), shape.half_size, surface.geometry.y);
	let soft = 1.0 - smoothstep(-elevation * 0.25, elevation, shifted);
	let contact = 1.0 - smoothstep(0.0, 3.0, shape.distance);

	return clamp(soft * soft * 0.55 + contact * 0.25, 0.0, 1.0);
}

fn paint_backdrop(point: vec2<f32>) -> vec4<f32> {
	let centered = (point - 0.5 * scene.screen.xy) / max(scene.screen.y, 1.0);
	let vignette = 1.0 - 0.55 * dot(centered, centered);
	let color = environment(point, 0.0) * vignette + grain(point);

	return vec4<f32>(color, 1.0);
}

struct Bevel {
	lens: f32,
	normal: vec2<f32>,
	light: f32,
};

fn bevel_at(shape: Shape) -> Bevel {
	var bevel: Bevel;
	let width = max(scene.material.z, 1.0);
	let inside = clamp(-shape.distance / width, 0.0, 1.0);

	bevel.lens = (1.0 - inside) * (1.0 - inside);
	bevel.normal = shape_normal(shape.offset, shape.half_size, shape.radius);
	bevel.light = dot(bevel.normal, -LIGHT_DIRECTION);

	return bevel;
}

fn liquid_sample(point: vec2<f32>, bevel: Bevel, frost: f32) -> vec3<f32> {
	if (scene.material.x <= 0.0) {
		return environment(point, frost);
	}

	let shift = -bevel.normal * bevel.lens * scene.material.x;
	let spread = scene.material.y;
	let red = environment(point + shift * (1.0 + spread), frost).r;
	let green = environment(point + shift, frost).g;
	let blue = environment(point + shift * (1.0 - spread), frost).b;

	return vec3<f32>(red, green, blue);
}

fn bevel_light(bevel: Bevel, point: vec2<f32>, strength: f32) -> vec3<f32> {
	let facing = bevel.light;
	let depth = scene.material.w;
	let highlight = max(-facing, 0.0) * bevel.lens * 0.16;
	let shade = max(facing, 0.0) * bevel.lens * 0.18;
	let specular = pow(max(-facing, 0.0), 6.0) * sqrt(bevel.lens);
	let moving = reveal(point) * bevel.lens * 0.6;

	return vec3<f32>(highlight + specular + moving - shade) * strength * depth;
}

fn paint_glass(point: vec2<f32>, local: vec2<f32>) -> vec4<f32> {
	let shape = shape_at(local);
	let lift = surface.style.y;
	let hover = surface.style.z;
	let frost = scene.params.x * surface.style.w;
	let inner_height = shape.half_size.y * 2.0;
	let from_top = clamp((shape.offset.y + shape.half_size.y) / max(inner_height, 1.0), 0.0, 1.0);
	let bevel = bevel_at(shape);

	var color = liquid_sample(point, bevel, frost);
	color = mix(color, surface.tint.rgb, surface.tint.a * (1.0 - bevel.lens * 0.55 * scene.material.w));
	color = color + vec3<f32>(1.0) * 0.035 * (1.0 - smoothstep(0.0, 0.35, from_top));
	color = color + vec3<f32>(1.0) * reveal(point) * (0.012 + 0.025 * hover);
	color = color + bevel_light(bevel, point, 1.0);
	color = color + vec3<f32>(1.0) * rim_light(shape, point, 0.3 + 0.35 * hover);
	color = color + grain(point);

	let shadow = drop_shadow(shape, local, lift) * (1.0 - shape.coverage);

	return vec4<f32>(color * shape.coverage, shape.coverage + shadow);
}

fn paint_led(point: vec2<f32>, local: vec2<f32>) -> vec4<f32> {
	let shape = shape_at(local);
	let across = local.x / max(surface.rect.z, 1.0);
	let wave = 0.55 + 0.45 * sin(across * 4.2 - scene.screen.z * 0.7);
	let energy = 0.75 + scene.motion.x * 0.35;
	let glow = mix(surface.tint2.rgb, environment(point, 24.0), 0.35) * wave * energy * surface.tint2.a;
	let cell = fract(local / LED_PITCH) - 0.5;
	let dot_mask = 1.0 - smoothstep(0.24, 0.40, length(cell));
	let depth = smoothstep(0.0, 7.0, -shape.distance);
	let top_shade = mix(0.45, 1.0, smoothstep(0.0, 0.5, (shape.offset.y + shape.half_size.y) / max(shape.half_size.y * 2.0, 1.0)));

	var color = surface.tint.rgb + glow * (0.18 + 0.82 * dot_mask);
	color = color * mix(0.55, 1.0, depth) * top_shade;
	color = color + vec3<f32>(1.0) * rim_light(shape, point, 0.2) * 0.6;

	return vec4<f32>(color * shape.coverage, shape.coverage);
}

fn paint_glow(point: vec2<f32>, local: vec2<f32>) -> vec4<f32> {
	let shape = shape_at(local);
	let across = clamp((shape.offset.x + shape.half_size.x) / max(shape.half_size.x * 2.0, 1.0), 0.0, 1.0);
	let from_top = clamp((shape.offset.y + shape.half_size.y) / max(shape.half_size.y * 2.0, 1.0), 0.0, 1.0);
	let fill = mix(surface.tint.rgb, surface.tint2.rgb, across);
	let gloss = (1.0 - smoothstep(0.0, 0.55, from_top)) * 0.22;
	let reach = max(surface.geometry.x, 1.0);
	let halo = exp(-max(shape.distance, 0.0) / (reach * 0.35)) * (0.35 + 0.35 * surface.style.y) * surface.tint.a;

	let bevel = bevel_at(shape);

	var color = fill * (0.92 + 0.08 * reveal(point)) + vec3<f32>(gloss);
	color = color + bevel_light(bevel, point, 1.4);
	color = color + vec3<f32>(1.0) * rim_light(shape, point, 0.3);

	let inside = vec4<f32>(color * shape.coverage, shape.coverage) * surface.tint.a;
	let outside = vec4<f32>(fill * halo, halo * 0.6) * (1.0 - shape.coverage);

	return inside + outside;
}

fn paint_capsule(point: vec2<f32>, local: vec2<f32>) -> vec4<f32> {
	let shape = shape_at(local);
	let height = shape.half_size.y * 2.0;
	let glow_center = vec2<f32>(-shape.half_size.x + height * 0.55, 0.0);
	let offset = (shape.offset - glow_center) / vec2<f32>(height * 2.4, height * 0.9);
	let glow = exp(-dot(offset, offset) * 1.6) * surface.tint2.a;
	let from_top = clamp((shape.offset.y + shape.half_size.y) / max(height, 1.0), 0.0, 1.0);

	let bevel = bevel_at(shape);

	var color = surface.tint.rgb + surface.tint2.rgb * glow * (0.55 + 0.2 * surface.style.z);
	color = color + vec3<f32>(1.0) * 0.035 * (1.0 - smoothstep(0.0, 0.5, from_top));
	color = color + bevel_light(bevel, point, 0.8);
	color = color + vec3<f32>(1.0) * rim_light(shape, point, 0.25) * 0.7;

	return vec4<f32>(color * shape.coverage, shape.coverage);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
	let point = input.position.xy / scene.screen.w;
	let local = point - surface.rect.xy;
	let kind = surface.style.x;

	if (kind == KIND_GLASS) {
		return paint_glass(point, local);
	}

	if (kind == KIND_LED) {
		return paint_led(point, local);
	}

	if (kind == KIND_GLOW) {
		return paint_glow(point, local);
	}

	if (kind == KIND_CAPSULE) {
		return paint_capsule(point, local);
	}

	return paint_backdrop(point);
}
