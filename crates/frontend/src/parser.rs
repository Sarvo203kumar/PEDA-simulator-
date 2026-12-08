//! Pure Rust IEEE 1364 / IEEE 1800 SystemVerilog Parser & Elaborator
//! Extracts modules, parameters, ports, internal signals, and SVA assertions
//! without external C/C++ dependencies.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
    Inout,
}

impl PortDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            PortDirection::Input => "input",
            PortDirection::Output => "output",
            PortDirection::Inout => "inout",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdlPort {
    pub name: String,
    pub direction: PortDirection,
    pub width: u32,
    pub data_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdlSignal {
    pub name: String,
    pub width: u32,
    pub is_reg: bool,
    pub type_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdlAssertion {
    pub name: String,
    pub expression: String,
    pub line_number: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileDiagnostic {
    pub severity: DiagnosticSeverity,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ElaboratedDesign {
    pub top_module: String,
    pub parameters: HashMap<String, i64>,
    pub ports: Vec<HdlPort>,
    pub internal_signals: Vec<HdlSignal>,
    pub assertions: Vec<HdlAssertion>,
    pub diagnostics: Vec<CompileDiagnostic>,
    pub has_errors: bool,
}

impl ElaboratedDesign {
    pub fn new(top_name: &str) -> Self {
        Self {
            top_module: top_name.to_string(),
            parameters: HashMap::new(),
            ports: Vec::new(),
            internal_signals: Vec::new(),
            assertions: Vec::new(),
            diagnostics: Vec::new(),
            has_errors: false,
        }
    }

    pub fn total_nets(&self) -> usize {
        self.ports.len() + self.internal_signals.len()
    }
}

/// SystemVerilog Source Parser
pub struct VerilogParser;

impl VerilogParser {
    /// Parse HDL source code and elaborate the top-level module design
    pub fn parse_and_elaborate(source: &str, filename: &str) -> ElaboratedDesign {
        let mut design = ElaboratedDesign::new("top");
        let lines: Vec<&str> = source.lines().collect();

        // 1. Pass 1: Parameter extraction and comment stripping
        let mut cleaned_lines: Vec<(usize, String)> = Vec::new();
        let mut in_multiline_comment = false;

        for (idx, raw_line) in lines.iter().enumerate() {
            let line_num = idx + 1;
            let mut line = raw_line.trim().to_string();

            // Handle multiline comments /* ... */
            if in_multiline_comment {
                if let Some(pos) = line.find("*/") {
                    line = line[pos + 2..].trim().to_string();
                    in_multiline_comment = false;
                } else {
                    continue;
                }
            }

            while let Some(start) = line.find("/*") {
                if let Some(end) = line[start + 2..].find("*/") {
                    let before = &line[..start];
                    let after = &line[start + 2 + end + 2..];
                    line = format!("{} {}", before, after).trim().to_string();
                } else {
                    line = line[..start].trim().to_string();
                    in_multiline_comment = true;
                    break;
                }
            }

            // Strip single-line comments //
            if let Some(pos) = line.find("//") {
                line = line[..pos].trim().to_string();
            }

            if !line.is_empty() {
                cleaned_lines.push((line_num, line));
            }
        }

        // Check for module declaration
        let mut found_module = false;
        let mut found_endmodule = false;
        let mut inside_module = false;
        let mut inside_port_list = false;
        let mut port_list_buffer = String::new();

        for (line_num, line) in &cleaned_lines {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.is_empty() {
                continue;
            }

            // Detect module or package header: module <name> ... or package <name>;
            let is_decl_module = tokens[0] == "module";
            let is_decl_package = tokens[0] == "package";
            if is_decl_module || is_decl_package {
                if tokens.len() > 1 {
                    let raw_name = tokens[1].trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
                    design.top_module = raw_name.to_string();
                    found_module = true;
                    inside_module = true;
                    let kind_str = if is_decl_package { "package" } else { "module" };
                    design.diagnostics.push(CompileDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        line: *line_num,
                        message: format!("Parsing {} '{}'", kind_str, design.top_module),
                    });
                } else {
                    let keyword = tokens[0];
                    design.has_errors = true;
                    design.diagnostics.push(CompileDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        line: *line_num,
                        message: format!("Syntax error: '{}' keyword without identifier", keyword),
                    });
                }
            }

            if line.contains("endmodule") || line.contains("endpackage") {
                found_endmodule = true;
                inside_module = false;
            }

            // Extract parameter values: parameter [type] NAME = VAL,
            if line.contains("parameter") {
                Self::extract_parameter(line, &mut design.parameters);
            }

            // Accumulate port list
            if inside_module {
                if line.contains('(') && !inside_port_list && !line.contains("always") && !line.contains("assert") {
                    inside_port_list = true;
                }

                if inside_port_list {
                    port_list_buffer.push(' ');
                    port_list_buffer.push_str(line);

                    if line.contains(");") || (line.contains(')') && line.contains(';')) {
                        inside_port_list = false;
                        // Parse all ports accumulated
                        Self::parse_port_list(&port_list_buffer, &design.parameters, &mut design.ports);
                    }
                }

                // Extract internal signals: logic [width-1:0] name;
                if !inside_port_list {
                    if (line.starts_with("logic ") || line.starts_with("reg ") || line.starts_with("wire "))
                        && line.ends_with(';')
                    {
                        Self::extract_internal_signal(line, &design.parameters, &mut design.internal_signals);
                    }

                    // Extract SVA assertions: assert property (...)
                    if line.contains("assert property") {
                        Self::extract_assertion(*line_num, line, &mut design.assertions);
                    }
                }
            }
        }

        // Structural and semantic validation
        if !found_module {
            design.has_errors = true;
            design.diagnostics.push(CompileDiagnostic {
                severity: DiagnosticSeverity::Error,
                line: 1,
                message: format!("{}: No valid Verilog module or package found in file", filename),
            });
        } else if !found_endmodule {
            design.has_errors = true;
            design.diagnostics.push(CompileDiagnostic {
                severity: DiagnosticSeverity::Error,
                line: lines.len(),
                message: format!("{}: Unterminated module/package: missing 'endmodule' or 'endpackage'", filename),
            });
        }

        if !design.has_errors {
            design.diagnostics.push(CompileDiagnostic {
                severity: DiagnosticSeverity::Info,
                line: lines.len(),
                message: format!(
                    "Module '{}' successfully elaborated ({} ports, {} internal signals, {} assertions)",
                    design.top_module,
                    design.ports.len(),
                    design.internal_signals.len(),
                    design.assertions.len()
                ),
            });
        }

        design
    }

    fn extract_parameter(line: &str, params: &mut HashMap<String, i64>) {
        // e.g. parameter int ADDR_WIDTH = 32, or parameter logic [15:0] DAC_INIT_0 = 16'h48B4;
        let parts: Vec<&str> = line.split('=').collect();
        if parts.len() == 2 {
            let left_tokens: Vec<&str> = parts[0].split_whitespace().collect();
            if let Some(param_name) = left_tokens.last() {
                let name = param_name.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
                let val_str = parts[1].trim().trim_end_matches(',').trim_end_matches(';').trim();
                if let Some(val) = Self::parse_sv_integer_literal(val_str) {
                    params.insert(name.to_string(), val);
                }
            }
        }
    }

    /// Parses decimal integers and IEEE 1800 sized/unsized literals (`16'h48B4`, `16'd123`, `8'b1010`, `'0`, `'1`).
    pub fn parse_sv_integer_literal(raw: &str) -> Option<i64> {
        let cleaned = raw.trim().replace('_', "");
        if let Ok(v) = cleaned.parse::<i64>() {
            return Some(v);
        }
        if cleaned == "'0" {
            return Some(0);
        }
        if cleaned == "'1" {
            return Some(1);
        }
        if let Some(tick_idx) = cleaned.find('\'') {
            let after_tick = &cleaned[tick_idx + 1..];
            let mut chars = after_tick.chars();
            let base_ch = chars.next()?;
            let digits = chars.as_str();
            let radix = match base_ch.to_ascii_lowercase() {
                'h' => 16,
                'd' => 10,
                'b' => 2,
                'o' => 8,
                _ => return None,
            };
            return i64::from_str_radix(digits, radix).ok();
        }
        None
    }

    fn parse_port_list(
        buffer: &str,
        params: &HashMap<String, i64>,
        ports: &mut Vec<HdlPort>,
    ) {
        // Find inside parenthesis of ports
        let start_pos = match buffer.find('(') {
            Some(p) => p + 1,
            None => return,
        };
        let end_pos = match buffer.rfind(')') {
            Some(p) => p,
            None => buffer.len(),
        };

        let port_text = &buffer[start_pos..end_pos];
        // Split on comma
        for raw_item in port_text.split(',') {
            let item = raw_item.trim();
            if item.is_empty() {
                continue;
            }

            let dir = if item.contains("input") {
                PortDirection::Input
            } else if item.contains("output") {
                PortDirection::Output
            } else if item.contains("inout") {
                PortDirection::Inout
            } else {
                continue;
            };

            // Calculate bit width
            let width = Self::resolve_range_width(item, params);

            // Extract port name: usually the last token
            let tokens: Vec<&str> = item.split_whitespace().collect();
            if let Some(last) = tokens.last() {
                let name = last.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
                if !name.is_empty() && name != "logic" && name != "reg" && name != "wire" {
                    let data_type = if width > 1 {
                        format!("logic [{}:0]", width - 1)
                    } else {
                        "logic".to_string()
                    };

                    ports.push(HdlPort {
                        name: name.to_string(),
                        direction: dir,
                        width,
                        data_type,
                    });
                }
            }
        }
    }

    fn extract_internal_signal(
        line: &str,
        params: &HashMap<String, i64>,
        signals: &mut Vec<HdlSignal>,
    ) {
        let width = Self::resolve_range_width(line, params);
        let cleaned = line.trim_end_matches(';').trim();
        let tokens: Vec<&str> = cleaned.split_whitespace().collect();

        // The signal name is after any type/range definitions
        if let Some(last) = tokens.last() {
            let raw = last.split('[').next().unwrap_or(last);
            let name = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            if !name.is_empty() && name != "logic" && name != "reg" && name != "wire" {
                signals.push(HdlSignal {
                    name: name.to_string(),
                    width,
                    is_reg: line.starts_with("reg "),
                    type_name: if width > 1 {
                        format!("logic [{}:0]", width - 1)
                    } else {
                        "logic".to_string()
                    },
                });
            }
        }
    }

    fn extract_assertion(line_num: usize, line: &str, assertions: &mut Vec<HdlAssertion>) {
        let name = if let Some(colon_pos) = line.find(':') {
            line[..colon_pos].trim().to_string()
        } else {
            format!("sva_assertion_{}", line_num)
        };

        let expr = if let Some(assert_pos) = line.find("assert property") {
            line[assert_pos..].trim_end_matches(';').trim().to_string()
        } else {
            line.to_string()
        };

        assertions.push(HdlAssertion {
            name,
            expression: expr,
            line_number: line_num,
        });
    }

    fn resolve_range_width(text: &str, params: &HashMap<String, i64>) -> u32 {
        if let Some(open) = text.find('[') {
            if let Some(close) = text[open..].find(']') {
                let range_str = &text[open + 1..open + close];
                if let Some(colon) = range_str.find(':') {
                    let msb_expr = range_str[..colon].trim();
                    let lsb_expr = range_str[colon + 1..].trim();

                    let msb = Self::eval_simple_expr(msb_expr, params).unwrap_or(0);
                    let lsb = Self::eval_simple_expr(lsb_expr, params).unwrap_or(0);

                    return ((msb - lsb).abs() + 1) as u32;
                }
            }
        }
        1
    }

    fn eval_simple_expr(expr: &str, params: &HashMap<String, i64>) -> Option<i64> {
        let trimmed = expr.trim();
        // Check if direct integer
        if let Ok(v) = trimmed.parse::<i64>() {
            return Some(v);
        }

        // Check if parameter name
        if let Some(&v) = params.get(trimmed) {
            return Some(v);
        }

        // Simple subtraction: PARAM - 1
        if let Some(minus_pos) = trimmed.find('-') {
            let left = trimmed[..minus_pos].trim();
            let right = trimmed[minus_pos + 1..].trim();
            let l_val = Self::eval_simple_expr(left, params)?;
            let r_val = Self::eval_simple_expr(right, params)?;
            return Some(l_val - r_val);
        }

        // Simple addition: PARAM + 1
        if let Some(plus_pos) = trimmed.find('+') {
            let left = trimmed[..plus_pos].trim();
            let right = trimmed[plus_pos + 1..].trim();
            let l_val = Self::eval_simple_expr(left, params)?;
            let r_val = Self::eval_simple_expr(right, params)?;
            return Some(l_val + r_val);
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_fifo_controller() {
        let rtl = r#"
        `timescale 1ns / 1ps
        module fifo_controller #(
            parameter int ADDR_WIDTH = 32,
            parameter int DATA_WIDTH = 32,
            parameter int FIFO_DEPTH = 16
        )(
            input  logic                   clk,
            input  logic                   rst_n,
            input  logic                   valid,
            output logic                   ready,
            input  logic [ADDR_WIDTH-1:0]  addr,
            input  logic [DATA_WIDTH-1:0]  wdata,
            output logic [DATA_WIDTH-1:0]  rdata,
            output logic [2:0]             state
        );
            logic [DATA_WIDTH-1:0] mem_array;
            reg [63:0] transaction_cnt;

            assert_handshake: assert property (@(posedge clk) valid && !ready |=> valid);
        endmodule
        "#;

        let design = VerilogParser::parse_and_elaborate(rtl, "fifo_controller.sv");
        assert_eq!(design.top_module, "fifo_controller");
        assert!(!design.has_errors);
        assert_eq!(design.ports.len(), 8);

        // Check ports
        let clk = design.ports.iter().find(|p| p.name == "clk").unwrap();
        assert_eq!(clk.direction, PortDirection::Input);
        assert_eq!(clk.width, 1);

        let addr = design.ports.iter().find(|p| p.name == "addr").unwrap();
        assert_eq!(addr.direction, PortDirection::Input);
        assert_eq!(addr.width, 32);

        let state = design.ports.iter().find(|p| p.name == "state").unwrap();
        assert_eq!(state.direction, PortDirection::Output);
        assert_eq!(state.width, 3);

        // Check internal signals
        assert!(design.internal_signals.iter().any(|s| s.name == "mem_array" && s.width == 32));
        assert!(design.internal_signals.iter().any(|s| s.name == "transaction_cnt" && s.width == 64));

        // Check assertions
        assert_eq!(design.assertions.len(), 1);
        assert_eq!(design.assertions[0].name, "assert_handshake");
    }

    #[test]
    fn test_syntax_error_unclosed_module() {
        let rtl = "module my_module (input clk);";
        let design = VerilogParser::parse_and_elaborate(rtl, "test.v");
        assert!(design.has_errors);
        assert!(design.diagnostics.iter().any(|d| d.message.contains("missing 'endmodule'")));
    }

    #[test]
    fn test_parse_sv_hex_parameters_in_package() {
        let sv = r#"
        package dac_params_pkg;
            parameter logic [15:0] DAC_INIT_0 = 16'h48B4;
            parameter logic [15:0] DAC_INIT_1 = 16'd1024;
            parameter int SETTLE_CYCLES = 25;
        endpackage : dac_params_pkg
        "#;
        let design = VerilogParser::parse_and_elaborate(sv, "dac_params_pkg.sv");
        assert!(!design.has_errors);
        assert_eq!(design.top_module, "dac_params_pkg");
        assert_eq!(design.parameters.get("DAC_INIT_0"), Some(&0x48B4));
        assert_eq!(design.parameters.get("DAC_INIT_1"), Some(&1024));
        assert_eq!(design.parameters.get("SETTLE_CYCLES"), Some(&25));
    }
}
