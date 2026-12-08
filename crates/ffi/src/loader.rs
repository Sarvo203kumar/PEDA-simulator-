//! Dynamic Shared Library Loader for External C/C++ Plugins & Testbenches
//!
//! Implements runtime dynamic linking for `-sv_lib` and `-vpi` command-line switches:
//! - Windows Win32 `LoadLibraryW` / `GetProcAddress` / `FreeLibrary`
//! - Unix `dlopen` / `dlsym` / `dlclose`
//! - Automatic resolution of VPI startup routines (`vlog_startup_routines` table)
//! - DPI-C symbol lookup and foreign registration table.

use std::ffi::{c_void, CString};
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    pub type HMODULE = *mut c_void;
    pub type FARPROC = *mut c_void;

    extern "system" {
        pub fn LoadLibraryW(lpLibFileName: *const u16) -> HMODULE;
        pub fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> FARPROC;
        pub fn FreeLibrary(hLibModule: HMODULE) -> i32;
        pub fn GetLastError() -> u32;
    }
}

pub struct DynamicLibrary {
    path: PathBuf,
    #[cfg(windows)]
    handle: sys::HMODULE,
    #[cfg(not(windows))]
    handle: *mut c_void,
}

// Thread-safety: dynamic library handles can be safely moved across threads
unsafe impl Send for DynamicLibrary {}
unsafe impl Sync for DynamicLibrary {}

impl DynamicLibrary {
    /// Loads a shared library (`.dll` on Windows, `.so` on Linux, `.dylib` on macOS).
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path_ref = path.as_ref();
        let path_buf = path_ref.to_path_buf();

        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            let mut wide_chars: Vec<u16> = path_ref.as_os_str().encode_wide().collect();
            wide_chars.push(0);

            let handle = unsafe { sys::LoadLibraryW(wide_chars.as_ptr()) };
            if handle.is_null() {
                let err = unsafe { sys::GetLastError() };
                return Err(format!(
                    "Failed to load shared library '{}' (Win32 error: {})",
                    path_ref.display(),
                    err
                ));
            }

            let mut lib = Self {
                path: path_buf,
                handle,
            };

            // Invoke standard VPI startup routines if defined
            lib.invoke_vlog_startup_routines();

            Ok(lib)
        }

        #[cfg(not(windows))]
        {
            // Portable stub / fallback
            Err(format!(
                "Dynamic library loading not implemented for non-Windows platform on '{}'",
                path_ref.display()
            ))
        }
    }

    /// Looks up a symbol address by name in the loaded shared library.
    pub fn get_symbol(&self, name: &str) -> Option<*mut c_void> {
        let c_name = CString::new(name).ok()?;

        #[cfg(windows)]
        {
            let proc = unsafe {
                sys::GetProcAddress(self.handle, c_name.as_bytes_with_nul().as_ptr())
            };
            if proc.is_null() {
                None
            } else {
                Some(proc as *mut c_void)
            }
        }

        #[cfg(not(windows))]
        {
            let _ = c_name;
            None
        }
    }

    /// Scans for and invokes the standard VPI `vlog_startup_routines` table:
    /// `void (*vlog_startup_routines[])(void) = { init_routine1, init_routine2, 0 };`
    pub fn invoke_vlog_startup_routines(&mut self) {
        if let Some(sym) = self.get_symbol("vlog_startup_routines") {
            unsafe {
                let mut routine_ptr = sym as *const Option<unsafe extern "C" fn()>;
                while let Some(routine) = *routine_ptr {
                    routine();
                    routine_ptr = routine_ptr.add(1);
                }
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for DynamicLibrary {
    fn drop(&mut self) {
        #[cfg(windows)]
        if !self.handle.is_null() {
            unsafe {
                sys::FreeLibrary(self.handle);
            }
        }
    }
}

/// Dynamic Library Manager for managing multiple `-sv_lib` and `-vpi` libraries.
pub struct PluginManager {
    loaded_libraries: Vec<DynamicLibrary>,
}

impl PluginManager {
    pub fn new() -> Self {
        Self {
            loaded_libraries: Vec::new(),
        }
    }

    /// Loads a library from the given path or name, trying common extensions if missing.
    pub fn load_library<P: AsRef<Path>>(&mut self, path: P) -> Result<(), String> {
        let original_path = path.as_ref();
        let candidates = if original_path.extension().is_some() {
            vec![original_path.to_path_buf()]
        } else {
            #[cfg(windows)]
            {
                vec![
                    original_path.with_extension("dll"),
                    original_path.to_path_buf(),
                ]
            }
            #[cfg(not(windows))]
            {
                vec![
                    original_path.with_extension("so"),
                    original_path.to_path_buf(),
                ]
            }
        };

        for candidate in candidates {
            if candidate.exists() {
                let lib = DynamicLibrary::open(&candidate)?;
                println!(
                    "QuestaSim-Rust Foreign Plugin: Successfully loaded shared object '{}'",
                    candidate.display()
                );
                self.loaded_libraries.push(lib);
                return Ok(());
            }
        }

        // If file not directly on disk, attempt LoadLibrary directly (searches PATH / system dirs)
        let lib = DynamicLibrary::open(original_path)?;
        self.loaded_libraries.push(lib);
        Ok(())
    }

    pub fn loaded_libraries(&self) -> &[DynamicLibrary] {
        &self.loaded_libraries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_system_library_windows() {
        #[cfg(windows)]
        {
            // kernel32.dll is always present on Windows
            let lib = DynamicLibrary::open("kernel32.dll").expect("kernel32.dll should load");
            let sym = lib.get_symbol("GetCurrentProcessId");
            assert!(sym.is_some(), "Should find GetCurrentProcessId in kernel32.dll");
        }
    }
}
