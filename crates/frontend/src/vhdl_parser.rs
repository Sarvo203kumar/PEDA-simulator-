//! # Pure Rust IEEE 1076 VHDL Lexer & Parser
//!
//! Parses VHDL-2008 and VHDL-2019 source files into a strongly typed `VhdlDesignUnit`:
//! - Extracts entities, ports, generics, and vector widths.
//! - Extracts architectures, internal signals, component declarations, and instantiations.
//! - Extracts processes with sensitivity lists and concurrent signal assignments.

use crate::vhdl_ast::*;

pub struct VhdlParser;

impl VhdlParser {
    /// Ingests VHDL source text and returns the parsed design units.
    pub fn parse(source: &str) -> Result<VhdlDesignUnit, String> {
        let mut unit = VhdlDesignUnit::new();
        let cleaned = Self::strip_comments(source);
        let tokens = Self::tokenize(&cleaned);

        let mut idx = 0;
        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "entity" {
                let (entity, next_idx) = Self::parse_entity(&tokens, idx + 1)?;
                unit.entities.push(entity);
                idx = next_idx;
            } else if tok == "architecture" {
                let (arch, next_idx) = Self::parse_architecture(&tokens, idx + 1)?;
                unit.architectures.push(arch);
                idx = next_idx;
            } else {
                idx += 1;
            }
        }

        Ok(unit)
    }

    fn strip_comments(source: &str) -> String {
        let mut cleaned = String::new();
        for line in source.lines() {
            if let Some(pos) = line.find("--") {
                cleaned.push_str(&line[..pos]);
            } else {
                cleaned.push_str(line);
            }
            cleaned.push('\n');
        }
        cleaned
    }

    fn tokenize(source: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut cur = String::new();

        let mut chars = source.chars().peekable();
        while let Some(c) = chars.next() {
            if c.is_whitespace() {
                if !cur.is_empty() {
                    tokens.push(cur.clone());
                    cur.clear();
                }
            } else if c == '(' || c == ')' || c == ';' || c == ':' || c == ',' {
                if !cur.is_empty() {
                    tokens.push(cur.clone());
                    cur.clear();
                }
                // Check for ':=' or '<='
                if c == ':' && chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push(":=".to_string());
                } else if c == '<' && chars.peek() == Some(&'=') {
                    chars.next();
                    tokens.push("<=".to_string());
                } else {
                    tokens.push(c.to_string());
                }
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }
        tokens
    }

    fn parse_entity(tokens: &[String], start: usize) -> Result<(VhdlEntity, usize), String> {
        if start >= tokens.len() {
            return Err("Unexpected EOF parsing entity name".to_string());
        }
        let entity_name = &tokens[start];
        let mut entity = VhdlEntity::new(entity_name);

        let mut idx = start + 1;
        // expect 'is'
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("is") {
            idx += 1;
        }

        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "end" {
                idx += 1;
                // optional 'entity' or entity name
                while idx < tokens.len() && tokens[idx] != ";" {
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                break;
            } else if tok == "generic" {
                idx = Self::parse_generics(tokens, idx + 1, &mut entity.generics)?;
            } else if tok == "port" {
                idx = Self::parse_ports(tokens, idx + 1, &mut entity.ports)?;
            } else {
                idx += 1;
            }
        }

        Ok((entity, idx))
    }

    fn parse_generics(tokens: &[String], mut idx: usize, generics: &mut Vec<VhdlGeneric>) -> Result<usize, String> {
        if idx < tokens.len() && tokens[idx] == "(" {
            idx += 1;
        }
        while idx < tokens.len() {
            if tokens[idx] == ")" {
                idx += 1;
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                break;
            }
            let name = tokens[idx].clone();
            idx += 1;
            if idx < tokens.len() && tokens[idx] == ":" {
                idx += 1;
            }
            let type_name = if idx < tokens.len() { tokens[idx].clone() } else { "integer".to_string() };
            idx += 1;

            let mut default_val = None;
            if idx < tokens.len() && tokens[idx] == ":=" {
                idx += 1;
                if idx < tokens.len() {
                    default_val = tokens[idx].parse::<i64>().ok();
                    idx += 1;
                }
            }

            generics.push(VhdlGeneric {
                name,
                type_name,
                default_val,
            });

            if idx < tokens.len() && tokens[idx] == ";" {
                idx += 1;
            }
        }
        Ok(idx)
    }

    fn parse_ports(tokens: &[String], mut idx: usize, ports: &mut Vec<VhdlPort>) -> Result<usize, String> {
        if idx < tokens.len() && tokens[idx] == "(" {
            idx += 1;
        }
        while idx < tokens.len() {
            if tokens[idx] == ")" {
                idx += 1;
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                break;
            }

            let name = tokens[idx].clone();
            idx += 1;
            if idx < tokens.len() && tokens[idx] == ":" {
                idx += 1;
            }

            let dir = if idx < tokens.len() {
                match tokens[idx].to_ascii_lowercase().as_str() {
                    "in" => VhdlPortDirection::In,
                    "out" => VhdlPortDirection::Out,
                    "inout" => VhdlPortDirection::InOut,
                    "buffer" => VhdlPortDirection::Buffer,
                    _ => VhdlPortDirection::In,
                }
            } else {
                VhdlPortDirection::In
            };
            idx += 1;

            let type_name = if idx < tokens.len() { tokens[idx].clone() } else { "std_logic".to_string() };
            idx += 1;

            let mut width = 1;
            // Check for vector range: (N downto 0) or (0 to N)
            if idx < tokens.len() && tokens[idx] == "(" {
                idx += 1;
                let mut range_tokens = Vec::new();
                while idx < tokens.len() && tokens[idx] != ")" {
                    range_tokens.push(tokens[idx].clone());
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ")" {
                    idx += 1;
                }
                width = Self::calculate_range_width(&range_tokens);
            }

            ports.push(VhdlPort {
                name,
                direction: dir,
                type_name,
                width,
                default_val: None,
            });

            if idx < tokens.len() && tokens[idx] == ";" {
                idx += 1;
            }
        }
        Ok(idx)
    }

    fn calculate_range_width(tokens: &[String]) -> usize {
        // e.g. ["15", "downto", "0"] -> 15 - 0 + 1 = 16
        // or ["31", "downto", "0"] -> 32
        for (i, t) in tokens.iter().enumerate() {
            if t.eq_ignore_ascii_case("downto") || t.eq_ignore_ascii_case("to") {
                if i > 0 && i + 1 < tokens.len() {
                    if let (Ok(msb), Ok(lsb)) = (tokens[i - 1].parse::<i64>(), tokens[i + 1].parse::<i64>()) {
                        return ((msb - lsb).abs() + 1) as usize;
                    }
                }
            }
        }
        1
    }

    fn parse_architecture(tokens: &[String], start: usize) -> Result<(VhdlArchitecture, usize), String> {
        if start >= tokens.len() {
            return Err("Unexpected EOF parsing architecture name".to_string());
        }
        let arch_name = &tokens[start];
        let mut idx = start + 1;
        // expect 'of'
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("of") {
            idx += 1;
        }
        let entity_name = if idx < tokens.len() { &tokens[idx] } else { "unknown" };
        idx += 1;
        // expect 'is'
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("is") {
            idx += 1;
        }

        let mut arch = VhdlArchitecture::new(arch_name, entity_name);

        // Declarative region before 'begin'
        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "begin" {
                idx += 1;
                break;
            } else if tok == "signal" {
                idx = Self::parse_signal(tokens, idx + 1, &mut arch.signals)?;
            } else if tok == "component" {
                idx = Self::parse_component_decl(tokens, idx + 1, &mut arch.components)?;
            } else {
                idx += 1;
            }
        }

        // Concurrent statement region between 'begin' and 'end'
        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "end" {
                idx += 1;
                while idx < tokens.len() && tokens[idx] != ";" {
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                break;
            } else if tok == "process" || (idx + 1 < tokens.len() && tokens[idx + 1] == ":" && idx + 2 < tokens.len() && tokens[idx + 2].eq_ignore_ascii_case("process")) {
                let (proc, next_idx) = Self::parse_process(tokens, idx)?;
                arch.processes.push(proc);
                idx = next_idx;
            } else if idx + 1 < tokens.len() && tokens[idx + 1] == ":" {
                // Component instantiation: `u_sub : sub_comp port map(...);`
                let (inst, next_idx) = Self::parse_component_inst(tokens, idx)?;
                arch.instantiations.push(inst);
                idx = next_idx;
            } else if idx + 1 < tokens.len() && tokens[idx + 1] == "<=" {
                // Concurrent signal assignment: `sig <= expr;`
                let target = tokens[idx].clone();
                idx += 2;
                let mut expr = String::new();
                while idx < tokens.len() && tokens[idx] != ";" {
                    expr.push_str(&tokens[idx]);
                    expr.push(' ');
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                arch.concurrent_assignments.push((target, expr.trim().to_string()));
            } else {
                idx += 1;
            }
        }

        Ok((arch, idx))
    }

    fn parse_signal(tokens: &[String], mut idx: usize, signals: &mut Vec<VhdlSignal>) -> Result<usize, String> {
        let name = tokens[idx].clone();
        idx += 1;
        if idx < tokens.len() && tokens[idx] == ":" {
            idx += 1;
        }
        let type_name = if idx < tokens.len() { tokens[idx].clone() } else { "std_logic".to_string() };
        idx += 1;

        let mut width = 1;
        if idx < tokens.len() && tokens[idx] == "(" {
            idx += 1;
            let mut range_tokens = Vec::new();
            while idx < tokens.len() && tokens[idx] != ")" {
                range_tokens.push(tokens[idx].clone());
                idx += 1;
            }
            if idx < tokens.len() && tokens[idx] == ")" {
                idx += 1;
            }
            width = Self::calculate_range_width(&range_tokens);
        }

        while idx < tokens.len() && tokens[idx] != ";" {
            idx += 1;
        }
        if idx < tokens.len() && tokens[idx] == ";" {
            idx += 1;
        }

        signals.push(VhdlSignal {
            name,
            type_name,
            width,
            default_val: None,
        });

        Ok(idx)
    }

    fn parse_component_decl(tokens: &[String], mut idx: usize, components: &mut Vec<VhdlComponentDecl>) -> Result<usize, String> {
        let name = tokens[idx].clone();
        idx += 1;
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("is") {
            idx += 1;
        }
        let mut decl = VhdlComponentDecl {
            name,
            generics: Vec::new(),
            ports: Vec::new(),
        };

        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "end" {
                idx += 1;
                while idx < tokens.len() && tokens[idx] != ";" {
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                break;
            } else if tok == "generic" {
                idx = Self::parse_generics(tokens, idx + 1, &mut decl.generics)?;
            } else if tok == "port" {
                idx = Self::parse_ports(tokens, idx + 1, &mut decl.ports)?;
            } else {
                idx += 1;
            }
        }

        components.push(decl);
        Ok(idx)
    }

    fn parse_component_inst(tokens: &[String], mut idx: usize) -> Result<(VhdlComponentInst, usize), String> {
        let inst_name = tokens[idx].clone();
        idx += 2; // skip name and ':'

        let component_name = tokens[idx].clone();
        idx += 1;

        let mut generic_map: Vec<(String, String)> = Vec::new();
        let mut port_map: Vec<(String, String)> = Vec::new();

        while idx < tokens.len() && tokens[idx] != ";" {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "generic" && idx + 1 < tokens.len() && tokens[idx + 1].eq_ignore_ascii_case("map") {
                idx += 2; // skip generic map
                idx = Self::parse_mapping_list(tokens, idx, &mut generic_map, true)?;
            } else if tok == "port" && idx + 1 < tokens.len() && tokens[idx + 1].eq_ignore_ascii_case("map") {
                idx += 2; // skip port map
                idx = Self::parse_mapping_list(tokens, idx, &mut port_map, false)?;
            } else {
                idx += 1;
            }
        }
        if idx < tokens.len() && tokens[idx] == ";" {
            idx += 1;
        }

        Ok((
            VhdlComponentInst {
                inst_name,
                component_name,
                generic_map: generic_map.into_iter().map(|(k, v)| (k, v.parse::<i64>().unwrap_or(0))).collect(),
                port_map,
            },
            idx,
        ))
    }

    fn parse_mapping_list(
        tokens: &[String],
        mut idx: usize,
        out: &mut Vec<(String, String)>,
        _is_generic: bool,
    ) -> Result<usize, String> {
        if idx < tokens.len() && tokens[idx] == "(" {
            idx += 1;
        }
        while idx < tokens.len() {
            if tokens[idx] == ")" {
                idx += 1;
                break;
            }
            let formal = tokens[idx].clone();
            idx += 1;
            if idx + 1 < tokens.len() && tokens[idx] == "=" && tokens[idx + 1] == ">" {
                idx += 2;
            }
            let actual = if idx < tokens.len() { tokens[idx].clone() } else { "".to_string() };
            idx += 1;

            out.push((formal, actual));

            if idx < tokens.len() && tokens[idx] == "," {
                idx += 1;
            }
        }
        Ok(idx)
    }

    fn parse_process(tokens: &[String], mut idx: usize) -> Result<(VhdlProcess, usize), String> {
        let mut label = None;
        if idx + 1 < tokens.len() && tokens[idx + 1] == ":" {
            label = Some(tokens[idx].clone());
            idx += 2;
        }
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("process") {
            idx += 1;
        }

        let mut sensitivity_list = Vec::new();
        if idx < tokens.len() && tokens[idx] == "(" {
            idx += 1;
            while idx < tokens.len() && tokens[idx] != ")" {
                if tokens[idx] != "," {
                    sensitivity_list.push(tokens[idx].clone());
                }
                idx += 1;
            }
            if idx < tokens.len() && tokens[idx] == ")" {
                idx += 1;
            }
        }

        // Search for 'begin' then collect statements until 'end process'
        while idx < tokens.len() && !tokens[idx].eq_ignore_ascii_case("begin") {
            idx += 1;
        }
        if idx < tokens.len() && tokens[idx].eq_ignore_ascii_case("begin") {
            idx += 1;
        }

        let mut statements = Vec::new();
        while idx < tokens.len() {
            let tok = tokens[idx].to_ascii_lowercase();
            if tok == "end" {
                let next_tok = if idx + 1 < tokens.len() { tokens[idx + 1].to_ascii_lowercase() } else { "".to_string() };
                let is_end_process = next_tok == "process"
                    || label.as_ref().map_or(false, |l| next_tok == l.to_ascii_lowercase())
                    || (next_tok == ";" && statements.len() > 0);

                idx += 1;
                while idx < tokens.len() && tokens[idx] != ";" {
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }

                if is_end_process {
                    break;
                }
            } else if idx + 1 < tokens.len() && tokens[idx + 1] == "<=" {
                let target = tokens[idx].clone();
                idx += 2;
                let mut expr = String::new();
                while idx < tokens.len() && tokens[idx] != ";" {
                    expr.push_str(&tokens[idx]);
                    expr.push(' ');
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                statements.push(VhdlStatement::SignalAssign {
                    target,
                    expr: expr.trim().to_string(),
                    delay_ps: None,
                });
            } else if tok == "wait" {
                idx += 1;
                while idx < tokens.len() && tokens[idx] != ";" {
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                statements.push(VhdlStatement::Wait {
                    on_signals: Vec::new(),
                    until_condition: None,
                    for_time_ps: None,
                });
            } else if tok == "report" {
                idx += 1;
                let mut msg = String::new();
                while idx < tokens.len() && tokens[idx] != ";" {
                    msg.push_str(&tokens[idx]);
                    msg.push(' ');
                    idx += 1;
                }
                if idx < tokens.len() && tokens[idx] == ";" {
                    idx += 1;
                }
                statements.push(VhdlStatement::Report {
                    message: msg.trim().to_string(),
                    severity: "note".to_string(),
                });
            } else {
                idx += 1;
            }
        }

        Ok((
            VhdlProcess {
                label,
                sensitivity_list,
                statements,
            },
            idx,
        ))
    }
}
