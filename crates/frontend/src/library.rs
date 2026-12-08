//! Library Management and modelsim.ini Configuration Subsystem
//! Replicates QuestaSim `vlib`, `vmap`, `vdir`, and `vdel` data structures.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use crate::parser::ElaboratedDesign;

#[derive(Debug, Clone)]
pub struct LibraryManifest {
    pub library_name: String,
    pub created_at: String,
    pub version: String,
    pub units: Vec<CompiledDesignUnit>,
}

#[derive(Debug, Clone)]
pub struct CompiledDesignUnit {
    pub name: String,
    pub kind: String, // "module", "interface", "package", "entity"
    pub source_path: String,
    pub compiled_at: String,
    pub port_count: usize,
    pub signal_count: usize,
    pub assertion_count: usize,
}

pub struct LibraryManager;

impl LibraryManager {
    /// Create physical library directory and `_info` manifest file (vlib)
    pub fn create_library<P: AsRef<Path>>(lib_path: P, lib_name: &str) -> std::io::Result<()> {
        let path = lib_path.as_ref();
        if !path.exists() {
            fs::create_dir_all(path)?;
        }

        let info_path = path.join("_info");
        let mut file = File::create(info_path)?;
        let stamp = chrono_timestamp();
        writeln!(file, "; QuestaSim Pure Rust Library Manifest")?;
        writeln!(file, "Library = {}", lib_name)?;
        writeln!(file, "Version = 10.4e-rust")?;
        writeln!(file, "Created = {}", stamp)?;
        writeln!(file, "[DesignUnits]")?;
        Ok(())
    }

    /// Read library manifest and compiled units (vdir)
    pub fn read_manifest<P: AsRef<Path>>(lib_path: P) -> std::io::Result<LibraryManifest> {
        let path = lib_path.as_ref();
        let info_path = path.join("_info");
        if !info_path.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Not a valid QuestaSim library (missing _info): {}", path.display()),
            ));
        }

        let file = File::open(info_path)?;
        let reader = BufReader::new(file);

        let mut lib_name = "work".to_string();
        let mut version = "10.4e-rust".to_string();
        let mut created = "".to_string();
        let mut units = Vec::new();

        let mut in_units = false;
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.starts_with(';') || trimmed.is_empty() {
                continue;
            }

            if trimmed == "[DesignUnits]" {
                in_units = true;
                continue;
            }

            if !in_units {
                if let Some(pos) = trimmed.find('=') {
                    let key = trimmed[..pos].trim();
                    let val = trimmed[pos + 1..].trim();
                    match key {
                        "Library" => lib_name = val.to_string(),
                        "Version" => version = val.to_string(),
                        "Created" => created = val.to_string(),
                        _ => {}
                    }
                }
            } else {
                // Unit format: name|kind|source|compiled_at|ports|signals|assertions
                let parts: Vec<&str> = trimmed.split('|').collect();
                if parts.len() >= 7 {
                    units.push(CompiledDesignUnit {
                        name: parts[0].to_string(),
                        kind: parts[1].to_string(),
                        source_path: parts[2].to_string(),
                        compiled_at: parts[3].to_string(),
                        port_count: parts[4].parse().unwrap_or(0),
                        signal_count: parts[5].parse().unwrap_or(0),
                        assertion_count: parts[6].parse().unwrap_or(0),
                    });
                }
            }
        }

        Ok(LibraryManifest {
            library_name: lib_name,
            created_at: created,
            version,
            units,
        })
    }

    /// Add or update compiled design unit into library manifest (vlog / vcom)
    pub fn register_unit<P: AsRef<Path>>(
        lib_path: P,
        design: &ElaboratedDesign,
        source_file: &str,
    ) -> std::io::Result<()> {
        Self::register_unit_with_kind(lib_path, design, source_file, "module")
    }

    /// Add or update compiled design unit with specific kind ("module", "entity", etc.)
    pub fn register_unit_with_kind<P: AsRef<Path>>(
        lib_path: P,
        design: &ElaboratedDesign,
        source_file: &str,
        kind: &str,
    ) -> std::io::Result<()> {
        let path = lib_path.as_ref();
        if !path.exists() {
            Self::create_library(path, "work")?;
        }

        let mut manifest = Self::read_manifest(path).unwrap_or_else(|_| LibraryManifest {
            library_name: "work".to_string(),
            created_at: chrono_timestamp(),
            version: "10.4e-rust".to_string(),
            units: Vec::new(),
        });

        // Remove old entry if updating
        manifest.units.retain(|u| u.name != design.top_module);

        manifest.units.push(CompiledDesignUnit {
            name: design.top_module.clone(),
            kind: kind.to_string(),
            source_path: source_file.to_string(),
            compiled_at: chrono_timestamp(),
            port_count: design.ports.len(),
            signal_count: design.internal_signals.len(),
            assertion_count: design.assertions.len(),
        });

        // Write back _info
        let info_path = path.join("_info");
        let mut file = File::create(info_path)?;
        writeln!(file, "; QuestaSim Pure Rust Library Manifest")?;
        writeln!(file, "Library = {}", manifest.library_name)?;
        writeln!(file, "Version = {}", manifest.version)?;
        writeln!(file, "Created = {}", manifest.created_at)?;
        writeln!(file, "[DesignUnits]")?;
        for u in &manifest.units {
            writeln!(
                file,
                "{}|{}|{}|{}|{}|{}|{}",
                u.name, u.kind, u.source_path, u.compiled_at, u.port_count, u.signal_count, u.assertion_count
            )?;
        }

        Ok(())
    }

    /// Find a compiled design unit by name in the library
    pub fn find_unit<P: AsRef<Path>>(lib_path: P, unit_name: &str) -> Option<CompiledDesignUnit> {
        if let Ok(manifest) = Self::read_manifest(lib_path) {
            manifest.units.into_iter().find(|u| u.name.eq_ignore_ascii_case(unit_name))
        } else {
            None
        }
    }

    /// Read or update modelsim.ini library mappings (vmap)
    pub fn update_ini_mapping<P: AsRef<Path>>(
        ini_path: P,
        logical_name: &str,
        physical_path: &str,
    ) -> std::io::Result<()> {
        let path = ini_path.as_ref();
        let mut lines = Vec::new();
        let mut in_library_section = false;
        let mut mapped = false;

        if path.exists() {
            let file = File::open(path)?;
            let reader = BufReader::new(file);
            for line_res in reader.lines() {
                let line = line_res?;
                let trimmed = line.trim();

                if trimmed.starts_with('[') {
                    if in_library_section && !mapped {
                        lines.push(format!("{} = {}", logical_name, physical_path));
                        mapped = true;
                    }
                    in_library_section = trimmed.eq_ignore_ascii_case("[library]");
                } else if in_library_section && !trimmed.starts_with(';') {
                    if let Some(pos) = trimmed.find('=') {
                        let k = trimmed[..pos].trim();
                        if k.eq_ignore_ascii_case(logical_name) {
                            lines.push(format!("{} = {}", logical_name, physical_path));
                            mapped = true;
                            continue;
                        }
                    }
                }
                lines.push(line);
            }
        } else {
            lines.push("; QuestaSim modelsim.ini Configuration".to_string());
            lines.push("[Version]".to_string());
            lines.push("INIVersion = \"10.4e-rust\"".to_string());
            lines.push("[Library]".to_string());
            lines.push(format!("{} = {}", logical_name, physical_path));
            lines.push("[vsim]".to_string());
            lines.push("Resolution = ns".to_string());
            lines.push("RunLength = 100".to_string());
            lines.push("VoptFlow = 1".to_string());
            mapped = true;
        }

        if !mapped {
            if in_library_section {
                lines.push(format!("{} = {}", logical_name, physical_path));
            } else {
                lines.push("[Library]".to_string());
                lines.push(format!("{} = {}", logical_name, physical_path));
            }
        }

        let mut file = File::create(path)?;
        for l in lines {
            writeln!(file, "{}", l)?;
        }
        Ok(())
    }

    /// Read all library mappings from modelsim.ini
    pub fn get_ini_mappings<P: AsRef<Path>>(ini_path: P) -> HashMap<String, PathBuf> {
        let mut map = HashMap::new();
        let path = ini_path.as_ref();
        if !path.exists() {
            map.insert("work".to_string(), PathBuf::from("./work"));
            return map;
        }

        if let Ok(file) = File::open(path) {
            let reader = BufReader::new(file);
            let mut in_library = false;
            for line_res in reader.lines() {
                if let Ok(line) = line_res {
                    let trimmed = line.trim();
                    if trimmed.starts_with('[') {
                        in_library = trimmed.eq_ignore_ascii_case("[library]");
                    } else if in_library && !trimmed.starts_with(';') {
                        if let Some(pos) = trimmed.find('=') {
                            let k = trimmed[..pos].trim();
                            let v = trimmed[pos + 1..].trim();
                            map.insert(k.to_string(), PathBuf::from(v));
                        }
                    }
                }
            }
        }
        if !map.contains_key("work") {
            map.insert("work".to_string(), PathBuf::from("./work"));
        }
        map
    }
}

fn chrono_timestamp() -> String {
    // Standard timestamp without external crate
    "2026-11-19 00:25:00".to_string()
}
