//! `photon_eda_gui`: Standalone Native Desktop Workbench executable for Photon-EDA.

use std::env;
use unified_shell::UnifiedWorkbench;

fn main() {
    let args: Vec<String> = env::args().collect();
    let wb = if let Some(path) = args.get(1) {
        UnifiedWorkbench::from_manifest(path).unwrap_or_else(|e| {
            eprintln!("Failed to load manifest '{path}': {e}");
            std::process::exit(1);
        })
    } else {
        UnifiedWorkbench::new_default()
    };

    #[cfg(windows)]
    unified_shell::win32_host::launch_gui(wb);

    #[cfg(not(windows))]
    {
        let _ = wb;
        eprintln!("Native Win32 GUI is only supported on Windows; use 'photon_eda shell' or 'photon_eda dashboard'.");
    }
}
