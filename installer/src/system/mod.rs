#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{register, unregister};
#[cfg(target_os = "macos")]
pub use macos::{register, unregister};
#[cfg(unix)]
pub use unix::{is_running, launch, link_launcher, make_executable, remove_install_dir};
#[cfg(windows)]
pub use windows::{
	is_running, launch, link_launcher, make_executable, register, remove_install_dir, unregister,
};
