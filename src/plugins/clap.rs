#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Weak};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::{clap_event_header, clap_input_events, clap_output_events};
use clap_sys::ext::audio_ports::{CLAP_EXT_AUDIO_PORTS, clap_audio_port_info, clap_plugin_audio_ports};
use clap_sys::ext::gui::{
	CLAP_EXT_GUI, CLAP_WINDOW_API_COCOA, CLAP_WINDOW_API_WIN32, CLAP_WINDOW_API_X11, clap_host_gui,
	clap_plugin_gui,
};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::plugin_features::{CLAP_PLUGIN_FEATURE_AUDIO_EFFECT, CLAP_PLUGIN_FEATURE_INSTRUMENT};
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::version::{CLAP_VERSION, clap_version_is_compatible};

use super::{MAX_PROCESS_FRAMES, PluginError, PluginFormat, PluginInfo, PluginReference, PluginRole};

const ENTRY_SYMBOL: &[u8] = b"clap_entry\0";
const HOST_NAME: &CStr = c"Resona";
const HOST_URL: &CStr = c"https://github.com/TheExeDEV/resona";
const HOST_VERSION: &CStr =
	match CStr::from_bytes_with_nul(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()) {
		Ok(version) => version,
		Err(_) => c"0",
	};
const DEFAULT_CHANNELS: u32 = 2;
const STEREO: usize = 2;
const NO_OWNER: u64 = 0;

static LIBRARIES: LazyLock<Mutex<HashMap<PathBuf, Weak<ClapLibrary>>>> = LazyLock::new(Mutex::default);
static INSTANCES: LazyLock<Mutex<Vec<Weak<ClapInstance>>>> = LazyLock::new(Mutex::default);
static NEXT_PROCESSOR: AtomicU64 = AtomicU64::new(1);
static HOST_GUI: clap_host_gui = clap_host_gui {
	resize_hints_changed: Some(host_gui_hints_changed),
	request_resize: Some(host_gui_request_resize),
	request_show: Some(host_gui_request_show),
	request_hide: Some(host_gui_request_hide),
	closed: Some(host_gui_closed),
};

#[derive(Debug)]
struct ClapLibrary {
	path: PathBuf,
	entry: *const clap_plugin_entry,
	_library: libloading::Library,
}

unsafe impl Send for ClapLibrary {}
unsafe impl Sync for ClapLibrary {}

impl ClapLibrary {
	fn open(path: &Path) -> Result<Arc<Self>, PluginError> {
		let mut libraries = lock(&LIBRARIES);

		if let Some(library) = libraries.get(path).and_then(Weak::upgrade) {
			return Ok(library);
		}

		let library = unsafe { libloading::Library::new(path) }
			.map_err(|error| PluginError::Load(path.to_owned(), error.to_string()))?;
		let entry = unsafe { library.get::<*const clap_plugin_entry>(ENTRY_SYMBOL) }
			.map(|symbol| *symbol)
			.map_err(|_| PluginError::NotClap(path.to_owned()))?;
		let Some(descriptor) = (unsafe { entry.as_ref() }) else {
			return Err(PluginError::NotClap(path.to_owned()));
		};

		if !clap_version_is_compatible(descriptor.clap_version) {
			return Err(PluginError::Version(path.to_owned()));
		}

		let location = CString::new(path.to_string_lossy().as_bytes())
			.map_err(|_| PluginError::Init(path.to_owned()))?;
		let started = descriptor
			.init
			.is_some_and(|init| unsafe { init(location.as_ptr()) });

		if !started {
			return Err(PluginError::Init(path.to_owned()));
		}

		let library = Arc::new(Self {
			path: path.to_owned(),
			entry,
			_library: library,
		});
		libraries.insert(path.to_owned(), Arc::downgrade(&library));

		Ok(library)
	}

	fn factory(&self) -> Result<&clap_plugin_factory, PluginError> {
		let entry = unsafe { &*self.entry };
		let factory = entry
			.get_factory
			.map(|get_factory| unsafe { get_factory(CLAP_PLUGIN_FACTORY_ID.as_ptr()) })
			.unwrap_or(ptr::null());

		unsafe { factory.cast::<clap_plugin_factory>().as_ref() }
			.ok_or_else(|| PluginError::NoFactory(self.path.clone()))
	}

	fn descriptors(&self) -> Result<Vec<&clap_plugin_descriptor>, PluginError> {
		let factory = self.factory()?;
		let count = factory
			.get_plugin_count
			.map_or(0, |count| unsafe { count(factory) });
		let descriptors = (0..count)
			.filter_map(|index| {
				let descriptor = factory
					.get_plugin_descriptor
					.map_or(ptr::null(), |get| unsafe { get(factory, index) });

				unsafe { descriptor.as_ref() }
			})
			.collect();

		Ok(descriptors)
	}
}

impl Drop for ClapLibrary {
	fn drop(&mut self) {
		if let Some(deinit) = unsafe { (*self.entry).deinit } {
			unsafe { deinit() };
		}
	}
}

pub fn describe(path: &Path) -> Result<Vec<PluginInfo>, PluginError> {
	let library = ClapLibrary::open(path)?;
	let plugins = library
		.descriptors()?
		.into_iter()
		.map(|descriptor| PluginInfo {
			reference: PluginReference {
				format: PluginFormat::Clap,
				path: path.to_owned(),
				id: text(descriptor.id),
				name: text(descriptor.name),
			},
			vendor: text(descriptor.vendor),
			version: text(descriptor.version),
			role: role(descriptor),
		})
		.collect();

	Ok(plugins)
}

#[derive(Debug)]
struct HostShared {
	clap: clap_host,
	callback: AtomicBool,
	restart: AtomicBool,
	resize: AtomicU64,
	closed: AtomicBool,
}

impl HostShared {
	fn new() -> Box<Self> {
		let mut shared = Box::new(Self {
			clap: clap_host {
				clap_version: CLAP_VERSION,
				host_data: ptr::null_mut(),
				name: HOST_NAME.as_ptr(),
				vendor: HOST_NAME.as_ptr(),
				url: HOST_URL.as_ptr(),
				version: HOST_VERSION.as_ptr(),
				get_extension: Some(host_get_extension),
				request_restart: Some(host_request_restart),
				request_process: Some(host_request_process),
				request_callback: Some(host_request_callback),
			},
			callback: AtomicBool::new(false),
			restart: AtomicBool::new(false),
			resize: AtomicU64::new(0),
			closed: AtomicBool::new(false),
		});
		let address: *mut Self = &mut *shared;
		shared.clap.host_data = address.cast();

		shared
	}

	fn from_host<'a>(host: *const clap_host) -> Option<&'a Self> {
		let host = unsafe { host.as_ref() }?;

		unsafe { host.host_data.cast::<Self>().as_ref() }
	}
}

#[derive(Debug)]
struct Editor {
	gui: *const clap_plugin_gui,
	visible: bool,
	#[cfg(windows)]
	window: Option<super::window::EditorWindow>,
}

impl Editor {
	fn gui(&self) -> &clap_plugin_gui {
		unsafe { &*self.gui }
	}

	fn show(&mut self, plugin: *const clap_plugin) {
		#[cfg(windows)]
		if let Some(window) = &self.window {
			window.show();
		}

		if let Some(show) = self.gui().show {
			unsafe { show(plugin) };
		}

		self.visible = true;
	}

	fn hide(&mut self, plugin: *const clap_plugin) {
		if let Some(hide) = self.gui().hide {
			unsafe { hide(plugin) };
		}

		self.visible = false;
	}

	fn is_window_open(&self) -> bool {
		#[cfg(windows)]
		if let Some(window) = &self.window {
			return window.is_visible();
		}

		self.visible
	}

	#[cfg(windows)]
	fn resize(&self, width: u32, height: u32) {
		if let Some(window) = &self.window {
			window.set_client_size(width, height);
		}
	}

	#[cfg(not(windows))]
	fn resize(&self, _width: u32, _height: u32) {}

	fn destroy(self, plugin: *const clap_plugin) {
		if let Some(destroy) = self.gui().destroy {
			unsafe { destroy(plugin) };
		}
	}
}

#[derive(Debug)]
struct ClapInstance {
	plugin: *const clap_plugin,
	host: Box<HostShared>,
	_library: Arc<ClapLibrary>,
	name: String,
	role: PluginRole,
	inputs: u32,
	outputs: u32,
	sample_rate: f64,
	active: AtomicBool,
	processing: AtomicBool,
	owner: AtomicU64,
	editor: Mutex<Option<Editor>>,
}

unsafe impl Send for ClapInstance {}
unsafe impl Sync for ClapInstance {}

impl ClapInstance {
	fn plugin(&self) -> &clap_plugin {
		unsafe { &*self.plugin }
	}

	fn extension<T>(&self, id: &CStr) -> Option<&T> {
		let extension = self
			.plugin()
			.get_extension
			.map_or(ptr::null(), |get| unsafe { get(self.plugin, id.as_ptr()) });

		unsafe { extension.cast::<T>().as_ref() }
	}

	fn main_channels(&self, input: bool) -> u32 {
		let Some(ports) = self.extension::<clap_plugin_audio_ports>(CLAP_EXT_AUDIO_PORTS) else {
			return DEFAULT_CHANNELS;
		};
		let count = ports
			.count
			.map_or(0, |count| unsafe { count(self.plugin, input) });

		if count == 0 {
			return 0;
		}

		let mut info = unsafe { std::mem::zeroed::<clap_audio_port_info>() };
		let found = ports
			.get
			.is_some_and(|get| unsafe { get(self.plugin, 0, input, &mut info) });

		if found {
			info.channel_count
		} else {
			DEFAULT_CHANNELS
		}
	}

	fn activate(&self) -> bool {
		let activated = self.plugin().activate.is_some_and(|activate| unsafe {
			activate(self.plugin, self.sample_rate, 1, MAX_PROCESS_FRAMES as u32)
		});

		self.active.store(activated, Ordering::Release);

		activated
	}

	fn deactivate(&self) {
		if self.active.swap(false, Ordering::AcqRel)
			&& let Some(deactivate) = self.plugin().deactivate
		{
			unsafe { deactivate(self.plugin) };
		}
	}

	fn poll(&self) {
		if self.host.callback.swap(false, Ordering::AcqRel)
			&& let Some(on_main_thread) = self.plugin().on_main_thread
		{
			unsafe { on_main_thread(self.plugin) };
		}

		if self.host.restart.load(Ordering::Acquire) && !self.processing.load(Ordering::Acquire) {
			self.host.restart.store(false, Ordering::Release);
			self.deactivate();
			self.activate();
		}

		let mut editor = lock(&self.editor);

		if let Some(current) = editor.as_mut() {
			let size = self.host.resize.swap(0, Ordering::AcqRel);

			if size != 0 {
				current.resize((size >> 32) as u32, size as u32);
			}

			if current.visible && !current.is_window_open() {
				current.hide(self.plugin);
			}
		}

		if self.host.closed.swap(false, Ordering::AcqRel)
			&& let Some(closed) = editor.take()
		{
			closed.destroy(self.plugin);
		}
	}

	fn open_editor(&self) -> Result<(), String> {
		let mut editor = lock(&self.editor);

		if let Some(current) = editor.as_mut() {
			current.show(self.plugin);

			return Ok(());
		}

		let gui = self
			.extension::<clap_plugin_gui>(CLAP_EXT_GUI)
			.ok_or_else(|| format!("{} has no editor", self.name))?;
		let created = self.embedded_editor(gui).or_else(|| self.floating_editor(gui));
		let mut created = created.ok_or_else(|| format!("{} could not open its editor", self.name))?;

		created.show(self.plugin);
		*editor = Some(created);

		Ok(())
	}

	#[cfg(windows)]
	fn embedded_editor(&self, gui: &clap_plugin_gui) -> Option<Editor> {
		use clap_sys::ext::gui::{clap_window, clap_window_handle};

		let api = CLAP_WINDOW_API_WIN32;
		let supported = gui
			.is_api_supported
			.is_some_and(|supported| unsafe { supported(self.plugin, api.as_ptr(), false) });

		if !supported
			|| !gui
				.create
				.is_some_and(|create| unsafe { create(self.plugin, api.as_ptr(), false) })
		{
			return None;
		}

		let editor = Editor {
			gui,
			visible: false,
			window: None,
		};
		let (mut width, mut height) = (0_u32, 0_u32);
		let sized = gui
			.get_size
			.is_some_and(|get_size| unsafe { get_size(self.plugin, &mut width, &mut height) });
		let resizable = gui
			.can_resize
			.is_some_and(|can_resize| unsafe { can_resize(self.plugin) });
		let window = sized
			.then(|| super::window::EditorWindow::new(&self.name, width, height, resizable))
			.flatten();
		let Some(window) = window else {
			editor.destroy(self.plugin);

			return None;
		};
		let parent = clap_window {
			api: api.as_ptr(),
			specific: clap_window_handle {
				win32: window.handle(),
			},
		};

		if !gui
			.set_parent
			.is_some_and(|set_parent| unsafe { set_parent(self.plugin, &parent) })
		{
			editor.destroy(self.plugin);

			return None;
		}

		Some(Editor {
			window: Some(window),
			..editor
		})
	}

	#[cfg(not(windows))]
	fn embedded_editor(&self, _gui: &clap_plugin_gui) -> Option<Editor> {
		None
	}

	fn floating_editor(&self, gui: &clap_plugin_gui) -> Option<Editor> {
		let api = if cfg!(windows) {
			CLAP_WINDOW_API_WIN32
		} else if cfg!(target_vendor = "apple") {
			CLAP_WINDOW_API_COCOA
		} else {
			CLAP_WINDOW_API_X11
		};
		let supported = gui
			.is_api_supported
			.is_some_and(|supported| unsafe { supported(self.plugin, api.as_ptr(), true) });

		if !supported
			|| !gui
				.create
				.is_some_and(|create| unsafe { create(self.plugin, api.as_ptr(), true) })
		{
			return None;
		}

		if let (Some(suggest_title), Ok(title)) = (gui.suggest_title, CString::new(self.name.as_bytes())) {
			unsafe { suggest_title(self.plugin, title.as_ptr()) };
		}

		Some(Editor {
			gui,
			visible: false,
			#[cfg(windows)]
			window: None,
		})
	}
}

impl Drop for ClapInstance {
	fn drop(&mut self) {
		if let Some(editor) = lock(&self.editor).take() {
			editor.destroy(self.plugin);
		}

		if self.processing.swap(false, Ordering::AcqRel)
			&& let Some(stop) = self.plugin().stop_processing
		{
			unsafe { stop(self.plugin) };
		}

		self.deactivate();

		if let Some(destroy) = self.plugin().destroy {
			unsafe { destroy(self.plugin) };
		}
	}
}

#[derive(Clone, Debug)]
pub struct PluginInstance {
	inner: Arc<ClapInstance>,
}

impl PluginInstance {
	pub fn load(reference: &PluginReference, sample_rate: f32) -> Result<Self, PluginError> {
		if reference.format != PluginFormat::Clap {
			return Err(PluginError::Unsupported(reference.format.label()));
		}

		let library = ClapLibrary::open(&reference.path)?;
		let descriptor = library
			.descriptors()?
			.into_iter()
			.find(|descriptor| text(descriptor.id) == reference.id)
			.ok_or_else(|| PluginError::NotFound(reference.name.clone()))?;
		let plugin_role = role(descriptor);
		let factory = library.factory()?;
		let host = HostShared::new();
		let id = CString::new(reference.id.as_bytes())
			.map_err(|_| PluginError::NotFound(reference.name.clone()))?;
		let plugin = factory.create_plugin.map_or(ptr::null(), |create| unsafe {
			create(factory, &host.clap, id.as_ptr())
		});

		if plugin.is_null() {
			return Err(PluginError::Create(reference.name.clone()));
		}

		let mut instance = ClapInstance {
			plugin,
			host,
			_library: library,
			name: reference.name.clone(),
			role: plugin_role,
			inputs: DEFAULT_CHANNELS,
			outputs: DEFAULT_CHANNELS,
			sample_rate: f64::from(sample_rate),
			active: AtomicBool::new(false),
			processing: AtomicBool::new(false),
			owner: AtomicU64::new(NO_OWNER),
			editor: Mutex::new(None),
		};
		let initialized = instance
			.plugin()
			.init
			.is_some_and(|init| unsafe { init(instance.plugin) });

		if !initialized {
			return Err(PluginError::Create(reference.name.clone()));
		}

		instance.inputs = instance.main_channels(true);
		instance.outputs = instance.main_channels(false);

		if !instance.activate() {
			return Err(PluginError::Activate(reference.name.clone()));
		}

		let inner = Arc::new(instance);
		let mut instances = lock(&INSTANCES);
		instances.retain(|instance| instance.strong_count() > 0);
		instances.push(Arc::downgrade(&inner));

		Ok(Self { inner })
	}

	pub fn name(&self) -> &str {
		&self.inner.name
	}

	pub fn role(&self) -> PluginRole {
		self.inner.role
	}

	pub fn sample_rate(&self) -> f32 {
		self.inner.sample_rate as f32
	}

	pub fn has_editor(&self) -> bool {
		self.inner.extension::<clap_plugin_gui>(CLAP_EXT_GUI).is_some()
	}

	pub fn is_editor_open(&self) -> bool {
		lock(&self.inner.editor)
			.as_ref()
			.is_some_and(|editor| editor.visible)
	}

	pub fn open_editor(&self) -> Result<(), String> {
		self.inner.open_editor()
	}

	pub fn processor(&self) -> PluginProcessor {
		PluginProcessor {
			instance: Arc::clone(&self.inner),
			id: NEXT_PROCESSOR.fetch_add(1, Ordering::Relaxed),
			outputs: [vec![0.0; MAX_PROCESS_FRAMES], vec![0.0; MAX_PROCESS_FRAMES]],
			steady_time: 0,
		}
	}
}

pub fn poll_main_thread() {
	let instances: Vec<Arc<ClapInstance>> = {
		let mut instances = lock(&INSTANCES);
		instances.retain(|instance| instance.strong_count() > 0);
		instances.iter().filter_map(Weak::upgrade).collect()
	};

	for instance in instances {
		instance.poll();
	}
}

#[derive(Debug)]
pub struct PluginProcessor {
	instance: Arc<ClapInstance>,
	id: u64,
	outputs: [Vec<f32>; STEREO],
	steady_time: i64,
}

unsafe impl Send for PluginProcessor {}

impl PluginProcessor {
	pub fn name(&self) -> &str {
		&self.instance.name
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		let frames = left.len().min(right.len()).min(MAX_PROCESS_FRAMES);

		if frames == 0 || !self.claim() || !self.start() {
			return;
		}

		let instance = &*self.instance;
		let Some(process) = instance.plugin().process else {
			return;
		};
		let [out_left, out_right] = &mut self.outputs;
		let mut input_channels = [left.as_mut_ptr(), right.as_mut_ptr()];
		let mut output_channels = [out_left.as_mut_ptr(), out_right.as_mut_ptr()];
		let input = clap_audio_buffer {
			data32: input_channels.as_mut_ptr(),
			data64: ptr::null_mut(),
			channel_count: instance.inputs.min(STEREO as u32),
			latency: 0,
			constant_mask: 0,
		};
		let mut output = clap_audio_buffer {
			data32: output_channels.as_mut_ptr(),
			data64: ptr::null_mut(),
			channel_count: instance.outputs.min(STEREO as u32),
			latency: 0,
			constant_mask: 0,
		};
		let in_events = clap_input_events {
			ctx: ptr::null_mut(),
			size: Some(empty_events_size),
			get: Some(empty_events_get),
		};
		let out_events = clap_output_events {
			ctx: ptr::null_mut(),
			try_push: Some(discard_event),
		};
		let has_input = instance.inputs > 0;
		let has_output = instance.outputs > 0;
		let block = clap_process {
			steady_time: self.steady_time,
			frames_count: frames as u32,
			transport: ptr::null(),
			audio_inputs: if has_input { &input } else { ptr::null() },
			audio_outputs: if has_output { &mut output } else { ptr::null_mut() },
			audio_inputs_count: u32::from(has_input),
			audio_outputs_count: u32::from(has_output),
			in_events: &in_events,
			out_events: &out_events,
		};
		let status = unsafe { process(instance.plugin, &block) };

		self.steady_time += frames as i64;

		if status == CLAP_PROCESS_ERROR || !has_output {
			return;
		}

		let [out_left, out_right] = &self.outputs;
		let source_right = if instance.outputs >= STEREO as u32 {
			out_right
		} else {
			out_left
		};

		left[..frames].copy_from_slice(&out_left[..frames]);
		right[..frames].copy_from_slice(&source_right[..frames]);
	}

	pub fn retire(&mut self) {
		let instance = &*self.instance;

		if instance.owner.load(Ordering::Acquire) != self.id {
			return;
		}

		if instance.processing.swap(false, Ordering::AcqRel)
			&& let Some(stop) = instance.plugin().stop_processing
		{
			unsafe { stop(instance.plugin) };
		}

		instance.owner.store(NO_OWNER, Ordering::Release);
	}

	fn claim(&self) -> bool {
		let owner = &self.instance.owner;

		owner.load(Ordering::Acquire) == self.id
			|| owner
				.compare_exchange(NO_OWNER, self.id, Ordering::AcqRel, Ordering::Acquire)
				.is_ok()
	}

	fn start(&self) -> bool {
		let instance = &*self.instance;

		if instance.processing.load(Ordering::Acquire) {
			return true;
		}

		if !instance.active.load(Ordering::Acquire) {
			return false;
		}

		let started = instance
			.plugin()
			.start_processing
			.is_none_or(|start| unsafe { start(instance.plugin) });

		instance.processing.store(started, Ordering::Release);

		started
	}
}

impl Drop for PluginProcessor {
	fn drop(&mut self) {
		self.retire();
	}
}

fn role(descriptor: &clap_plugin_descriptor) -> PluginRole {
	let mut features = descriptor.features;
	let mut found = PluginRole::Other;

	while let Some(feature) = (!features.is_null())
		.then(|| unsafe { *features })
		.filter(|feature| !feature.is_null())
	{
		let feature = unsafe { CStr::from_ptr(feature) };

		if feature == CLAP_PLUGIN_FEATURE_INSTRUMENT {
			return PluginRole::Instrument;
		}

		if feature == CLAP_PLUGIN_FEATURE_AUDIO_EFFECT {
			found = PluginRole::Effect;
		}

		features = unsafe { features.add(1) };
	}

	found
}

fn text(value: *const c_char) -> String {
	if value.is_null() {
		return String::new();
	}

	unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
	mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

unsafe extern "C" fn host_get_extension(_host: *const clap_host, id: *const c_char) -> *const c_void {
	if !id.is_null() && unsafe { CStr::from_ptr(id) } == CLAP_EXT_GUI {
		return ptr::from_ref(&HOST_GUI).cast();
	}

	ptr::null()
}

unsafe extern "C" fn host_request_restart(host: *const clap_host) {
	if let Some(shared) = HostShared::from_host(host) {
		shared.restart.store(true, Ordering::Release);
	}
}

unsafe extern "C" fn host_request_process(_host: *const clap_host) {}

unsafe extern "C" fn host_request_callback(host: *const clap_host) {
	if let Some(shared) = HostShared::from_host(host) {
		shared.callback.store(true, Ordering::Release);
	}
}

unsafe extern "C" fn host_gui_hints_changed(_host: *const clap_host) {}

unsafe extern "C" fn host_gui_request_resize(host: *const clap_host, width: u32, height: u32) -> bool {
	let Some(shared) = HostShared::from_host(host) else {
		return false;
	};

	shared
		.resize
		.store((u64::from(width) << 32) | u64::from(height), Ordering::Release);

	true
}

unsafe extern "C" fn host_gui_request_show(_host: *const clap_host) -> bool {
	false
}

unsafe extern "C" fn host_gui_request_hide(_host: *const clap_host) -> bool {
	false
}

unsafe extern "C" fn host_gui_closed(host: *const clap_host, was_destroyed: bool) {
	if was_destroyed && let Some(shared) = HostShared::from_host(host) {
		shared.closed.store(true, Ordering::Release);
	}
}

unsafe extern "C" fn empty_events_size(_list: *const clap_input_events) -> u32 {
	0
}

unsafe extern "C" fn empty_events_get(
	_list: *const clap_input_events,
	_index: u32,
) -> *const clap_event_header {
	ptr::null()
}

unsafe extern "C" fn discard_event(
	_list: *const clap_output_events,
	_event: *const clap_event_header,
) -> bool {
	true
}
