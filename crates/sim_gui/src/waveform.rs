//! Waveform trace storage, binary search lookups, dual-cursor math, radix formatting,
//! and Analog/Mixed-Signal (AMS) continuous waveform & eye diagram extension for QuestaSim.

#![allow(dead_code)]

use sim_core::logic4::Logic4Val;

pub const FS_PER_PS: u64 = 1_000;
pub const FS_PER_NS: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalRadix {
    Hexadecimal,
    Decimal,
    Binary,
    Ascii,
}

impl SignalRadix {
    pub fn name(&self) -> &'static str {
        match self {
            SignalRadix::Hexadecimal => "Hex",
            SignalRadix::Decimal => "Dec",
            SignalRadix::Binary => "Bin",
            SignalRadix::Ascii => "ASCII",
        }
    }
}

/// Signal classification kind
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    DigitalScalar,
    DigitalBus,
    AnalogContinuous,
    EyeDiagram,
}

/// Analog interpolation mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogInterpolation {
    Linear,
    Staircase,
    Spline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveformTransition {
    pub timestamp_fs: u64,
    pub delta_cycle: u32,
    pub value: Logic4Val,
}

/// Real-valued continuous transition for Analog/Mixed-Signal (AMS) simulation
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogTransition {
    pub timestamp_fs: u64,
    pub value: f64,
}

/// Configuration and sample storage for Analog/Mixed-Signal traces
#[derive(Debug, Clone)]
pub struct AnalogConfig {
    pub min_val: f64,
    pub max_val: f64,
    pub unit: String,
    pub interpolation: AnalogInterpolation,
    pub color_rgb: u32,
    pub samples: Vec<AnalogTransition>,
    pub ui_period_fs: Option<u64>, // For Eye Diagram rendering
}

impl AnalogConfig {
    pub fn new(min_val: f64, max_val: f64, unit: &str, color_rgb: u32) -> Self {
        Self {
            min_val,
            max_val,
            unit: unit.to_string(),
            interpolation: AnalogInterpolation::Linear,
            color_rgb,
            samples: Vec::with_capacity(2048),
            ui_period_fs: None,
        }
    }

    pub fn append(&mut self, timestamp_fs: u64, value: f64) {
        if let Some(last) = self.samples.last() {
            if last.timestamp_fs == timestamp_fs && (last.value - value).abs() < 1e-12 {
                return;
            }
        }
        self.samples.push(AnalogTransition { timestamp_fs, value });
        if value < self.min_val {
            self.min_val = value;
        }
        if value > self.max_val {
            self.max_val = value;
        }
    }

    pub fn value_at(&self, cursor_time_fs: u64) -> f64 {
        if self.samples.is_empty() {
            return 0.0;
        }
        if cursor_time_fs <= self.samples[0].timestamp_fs {
            return self.samples[0].value;
        }
        if cursor_time_fs >= self.samples.last().unwrap().timestamp_fs {
            return self.samples.last().unwrap().value;
        }

        let partition = |t: &AnalogTransition| t.timestamp_fs <= cursor_time_fs;
        let idx = self.samples.partition_point(partition);

        if idx == 0 {
            return self.samples[0].value;
        }
        if idx >= self.samples.len() {
            return self.samples.last().unwrap().value;
        }

        let prev = &self.samples[idx - 1];
        let next = &self.samples[idx];

        match self.interpolation {
            AnalogInterpolation::Staircase => prev.value,
            AnalogInterpolation::Linear | AnalogInterpolation::Spline => {
                let dt = (next.timestamp_fs - prev.timestamp_fs) as f64;
                if dt <= 0.0 {
                    return prev.value;
                }
                let alpha = (cursor_time_fs - prev.timestamp_fs) as f64 / dt;
                prev.value + alpha * (next.value - prev.value)
            }
        }
    }

    pub fn format_value(&self, value: f64) -> String {
        format!("{:.3} {}", value, self.unit)
    }
}

#[derive(Debug, Clone)]
pub struct SignalTrace {
    pub name: String,
    pub width: u32,
    pub is_bus: bool,
    pub radix: SignalRadix,
    pub kind: SignalKind,
    pub transitions: Vec<WaveformTransition>,
    pub analog: Option<AnalogConfig>,
}

impl SignalTrace {
    pub fn new(name: String, width: u32) -> Self {
        Self {
            name,
            width,
            is_bus: width > 1,
            radix: if width > 1 {
                SignalRadix::Hexadecimal
            } else {
                SignalRadix::Binary
            },
            kind: if width > 1 { SignalKind::DigitalBus } else { SignalKind::DigitalScalar },
            transitions: Vec::with_capacity(1024),
            analog: None,
        }
    }

    pub fn new_analog(name: String, min_val: f64, max_val: f64, unit: &str, color_rgb: u32) -> Self {
        Self {
            name,
            width: 64,
            is_bus: false,
            radix: SignalRadix::Decimal,
            kind: SignalKind::AnalogContinuous,
            transitions: Vec::new(),
            analog: Some(AnalogConfig::new(min_val, max_val, unit, color_rgb)),
        }
    }

    pub fn new_eye_diagram(name: String, ui_period_ns: f64, unit: &str, color_rgb: u32) -> Self {
        let mut cfg = AnalogConfig::new(-1.5, 1.5, unit, color_rgb);
        cfg.ui_period_fs = Some((ui_period_ns * FS_PER_NS as f64) as u64);
        Self {
            name,
            width: 64,
            is_bus: false,
            radix: SignalRadix::Decimal,
            kind: SignalKind::EyeDiagram,
            transitions: Vec::new(),
            analog: Some(cfg),
        }
    }

    pub fn append(&mut self, timestamp_fs: u64, delta_cycle: u32, value: Logic4Val) {
        if let Some(last) = self.transitions.last() {
            if last.timestamp_fs == timestamp_fs && last.value == value {
                return;
            }
        }
        self.transitions.push(WaveformTransition {
            timestamp_fs,
            delta_cycle,
            value,
        });
    }

    pub fn append_analog(&mut self, timestamp_fs: u64, value: f64) {
        if let Some(ref mut a) = self.analog {
            a.append(timestamp_fs, value);
        }
    }

    /// Binary search for the value at the given timestamp
    pub fn value_at(&self, cursor_time_fs: u64) -> Logic4Val {
        if self.transitions.is_empty() {
            return Logic4Val::SCALAR_X;
        }
        let partition = |t: &WaveformTransition| t.timestamp_fs <= cursor_time_fs;
        let idx = self.transitions.partition_point(partition);
        if idx > 0 {
            self.transitions[idx - 1].value
        } else {
            self.transitions[0].value
        }
    }

    pub fn analog_value_at(&self, cursor_time_fs: u64) -> Option<f64> {
        self.analog.as_ref().map(|a| a.value_at(cursor_time_fs))
    }

    pub fn format_value_at(&self, time_fs: u64) -> String {
        if let Some(ref a) = self.analog {
            let val = a.value_at(time_fs);
            a.format_value(val)
        } else {
            let val = self.value_at(time_fs);
            format_logic4_radix(val, self.width, self.radix)
        }
    }
}

pub fn format_logic4_radix(val: Logic4Val, width: u32, radix: SignalRadix) -> String {
    let width = width.clamp(1, 64);
    let mask = if width >= 64 { !0u64 } else { (1u64 << width) - 1 };
    let aval = val.aval & mask;
    let bval = val.bval & mask;

    // 1-bit scalars always render standard logic literals
    if width == 1 {
        return match (aval & 1, bval & 1) {
            (0, 0) => "0".to_string(),
            (1, 0) => "1".to_string(),
            (1, 1) => "X".to_string(),
            (0, 1) => "Z".to_string(),
            _ => unreachable!(),
        };
    }

    match radix {
        SignalRadix::Binary => {
            let mut s = String::with_capacity(width as usize);
            for i in (0..width).rev() {
                let a = (aval >> i) & 1;
                let b = (bval >> i) & 1;
                match (a, b) {
                    (0, 0) => s.push('0'),
                    (1, 0) => s.push('1'),
                    (1, 1) => s.push('X'),
                    (0, 1) => s.push('Z'),
                    _ => unreachable!(),
                }
            }
            s
        }

        SignalRadix::Hexadecimal => {
            let nibbles = ((width + 3) / 4) as usize;
            let mut s = String::with_capacity(nibbles + 2);
            s.push_str("0x");

            for n in (0..nibbles).rev() {
                let shift = n * 4;
                let nibble_mask = 0xFu64;
                let n_aval = (aval >> shift) & nibble_mask;
                let n_bval = (bval >> shift) & nibble_mask;

                if n_bval == 0 {
                    s.push_str(&format!("{:X}", n_aval));
                } else if n_aval == 0 && n_bval == nibble_mask {
                    s.push('Z');
                } else {
                    s.push('X');
                }
            }
            s
        }

        SignalRadix::Decimal => {
            if bval != 0 {
                if aval == 0 {
                    "Z".to_string()
                } else {
                    "X".to_string()
                }
            } else {
                format!("{}", aval)
            }
        }

        SignalRadix::Ascii => {
            let num_bytes = ((width + 7) / 8) as usize;
            let mut s = String::with_capacity(num_bytes);

            for b in (0..num_bytes).rev() {
                let shift = b * 8;
                let byte_b = (bval >> shift) & 0xFF;
                let byte_a = (aval >> shift) & 0xFF;

                if byte_b != 0 {
                    s.push('.');
                } else {
                    let c = byte_a as u8;
                    if (32..=126).contains(&c) {
                        s.push(c as char);
                    } else {
                        s.push('.');
                    }
                }
            }
            s
        }
    }
}

/// Dual-cursor timing state with delta measurement
#[derive(Debug, Clone, Copy)]
pub struct CursorState {
    pub cursor1_time_fs: u64, // Primary yellow cursor
    pub cursor2_time_fs: u64, // Secondary cyan marker cursor
    pub cursor2_active: bool,
}

impl CursorState {
    pub fn new() -> Self {
        Self {
            cursor1_time_fs: 0,
            cursor2_time_fs: 40 * FS_PER_NS,
            cursor2_active: true,
        }
    }

    /// Returns signed delta in fs, absolute delta in fs, and frequency in Hz (if non-zero)
    pub fn delta(&self) -> (i64, u64, Option<f64>) {
        let delta_fs = (self.cursor2_time_fs as i128 - self.cursor1_time_fs as i128) as i64;
        let abs_fs = delta_fs.unsigned_abs();
        let freq_hz = if abs_fs > 0 {
            Some(1.0e15 / (abs_fs as f64))
        } else {
            None
        };
        (delta_fs, abs_fs, freq_hz)
    }
}
