#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;
use std::sync::Once;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
	AdjustWindowRectEx, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, IDC_ARROW,
	IsWindowVisible, LoadCursorW, RegisterClassExW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE,
	SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, WINDOW_STYLE, WM_CLOSE, WNDCLASSEXW,
	WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_THICKFRAME,
};

const CLASS_NAME: &str = "ResonaPluginEditor";

static REGISTER: Once = Once::new();

#[derive(Debug)]
pub struct EditorWindow {
	hwnd: HWND,
	style: WINDOW_STYLE,
}

impl EditorWindow {
	pub fn new(title: &str, width: u32, height: u32, resizable: bool) -> Option<Self> {
		let instance = unsafe { GetModuleHandleW(ptr::null()) };
		let class = wide(CLASS_NAME);

		REGISTER.call_once(|| {
			let description = WNDCLASSEXW {
				cbSize: size_of::<WNDCLASSEXW>() as u32,
				style: 0,
				lpfnWndProc: Some(window_proc),
				cbClsExtra: 0,
				cbWndExtra: 0,
				hInstance: instance,
				hIcon: ptr::null_mut(),
				hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
				hbrBackground: ptr::null_mut(),
				lpszMenuName: ptr::null(),
				lpszClassName: class.as_ptr(),
				hIconSm: ptr::null_mut(),
			};

			unsafe { RegisterClassExW(&description) };
		});

		let resize = if resizable {
			WS_THICKFRAME | WS_MAXIMIZEBOX
		} else {
			0
		};
		let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | resize;
		let (outer_width, outer_height) = outer_size(style, width, height);
		let title = wide(title);
		let hwnd = unsafe {
			CreateWindowExW(
				0,
				class.as_ptr(),
				title.as_ptr(),
				style,
				CW_USEDEFAULT,
				CW_USEDEFAULT,
				outer_width,
				outer_height,
				ptr::null_mut(),
				ptr::null_mut(),
				instance,
				ptr::null(),
			)
		};

		(!hwnd.is_null()).then_some(Self { hwnd, style })
	}

	pub fn handle(&self) -> *mut c_void {
		self.hwnd
	}

	pub fn show(&self) {
		unsafe {
			ShowWindow(self.hwnd, SW_SHOW);
			SetForegroundWindow(self.hwnd);
		}
	}

	pub fn is_visible(&self) -> bool {
		unsafe { IsWindowVisible(self.hwnd) != 0 }
	}

	pub fn set_client_size(&self, width: u32, height: u32) {
		let (outer_width, outer_height) = outer_size(self.style, width, height);

		unsafe {
			SetWindowPos(
				self.hwnd,
				ptr::null_mut(),
				0,
				0,
				outer_width,
				outer_height,
				SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
			);
		}
	}
}

impl Drop for EditorWindow {
	fn drop(&mut self) {
		unsafe { DestroyWindow(self.hwnd) };
	}
}

fn outer_size(style: WINDOW_STYLE, width: u32, height: u32) -> (i32, i32) {
	let mut rect = RECT {
		left: 0,
		top: 0,
		right: width as i32,
		bottom: height as i32,
	};

	unsafe { AdjustWindowRectEx(&mut rect, style, 0, 0) };

	(rect.right - rect.left, rect.bottom - rect.top)
}

fn wide(text: &str) -> Vec<u16> {
	text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
	if message == WM_CLOSE {
		unsafe { ShowWindow(hwnd, SW_HIDE) };

		return 0;
	}

	unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
