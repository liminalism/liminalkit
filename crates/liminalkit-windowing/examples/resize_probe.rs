//! Compare native and compatibility hosts using the same Win32 resize requests.

#[cfg(windows)]
#[allow(unsafe_code)]
#[path = "resize_probe/windows.rs"]
mod windows;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The desktop resize probe requires Windows.");
}
