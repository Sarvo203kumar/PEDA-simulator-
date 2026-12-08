//! IEEE 1497 Standard Delay Format (SDF v3.0) Parser
//!
//! Robust S-expression parser reading IEEE 1497-2001 SDF files,
//! extracting cell delays, interconnects, and dynamic timing check limits.

use crate::sdf::ast::{
    SdfCell, SdfDelayEntry, SdfDelayFile, SdfTimingCheckEntry, SdfTriple,
};

#[derive(Debug, PartialEq, Eq)]
pub enum SdfParseError {
    UnexpectedEof,
    ExpectedToken(String),
    InvalidSyntax(String),
}

impl std::fmt::Display for SdfParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SdfParseError::UnexpectedEof => write!(f, "Unexpected end of file while parsing SDF"),
            SdfParseError::ExpectedToken(tok) => write!(f, "Expected token '{}'", tok),
            SdfParseError::InvalidSyntax(msg) => write!(f, "Invalid SDF syntax: {}", msg),
        }
    }
}

impl std::error::Error for SdfParseError {}

/// S-expression node in an SDF file.
#[derive(Debug, Clone, PartialEq)]
pub enum SExpr {
    Atom(String),
    List(Vec<SExpr>),
}

impl SExpr {
    pub fn as_atom(&self) -> Option<&str> {
        match self {
            SExpr::Atom(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[SExpr]> {
        match self {
            SExpr::List(l) => Some(l.as_slice()),
            _ => None,
        }
    }

    pub fn tag(&self) -> Option<&str> {
        self.as_list()?.first()?.as_atom()
    }
}

pub struct SdfParser;

impl SdfParser {
    /// Ingests a raw SDF string and produces a parsed `SdfDelayFile`.
    pub fn parse_str(content: &str) -> Result<SdfDelayFile, SdfParseError> {
        let clean = Self::strip_comments(content);
        let tokens = Self::tokenize(&clean)?;
        let mut pos = 0;
        let root_expr = Self::parse_sexpr(&tokens, &mut pos)?;

        Self::build_delay_file(&root_expr)
    }

    fn strip_comments(content: &str) -> String {
        let mut clean = String::with_capacity(content.len());
        let mut in_block_comment = false;

        for line in content.lines() {
            let mut l = line;
            if in_block_comment {
                if let Some(end_idx) = l.find("*/") {
                    l = &l[end_idx + 2..];
                    in_block_comment = false;
                } else {
                    continue;
                }
            }

            // Remove line comment
            if let Some(c_idx) = l.find("//") {
                l = &l[..c_idx];
            }

            // Check for block comment start
            if let Some(start_idx) = l.find("/*") {
                clean.push_str(&l[..start_idx]);
                clean.push(' ');
                if let Some(end_idx) = l[start_idx + 2..].find("*/") {
                    clean.push_str(&l[start_idx + 2 + end_idx + 2..]);
                    clean.push(' ');
                } else {
                    in_block_comment = true;
                }
            } else {
                clean.push_str(l);
                clean.push(' ');
            }
        }
        clean
    }

    fn tokenize(content: &str) -> Result<Vec<String>, SdfParseError> {
        let mut tokens = Vec::new();
        let bytes = content.as_bytes();
        let len = bytes.len();
        let mut i = 0;

        while i < len {
            let b = bytes[i];
            if b.is_ascii_whitespace() {
                i += 1;
                continue;
            }

            if b == b'(' {
                tokens.push("(".to_string());
                i += 1;
            } else if b == b')' {
                tokens.push(")".to_string());
                i += 1;
            } else if b == b'"' {
                let start = i + 1;
                i += 1;
                while i < len && bytes[i] != b'"' {
                    i += 1;
                }
                if i >= len {
                    return Err(SdfParseError::UnexpectedEof);
                }
                tokens.push(content[start..i].to_string());
                i += 1;
            } else {
                let start = i;
                while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'(' && bytes[i] != b')' {
                    i += 1;
                }
                tokens.push(content[start..i].to_string());
            }
        }

        Ok(tokens)
    }

    fn parse_sexpr(tokens: &[String], pos: &mut usize) -> Result<SExpr, SdfParseError> {
        if *pos >= tokens.len() {
            return Err(SdfParseError::UnexpectedEof);
        }

        let tok = &tokens[*pos];
        if tok == "(" {
            *pos += 1;
            let mut list = Vec::new();
            while *pos < tokens.len() && &tokens[*pos] != ")" {
                list.push(Self::parse_sexpr(tokens, pos)?);
            }
            if *pos >= tokens.len() {
                return Err(SdfParseError::UnexpectedEof);
            }
            *pos += 1; // consume ')'
            Ok(SExpr::List(list))
        } else if tok == ")" {
            Err(SdfParseError::InvalidSyntax("Unexpected ')'".to_string()))
        } else {
            *pos += 1;
            Ok(SExpr::Atom(tok.clone()))
        }
    }

    fn build_delay_file(root: &SExpr) -> Result<SdfDelayFile, SdfParseError> {
        let items = root.as_list().ok_or_else(|| {
            SdfParseError::InvalidSyntax("Root SDF node must be a list".to_string())
        })?;

        if items.first().and_then(|e| e.as_atom()) != Some("DELAYFILE") {
            return Err(SdfParseError::InvalidSyntax("Root list must start with DELAYFILE".to_string()));
        }

        let mut file = SdfDelayFile::default();

        for item in &items[1..] {
            let list = match item.as_list() {
                Some(l) => l,
                None => continue,
            };

            let tag = match list.first().and_then(|e| e.as_atom()) {
                Some(t) => t,
                None => continue,
            };

            match tag {
                "SDFVERSION" => {
                    if let Some(v) = list.get(1).and_then(|e| e.as_atom()) {
                        file.sdf_version = v.to_string();
                    }
                }
                "DESIGN" => {
                    if let Some(d) = list.get(1).and_then(|e| e.as_atom()) {
                        file.design = d.to_string();
                    }
                }
                "DATE" => {
                    if let Some(d) = list.get(1).and_then(|e| e.as_atom()) {
                        file.date = Some(d.to_string());
                    }
                }
                "VENDOR" => {
                    if let Some(v) = list.get(1).and_then(|e| e.as_atom()) {
                        file.vendor = Some(v.to_string());
                    }
                }
                "DIVIDER" => {
                    if let Some(d) = list.get(1).and_then(|e| e.as_atom()) {
                        if let Some(c) = d.chars().next() {
                            file.divider = c;
                        }
                    }
                }
                "TIMESCALE" => {
                    if let Some(ts) = list.get(1).and_then(|e| e.as_atom()) {
                        file.timescale = ts.to_string();
                        file.timescale_factor_ps = Self::parse_timescale_factor(ts);
                    }
                }
                "CELL" => {
                    let cell = Self::parse_cell(list, file.timescale_factor_ps)?;
                    file.cells.push(cell);
                }
                _ => {}
            }
        }

        Ok(file)
    }

    fn parse_timescale_factor(ts: &str) -> f64 {
        let lower = ts.to_lowercase();
        if lower.contains("fs") {
            0.001
        } else if lower.contains("ps") {
            1.0
        } else if lower.contains("ns") {
            1000.0
        } else if lower.contains("us") {
            1_000_000.0
        } else {
            1.0
        }
    }

    fn parse_cell(list: &[SExpr], scale: f64) -> Result<SdfCell, SdfParseError> {
        let mut celltype = String::new();
        let mut instance = "*".to_string();
        let mut delays = Vec::new();
        let mut timing_checks = Vec::new();

        for item in &list[1..] {
            let entry_list = match item.as_list() {
                Some(l) => l,
                None => continue,
            };

            let tag = match entry_list.first().and_then(|e| e.as_atom()) {
                Some(t) => t,
                None => continue,
            };

            match tag {
                "CELLTYPE" => {
                    if let Some(ct) = entry_list.get(1).and_then(|e| e.as_atom()) {
                        celltype = ct.to_string();
                    }
                }
                "INSTANCE" => {
                    if let Some(inst) = entry_list.get(1).and_then(|e| e.as_atom()) {
                        instance = inst.to_string();
                    }
                }
                "DELAY" => {
                    for delay_block in &entry_list[1..] {
                        if let Some(db_list) = delay_block.as_list() {
                            let mode_tag = db_list.first().and_then(|e| e.as_atom()).unwrap_or("");
                            if mode_tag == "ABSOLUTE" || mode_tag == "INCREMENT" {
                                for d in &db_list[1..] {
                                    if let Some(d_entry) = Self::parse_delay_entry(d, scale) {
                                        delays.push(d_entry);
                                    }
                                }
                            }
                        }
                    }
                }
                "TIMINGCHECK" => {
                    for tc in &entry_list[1..] {
                        if let Some(tc_entry) = Self::parse_timing_check_entry(tc, scale) {
                            timing_checks.push(tc_entry);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(SdfCell {
            celltype,
            instance,
            delays,
            timing_checks,
        })
    }

    fn parse_delay_entry(expr: &SExpr, scale: f64) -> Option<SdfDelayEntry> {
        let list = expr.as_list()?;
        let tag = list.first()?.as_atom()?;

        match tag {
            "IOPATH" => {
                let from = list.get(1)?.as_atom()?.to_string();
                let to = list.get(2)?.as_atom()?.to_string();
                let rise = Self::extract_triple(list.get(3)?, scale)?;
                let fall = list.get(4).and_then(|e| Self::extract_triple(e, scale)).unwrap_or(rise);
                let turnoff = list.get(5).and_then(|e| Self::extract_triple(e, scale));

                Some(SdfDelayEntry::IOPath {
                    from_pin: from,
                    to_pin: to,
                    rise,
                    fall,
                    turnoff,
                })
            }
            "PORT" => {
                let port = list.get(1)?.as_atom()?.to_string();
                let delay = Self::extract_triple(list.get(2)?, scale)?;
                Some(SdfDelayEntry::Port {
                    port_name: port,
                    delay,
                })
            }
            "INTERCONNECT" => {
                let driver = list.get(1)?.as_atom()?.to_string();
                let load = list.get(2)?.as_atom()?.to_string();
                let delay = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfDelayEntry::Interconnect {
                    driver_port: driver,
                    load_port: load,
                    delay,
                })
            }
            _ => None,
        }
    }

    fn parse_timing_check_entry(expr: &SExpr, scale: f64) -> Option<SdfTimingCheckEntry> {
        let list = expr.as_list()?;
        let tag = list.first()?.as_atom()?;

        match tag {
            "SETUP" => {
                let data = Self::extract_port_name(list.get(1)?)?;
                let clk = Self::extract_port_name(list.get(2)?)?;
                let lim = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfTimingCheckEntry::Setup {
                    data_port: data,
                    clk_port: clk,
                    limit: lim,
                })
            }
            "HOLD" => {
                let clk = Self::extract_port_name(list.get(1)?)?;
                let data = Self::extract_port_name(list.get(2)?)?;
                let lim = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfTimingCheckEntry::Hold {
                    clk_port: clk,
                    data_port: data,
                    limit: lim,
                })
            }
            "SETUPHOLD" => {
                let data = Self::extract_port_name(list.get(1)?)?;
                let clk = Self::extract_port_name(list.get(2)?)?;
                let setup_lim = Self::extract_triple(list.get(3)?, scale)?;
                let hold_lim = Self::extract_triple(list.get(4)?, scale)?;
                Some(SdfTimingCheckEntry::SetupHold {
                    clk_port: clk,
                    data_port: data,
                    setup_limit: setup_lim,
                    hold_limit: hold_lim,
                })
            }
            "RECOVERY" => {
                let rst = Self::extract_port_name(list.get(1)?)?;
                let clk = Self::extract_port_name(list.get(2)?)?;
                let lim = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfTimingCheckEntry::Recovery {
                    rst_port: rst,
                    clk_port: clk,
                    limit: lim,
                })
            }
            "REMOVAL" => {
                let rst = Self::extract_port_name(list.get(1)?)?;
                let clk = Self::extract_port_name(list.get(2)?)?;
                let lim = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfTimingCheckEntry::Removal {
                    rst_port: rst,
                    clk_port: clk,
                    limit: lim,
                })
            }
            "RECREM" => {
                let rst = Self::extract_port_name(list.get(1)?)?;
                let clk = Self::extract_port_name(list.get(2)?)?;
                let rec_lim = Self::extract_triple(list.get(3)?, scale)?;
                let rem_lim = Self::extract_triple(list.get(4)?, scale)?;
                Some(SdfTimingCheckEntry::RecRem {
                    rst_port: rst,
                    clk_port: clk,
                    rec_limit: rec_lim,
                    rem_limit: rem_lim,
                })
            }
            "WIDTH" => {
                let port = Self::extract_port_name(list.get(1)?)?;
                let is_high = !list.get(1)?.to_string().contains("negedge");
                let lim = Self::extract_triple(list.get(2)?, scale)?;
                Some(SdfTimingCheckEntry::Width {
                    port,
                    is_high_pulse: is_high,
                    limit: lim,
                })
            }
            "PERIOD" => {
                let port = Self::extract_port_name(list.get(1)?)?;
                let lim = Self::extract_triple(list.get(2)?, scale)?;
                Some(SdfTimingCheckEntry::Period { port, limit: lim })
            }
            "SKEW" => {
                let sig1 = Self::extract_port_name(list.get(1)?)?;
                let sig2 = Self::extract_port_name(list.get(2)?)?;
                let lim = Self::extract_triple(list.get(3)?, scale)?;
                Some(SdfTimingCheckEntry::Skew {
                    sig1_port: sig1,
                    sig2_port: sig2,
                    limit: lim,
                })
            }
            _ => None,
        }
    }

    fn extract_port_name(expr: &SExpr) -> Option<String> {
        match expr {
            SExpr::Atom(s) => Some(s.clone()),
            SExpr::List(l) => {
                // e.g. (posedge clk) or (negedge clk)
                if l.len() >= 2 {
                    l.get(1)?.as_atom().map(|s| s.to_string())
                } else {
                    l.first()?.as_atom().map(|s| s.to_string())
                }
            }
        }
    }

    fn extract_triple(expr: &SExpr, scale: f64) -> Option<SdfTriple> {
        // Can be (min:typ:max) or (val) or atom min:typ:max
        let raw = match expr {
            SExpr::Atom(s) => s.as_str(),
            SExpr::List(l) => {
                if l.is_empty() {
                    return Some(SdfTriple::single(0.0));
                }
                l.first()?.as_atom()?
            }
        };

        if raw.contains(':') {
            let parts: Vec<&str> = raw.split(':').collect();
            let min: f64 = parts.first()?.trim().parse().ok()?;
            let typ: f64 = parts.get(1).and_then(|p| p.trim().parse().ok()).unwrap_or(min);
            let max: f64 = parts.get(2).and_then(|p| p.trim().parse().ok()).unwrap_or(typ);
            Some(SdfTriple::new(min * scale, typ * scale, max * scale))
        } else {
            let val: f64 = raw.trim().parse().ok()?;
            Some(SdfTriple::single(val * scale))
        }
    }
}

impl std::fmt::Display for SExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SExpr::Atom(s) => write!(f, "{}", s),
            SExpr::List(l) => {
                write!(f, "(")?;
                for (idx, item) in l.iter().enumerate() {
                    if idx > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, ")")
            }
        }
    }
}
