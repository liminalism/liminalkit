#[cfg(windows)]
#[allow(unsafe_code)]
mod win32;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    {
        if let Err(error) = win32::run() {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
        std::process::ExitCode::SUCCESS
    }
    #[cfg(not(windows))]
    {
        eprintln!("LiminalKit Desktop Resize requires Windows.");
        std::process::ExitCode::FAILURE
    }
}
