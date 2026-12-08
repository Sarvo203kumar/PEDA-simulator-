//! Zero-dependency TOML & JSON manifest parser for `photon_eda.toml`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMetadata {
    pub name: String,
    pub version: String,
    pub description: String,
}

impl Default for ProjectMetadata {
    fn default() -> Self {
        Self {
            name: "untitled_photon_eda".to_string(),
            version: "0.1.0".to_string(),
            description: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HdlConfig {
    pub top_module: String,
    pub sources: Vec<String>,
    pub work_library: String,
    pub timescale: String,
    pub max_delta: u32,
    pub max_active: u64,
}

impl Default for HdlConfig {
    fn default() -> Self {
        Self {
            top_module: "top".to_string(),
            sources: Vec::new(),
            work_library: "work".to_string(),
            timescale: "1ns/1ps".to_string(),
            max_delta: 10_000,
            max_active: 100_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotonicConfig {
    pub circuit: String,
    pub pdk: String,
    pub target_wavelength_nm: f64,
    pub num_modes: usize,
    pub heater_p_pi_w: f64,
    pub heater_resistance_ohm: f64,
    pub dac_bits: u8,
    pub dac_vref_v: f64,
}

impl Default for PhotonicConfig {
    fn default() -> Self {
        Self {
            circuit: String::new(),
            pdk: "aim_photonics_220nm".to_string(),
            target_wavelength_nm: 1550.0,
            num_modes: 4,
            heater_p_pi_w: 0.020,
            heater_resistance_ohm: 100.0,
            dac_bits: 16,
            dac_vref_v: 5.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PhysicalConfig {
    pub gdsii_output: String,
    pub oasis_output: String,
    pub drc_rules: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CouplingModeSpec {
    EventDriven,
    PeriodicLockstep,
    PostSimulation,
}

impl Default for CouplingModeSpec {
    fn default() -> Self {
        Self::EventDriven
    }
}

impl CouplingModeSpec {
    pub fn from_str_loose(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "event_driven" | "eventdriven" | "event" => Ok(Self::EventDriven),
            "periodic_lockstep" | "periodiclockstep" | "lockstep" => Ok(Self::PeriodicLockstep),
            "post_simulation" | "postsimulation" | "post" => Ok(Self::PostSimulation),
            other => Err(format!("Unknown coupling_mode '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingDirection {
    HdlToPhotonic,
    PhotonicToHdl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeBindingSpec {
    pub hdl_net: String,
    pub direction: BindingDirection,
    pub photonic_heater: Option<usize>,
    pub photonic_detector: Option<usize>,
    pub dac_bits: Option<u8>,
    pub v_ref: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeConfig {
    pub coupling_mode: CouplingModeSpec,
    pub interval_fs: u64,
    pub thermal_crosstalk_coeff: f64,
    pub detector_efficiency: f64,
    pub detector_dark_prob: f64,
    pub bindings: Vec<BridgeBindingSpec>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            coupling_mode: CouplingModeSpec::EventDriven,
            interval_fs: 1_000_000, // 1 ns
            thermal_crosstalk_coeff: 0.05,
            detector_efficiency: 0.95,
            detector_dark_prob: 1e-6,
            bindings: Vec::new(),
        }
    }
}

/// Complete unified project configuration linking HDL, Photonic, Physical, and Bridge domains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PhotonEdaProject {
    pub project: ProjectMetadata,
    pub hdl: HdlConfig,
    pub photonic: PhotonicConfig,
    pub physical: PhysicalConfig,
    pub bridge: BridgeConfig,
}

impl PhotonEdaProject {
    /// Load from either `.toml` or `.json` file based on extension.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let path_ref = path.as_ref();
        let content = fs::read_to_string(path_ref)
            .map_err(|e| format!("Failed to read '{}': {e}", path_ref.display()))?;
        let ext = path_ref
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "json" {
            Self::from_json_str(&content)
        } else {
            Self::from_toml_str(&content)
        }
    }

    pub fn from_json_str(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("JSON manifest parse error: {e}"))
    }

    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("JSON serialize error: {e}"))
    }

    /// Parses a clean subset of TOML (sections, key=value, string/int/float/bool,
    /// single-line or multi-line string arrays, and inline table arrays `[{ ... }]` or `[[bridge.bindings]]`).
    pub fn from_toml_str(input: &str) -> Result<Self, String> {
        let mut proj = Self::default();
        let mut section = String::new();
        let mut current_binding: Option<HashMap<String, String>> = None;

        let logical_lines = coalesce_toml_lines(input)?;

        for (line_no, raw_line) in logical_lines {
            let line = strip_toml_comment(&raw_line).trim().to_string();
            if line.is_empty() {
                continue;
            }

            if line.starts_with("[[") && line.ends_with("]]") {
                if let Some(b) = current_binding.take() {
                    proj.bridge.bindings.push(parse_binding_map(&b)?);
                }
                let sec = line[2..line.len() - 2].trim().to_string();
                if sec != "bridge.bindings" {
                    return Err(format!("Line {line_no}: Unsupported array-of-tables '[[{sec}]]'"));
                }
                section = sec;
                current_binding = Some(HashMap::new());
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                if let Some(b) = current_binding.take() {
                    proj.bridge.bindings.push(parse_binding_map(&b)?);
                }
                section = line[1..line.len() - 1].trim().to_string();
                continue;
            }

            let eq_idx = find_top_level_char(&line, '=')
                .ok_or_else(|| format!("Line {line_no}: Expected 'key = value', got '{line}'"))?;
            let key = line[..eq_idx].trim();
            let val = line[eq_idx + 1..].trim();

            if section == "bridge.bindings" {
                if let Some(ref mut map) = current_binding {
                    map.insert(key.to_string(), val.to_string());
                }
                continue;
            }

            match (section.as_str(), key) {
                ("project", "name") => proj.project.name = parse_toml_string(val)?,
                ("project", "version") => proj.project.version = parse_toml_string(val)?,
                ("project", "description") => proj.project.description = parse_toml_string(val)?,

                ("hdl", "top_module") => proj.hdl.top_module = parse_toml_string(val)?,
                ("hdl", "sources") => proj.hdl.sources = parse_toml_string_array(val)?,
                ("hdl", "work_library") => proj.hdl.work_library = parse_toml_string(val)?,
                ("hdl", "timescale") => proj.hdl.timescale = parse_toml_string(val)?,
                ("hdl", "max_delta") => proj.hdl.max_delta = parse_toml_u64(val)? as u32,
                ("hdl", "max_active") => proj.hdl.max_active = parse_toml_u64(val)?,

                ("photonic", "circuit") => proj.photonic.circuit = parse_toml_string(val)?,
                ("photonic", "pdk") => proj.photonic.pdk = parse_toml_string(val)?,
                ("photonic", "target_wavelength_nm") => proj.photonic.target_wavelength_nm = parse_toml_f64(val)?,
                ("photonic", "num_modes") => proj.photonic.num_modes = parse_toml_u64(val)? as usize,
                ("photonic", "heater_p_pi_w") => proj.photonic.heater_p_pi_w = parse_toml_f64(val)?,
                ("photonic", "heater_resistance_ohm") => proj.photonic.heater_resistance_ohm = parse_toml_f64(val)?,
                ("photonic", "dac_bits") => proj.photonic.dac_bits = parse_toml_u64(val)? as u8,
                ("photonic", "dac_vref_v") => proj.photonic.dac_vref_v = parse_toml_f64(val)?,

                ("physical", "gdsii_output") => proj.physical.gdsii_output = parse_toml_string(val)?,
                ("physical", "oasis_output") => proj.physical.oasis_output = parse_toml_string(val)?,
                ("physical", "drc_rules") => proj.physical.drc_rules = parse_toml_string(val)?,

                ("bridge", "coupling_mode") => {
                    let s = parse_toml_string(val)?;
                    proj.bridge.coupling_mode = CouplingModeSpec::from_str_loose(&s)?;
                }
                ("bridge", "interval_fs") => proj.bridge.interval_fs = parse_toml_u64(val)?,
                ("bridge", "thermal_crosstalk_coeff") => proj.bridge.thermal_crosstalk_coeff = parse_toml_f64(val)?,
                ("bridge", "detector_efficiency") => proj.bridge.detector_efficiency = parse_toml_f64(val)?,
                ("bridge", "detector_dark_prob") => proj.bridge.detector_dark_prob = parse_toml_f64(val)?,
                ("bridge", "bindings") => {
                    let items = parse_inline_table_array(val)?;
                    for map in items {
                        proj.bridge.bindings.push(parse_binding_map(&map)?);
                    }
                }
                (sec, k) => {
                    return Err(format!("Line {line_no}: Unknown manifest key '[{sec}].{k}'"));
                }
            }
        }

        if let Some(b) = current_binding.take() {
            proj.bridge.bindings.push(parse_binding_map(&b)?);
        }

        proj.validate()?;
        Ok(proj)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.project.name.trim().is_empty() {
            return Err("project.name cannot be empty".into());
        }
        if self.hdl.top_module.trim().is_empty() {
            return Err("hdl.top_module cannot be empty".into());
        }
        if self.photonic.num_modes == 0 {
            return Err("photonic.num_modes must be >= 1".into());
        }
        if self.photonic.dac_bits == 0 || self.photonic.dac_bits > 32 {
            return Err("photonic.dac_bits must be in 1..=32".into());
        }
        for (idx, b) in self.bridge.bindings.iter().enumerate() {
            if b.hdl_net.trim().is_empty() {
                return Err(format!("bridge.bindings[{idx}].hdl_net cannot be empty"));
            }
            match b.direction {
                BindingDirection::HdlToPhotonic if b.photonic_heater.is_none() => {
                    return Err(format!(
                        "bridge.bindings[{idx}] ({}) is HdlToPhotonic but missing photonic_heater",
                        b.hdl_net
                    ));
                }
                BindingDirection::PhotonicToHdl if b.photonic_detector.is_none() => {
                    return Err(format!(
                        "bridge.bindings[{idx}] ({}) is PhotonicToHdl but missing photonic_detector",
                        b.hdl_net
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Serialize manifest back to canonical TOML string.
    pub fn to_toml_string(&self) -> String {
        let mut out = String::new();
        out.push_str("[project]\n");
        out.push_str(&format!("name = {:?}\n", self.project.name));
        out.push_str(&format!("version = {:?}\n", self.project.version));
        out.push_str(&format!("description = {:?}\n\n", self.project.description));

        out.push_str("[hdl]\n");
        out.push_str(&format!("top_module = {:?}\n", self.hdl.top_module));
        let sources_fmt: Vec<String> = self.hdl.sources.iter().map(|s| format!("{s:?}")).collect();
        out.push_str(&format!("sources = [{}]\n", sources_fmt.join(", ")));
        out.push_str(&format!("work_library = {:?}\n", self.hdl.work_library));
        out.push_str(&format!("timescale = {:?}\n", self.hdl.timescale));
        out.push_str(&format!("max_delta = {}\n", self.hdl.max_delta));
        out.push_str(&format!("max_active = {}\n\n", self.hdl.max_active));

        out.push_str("[photonic]\n");
        out.push_str(&format!("circuit = {:?}\n", self.photonic.circuit));
        out.push_str(&format!("pdk = {:?}\n", self.photonic.pdk));
        out.push_str(&format!("target_wavelength_nm = {}\n", self.photonic.target_wavelength_nm));
        out.push_str(&format!("num_modes = {}\n", self.photonic.num_modes));
        out.push_str(&format!("heater_p_pi_w = {}\n", self.photonic.heater_p_pi_w));
        out.push_str(&format!("heater_resistance_ohm = {}\n", self.photonic.heater_resistance_ohm));
        out.push_str(&format!("dac_bits = {}\n", self.photonic.dac_bits));
        out.push_str(&format!("dac_vref_v = {}\n\n", self.photonic.dac_vref_v));

        out.push_str("[physical]\n");
        out.push_str(&format!("gdsii_output = {:?}\n", self.physical.gdsii_output));
        out.push_str(&format!("oasis_output = {:?}\n", self.physical.oasis_output));
        out.push_str(&format!("drc_rules = {:?}\n\n", self.physical.drc_rules));

        let mode_str = match self.bridge.coupling_mode {
            CouplingModeSpec::EventDriven => "event_driven",
            CouplingModeSpec::PeriodicLockstep => "periodic_lockstep",
            CouplingModeSpec::PostSimulation => "post_simulation",
        };
        out.push_str("[bridge]\n");
        out.push_str(&format!("coupling_mode = {:?}\n", mode_str));
        out.push_str(&format!("interval_fs = {}\n", self.bridge.interval_fs));
        out.push_str(&format!(
            "thermal_crosstalk_coeff = {}\n",
            self.bridge.thermal_crosstalk_coeff
        ));
        out.push_str(&format!("detector_efficiency = {}\n", self.bridge.detector_efficiency));
        out.push_str(&format!("detector_dark_prob = {}\n", self.bridge.detector_dark_prob));

        for b in &self.bridge.bindings {
            out.push_str("\n[[bridge.bindings]]\n");
            out.push_str(&format!("hdl_net = {:?}\n", b.hdl_net));
            if let Some(h) = b.photonic_heater {
                out.push_str(&format!("photonic_heater = {h}\n"));
            }
            if let Some(d) = b.photonic_detector {
                out.push_str(&format!("photonic_detector = {d}\n"));
            }
            if let Some(bits) = b.dac_bits {
                out.push_str(&format!("dac_bits = {bits}\n"));
            }
            if let Some(vref) = b.v_ref {
                out.push_str(&format!("v_ref = {vref}\n"));
            }
        }
        out
    }
}

fn coalesce_toml_lines(input: &str) -> Result<Vec<(usize, String)>, String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut start_line = 1;
    let mut bracket_depth: i32 = 0;

    for (idx, raw) in input.lines().enumerate() {
        let line_no = idx + 1;
        let stripped = strip_toml_comment(raw);
        if buf.is_empty() {
            start_line = line_no;
        } else {
            buf.push(' ');
        }
        buf.push_str(stripped.trim());

        bracket_depth += bracket_delta(stripped);
        if bracket_depth < 0 {
            return Err(format!("Line {line_no}: Unmatched closing bracket ']'"));
        }
        if bracket_depth == 0 {
            if !buf.trim().is_empty() {
                out.push((start_line, buf.clone()));
            }
            buf.clear();
        }
    }

    if bracket_depth != 0 {
        return Err("Unclosed '[' array in TOML manifest".to_string());
    }
    if !buf.trim().is_empty() {
        out.push((start_line, buf));
    }
    Ok(out)
}

fn bracket_delta(s: &str) -> i32 {
    let mut in_quotes = false;
    let mut quote_char = '"';
    let mut escaped = false;
    let mut delta = 0;
    for ch in s.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' && quote_char == '"' {
                escaped = true;
            } else if ch == quote_char {
                in_quotes = false;
            }
        } else {
            match ch {
                '"' | '\'' => {
                    in_quotes = true;
                    quote_char = ch;
                }
                '[' => delta += 1,
                ']' => delta -= 1,
                _ => {}
            }
        }
    }
    delta
}

fn strip_toml_comment(s: &str) -> &str {
    let mut in_quotes = false;
    let mut quote_char = '"';
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' && quote_char == '"' {
                escaped = true;
            } else if ch == quote_char {
                in_quotes = false;
            }
        } else if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
        } else if ch == '#' {
            return &s[..idx];
        }
    }
    s
}

fn find_top_level_char(s: &str, target: char) -> Option<usize> {
    let mut in_quotes = false;
    let mut quote_char = '"';
    let mut escaped = false;
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    for (idx, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' && quote_char == '"' {
                escaped = true;
            } else if ch == quote_char {
                in_quotes = false;
            }
        } else {
            match ch {
                '"' | '\'' => {
                    in_quotes = true;
                    quote_char = ch;
                }
                '{' => brace_depth += 1,
                '}' => brace_depth -= 1,
                '[' => bracket_depth += 1,
                ']' => bracket_depth -= 1,
                c if c == target && brace_depth == 0 && bracket_depth == 0 => return Some(idx),
                _ => {}
            }
        }
    }
    None
}

fn split_top_level(s: &str, delim: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = s;
    while let Some(idx) = find_top_level_char(rest, delim) {
        let head = rest[..idx].trim();
        if !head.is_empty() {
            parts.push(head.to_string());
        }
        rest = &rest[idx + delim.len_utf8()..];
    }
    let tail = rest.trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }
    parts
}

fn parse_toml_string(val: &str) -> Result<String, String> {
    let v = val.trim();
    if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
    {
        Ok(v[1..v.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\"))
    } else {
        Err(format!("Expected quoted TOML string, got '{val}'"))
    }
}

fn parse_toml_u64(val: &str) -> Result<u64, String> {
    val.trim()
        .replace('_', "")
        .parse::<u64>()
        .map_err(|e| format!("Expected unsigned integer, got '{val}': {e}"))
}

fn parse_toml_f64(val: &str) -> Result<f64, String> {
    val.trim()
        .replace('_', "")
        .parse::<f64>()
        .map_err(|e| format!("Expected float, got '{val}': {e}"))
}

fn parse_toml_string_array(val: &str) -> Result<Vec<String>, String> {
    let v = val.trim();
    if !v.starts_with('[') || !v.ends_with(']') {
        return Err(format!("Expected TOML array, got '{val}'"));
    }
    let inner = v[1..v.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    split_top_level(inner, ',')
        .into_iter()
        .map(|item| parse_toml_string(&item))
        .collect()
}

fn parse_inline_table_array(val: &str) -> Result<Vec<HashMap<String, String>>, String> {
    let v = val.trim();
    if !v.starts_with('[') || !v.ends_with(']') {
        return Err(format!("Expected TOML array of inline tables, got '{val}'"));
    }
    let inner = v[1..v.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut tables = Vec::new();
    for item in split_top_level(inner, ',') {
        let t = item.trim();
        if !t.starts_with('{') || !t.ends_with('}') {
            return Err(format!("Expected inline table '{{ ... }}', got '{t}'"));
        }
        let body = t[1..t.len() - 1].trim();
        let mut map = HashMap::new();
        for kv in split_top_level(body, ',') {
            let eq = find_top_level_char(&kv, '=')
                .ok_or_else(|| format!("Expected 'k = v' in inline table, got '{kv}'"))?;
            let k = kv[..eq].trim().to_string();
            let v = kv[eq + 1..].trim().to_string();
            map.insert(k, v);
        }
        tables.push(map);
    }
    Ok(tables)
}

fn parse_binding_map(map: &HashMap<String, String>) -> Result<BridgeBindingSpec, String> {
    let hdl_net = map
        .get("hdl_net")
        .ok_or_else(|| "Binding missing 'hdl_net'".to_string())
        .and_then(|s| parse_toml_string(s))?;

    let photonic_heater = match map.get("photonic_heater") {
        Some(v) => Some(parse_toml_u64(v)? as usize),
        None => None,
    };
    let photonic_detector = match map.get("photonic_detector") {
        Some(v) => Some(parse_toml_u64(v)? as usize),
        None => None,
    };
    let dac_bits = match map.get("dac_bits") {
        Some(v) => Some(parse_toml_u64(v)? as u8),
        None => None,
    };
    let v_ref = match map.get("v_ref") {
        Some(v) => Some(parse_toml_f64(v)?),
        None => None,
    };

    let direction = if let Some(dir_raw) = map.get("direction") {
        let s = parse_toml_string(dir_raw)?;
        match s.trim().to_ascii_lowercase().as_str() {
            "hdl_to_photonic" | "hdltophotonic" => BindingDirection::HdlToPhotonic,
            "photonic_to_hdl" | "photonictohdl" => BindingDirection::PhotonicToHdl,
            other => return Err(format!("Unknown binding direction '{other}'")),
        }
    } else if photonic_heater.is_some() {
        BindingDirection::HdlToPhotonic
    } else if photonic_detector.is_some() {
        BindingDirection::PhotonicToHdl
    } else {
        return Err(format!(
            "Binding for '{hdl_net}' must specify either 'photonic_heater' or 'photonic_detector'"
        ));
    };

    Ok(BridgeBindingSpec {
        hdl_net,
        direction,
        photonic_heater,
        photonic_detector,
        dac_bits,
        v_ref,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_unified_toml_manifest() {
        let toml = r#"
[project]
name = "photonic_qpu_v1"
description = "4-mode photonic QPU with CMOS DAC driver"

[hdl]
top_module = "dac_driver_top"
sources = ["src/dac_driver.sv", "src/spi_controller.sv"]
work_library = "work"

[photonic]
circuit = "circuits/4mode_mzi_mesh.json"
pdk = "aim_photonics_220nm"
target_wavelength_nm = 1550.0
num_modes = 4

[physical]
gdsii_output = "output/photonic_qpu.gds"
oasis_output = "output/photonic_qpu.oas"
drc_rules = "pdk/aim_drc.rules"

[bridge]
coupling_mode = "event_driven"
bindings = [
    { hdl_net = "dac_driver_top.heater_dac_0", photonic_heater = 0 },
    { hdl_net = "dac_driver_top.heater_dac_1", photonic_heater = 1 },
    { hdl_net = "dac_driver_top.det_in_0", photonic_detector = 0 },
]
"#;

        let proj = PhotonEdaProject::from_toml_str(toml).expect("valid TOML");
        assert_eq!(proj.project.name, "photonic_qpu_v1");
        assert_eq!(proj.hdl.top_module, "dac_driver_top");
        assert_eq!(proj.hdl.sources.len(), 2);
        assert_eq!(proj.photonic.num_modes, 4);
        assert_eq!(proj.bridge.coupling_mode, CouplingModeSpec::EventDriven);
        assert_eq!(proj.bridge.bindings.len(), 3);
        assert_eq!(proj.bridge.bindings[0].direction, BindingDirection::HdlToPhotonic);
        assert_eq!(proj.bridge.bindings[2].direction, BindingDirection::PhotonicToHdl);

        // Round-trip via to_toml_string
        let regenerated = proj.to_toml_string();
        let reparsed = PhotonEdaProject::from_toml_str(&regenerated).expect("round-trip");
        assert_eq!(proj, reparsed);
    }
}
