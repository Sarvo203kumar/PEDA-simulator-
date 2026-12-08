//! SVA SystemVerilog Text Parser
//!
//! Parses SystemVerilog SVA blocks, named properties, `assert property`,
//! and `cover property` directives (e.g. from `sva_protocol_checker.sv`).

use std::collections::HashMap;
use sim_core::logic4::Logic4Val;
use crate::ast::{SvaDirective, SvaExpr, SvaProperty, SvaSequence};

#[derive(Debug, Clone)]
pub struct ParsedPropertyDecl {
    pub name: String,
    pub clock_signal: String,
    pub is_posedge: bool,
    pub disable_iff: Option<SvaExpr>,
    pub property: SvaProperty,
}

pub struct SvaParser;

impl SvaParser {
    /// Ingests a SystemVerilog source string and extracts all SVA directives.
    pub fn parse_file(content: &str) -> Vec<SvaDirective> {
        let mut directives = Vec::new();
        let mut declared_properties: HashMap<String, ParsedPropertyDecl> = HashMap::new();

        // Strip single-line comments
        let mut clean = String::new();
        for line in content.lines() {
            let without_comment = if let Some(c_idx) = line.find("//") {
                &line[..c_idx]
            } else {
                line
            };
            clean.push_str(without_comment);
            clean.push(' ');
        }

        // 1. Parse named property declarations: property <name>; ... endproperty
        let mut idx = 0;
        while idx < clean.len() {
            if let Some(offset) = clean[idx..].find("property ") {
                let prop_start = idx + offset;
                let prefix = clean[..prop_start].trim_end();
                if prefix.ends_with("assert") || prefix.ends_with("cover") || prefix.ends_with("assume") {
                    // This is an assert/cover/assume directive, not a declaration
                    idx = prop_start + 8;
                    continue;
                }
                let p_idx = prop_start + 9;
                if let Some(end_prop) = clean[p_idx..].find("endproperty") {
                    let prop_block = &clean[p_idx..p_idx + end_prop];
                    if let Some(decl) = Self::parse_property_decl(prop_block) {
                        declared_properties.insert(decl.name.clone(), decl);
                    }
                    idx = p_idx + end_prop + 11;
                    continue;
                }
            }
            break;
        }

        // 2. Parse assertions & cover properties: <label>: assert/cover property (...) [else ...];
        for stmt in clean.split(';') {
            let trimmed = stmt.trim();

            if trimmed.contains("assert property") {
                if let Some(directive) = Self::parse_assert_line(trimmed, &declared_properties) {
                    directives.push(directive);
                }
            } else if trimmed.contains("cover property") {
                if let Some(directive) = Self::parse_cover_line(trimmed, &declared_properties) {
                    directives.push(directive);
                }
            }
        }

        directives
    }

    fn parse_property_decl(block: &str) -> Option<ParsedPropertyDecl> {
        let trimmed = block.trim();
        let semi_idx = trimmed.find(';')?;
        let name = trimmed[..semi_idx].trim().to_string();
        let body = trimmed[semi_idx + 1..].trim();

        // Parse @(posedge/negedge clk)
        let at_idx = body.find("@(")?;
        let close_paren = body[at_idx..].find(')')? + at_idx;
        let clock_str = &body[at_idx + 2..close_paren];
        let (is_posedge, clock_signal) = if clock_str.contains("posedge") {
            let clk = clock_str.replace("posedge", "").trim().to_string();
            (true, clk)
        } else if clock_str.contains("negedge") {
            let clk = clock_str.replace("negedge", "").trim().to_string();
            (false, clk)
        } else {
            (true, clock_str.trim().to_string())
        };

        let mut remainder = body[close_paren + 1..].trim();

        // Parse disable iff (...)
        let mut disable_cond = None;
        if remainder.starts_with("disable iff") {
            let d_open = remainder.find('(')?;
            let d_close = remainder.find(')')?;
            let cond_str = &remainder[d_open + 1..d_close];
            disable_cond = Some(Self::parse_expr(cond_str));
            remainder = remainder[d_close + 1..].trim();
        }

        // Parse property expression
        let prop = Self::parse_property_expr(remainder);
        let final_prop = if let Some(cond) = disable_cond {
            SvaProperty::DisableIff {
                condition: cond,
                property: Box::new(prop),
            }
        } else {
            prop
        };

        Some(ParsedPropertyDecl {
            name,
            clock_signal,
            is_posedge,
            disable_iff: None,
            property: final_prop,
        })
    }

    fn parse_assert_line(
        line: &str,
        properties: &HashMap<String, ParsedPropertyDecl>,
    ) -> Option<SvaDirective> {
        let colon_idx = line.find(':')?;
        let label = line[..colon_idx].split_whitespace().last()?.to_string();

        let assert_idx = line.find("assert property")?;
        let paren_start = line[assert_idx..].find('(')? + assert_idx;
        let paren_end = line[paren_start..].find(')')? + paren_start;
        let prop_ref = line[paren_start + 1..paren_end].trim();

        let mut error_msg = None;
        if let Some(err_idx) = line.find("$error(") {
            let err_start = line[err_idx..].find('"')? + err_idx + 1;
            let err_end = line[err_start..].find('"')? + err_start;
            error_msg = Some(line[err_start..err_end].to_string());
        }

        if let Some(decl) = properties.get(prop_ref) {
            Some(SvaDirective::new_assert(
                label,
                decl.clock_signal.clone(),
                decl.is_posedge,
                decl.property.clone(),
                error_msg,
            ))
        } else {
            // Inline property
            Some(SvaDirective::new_assert(
                label,
                "clk",
                true,
                Self::parse_property_expr(prop_ref),
                error_msg,
            ))
        }
    }

    fn parse_cover_line(
        line: &str,
        properties: &HashMap<String, ParsedPropertyDecl>,
    ) -> Option<SvaDirective> {
        let colon_idx = line.find(':')?;
        let label = line[..colon_idx].split_whitespace().last()?.to_string();

        let cover_idx = line.find("cover property")?;
        let paren_start = line[cover_idx..].find('(')? + cover_idx;
        let paren_end = line.rfind(')')?;
        let prop_body = line[paren_start + 1..paren_end].trim();

        if let Some(decl) = properties.get(prop_body) {
            Some(SvaDirective::new_cover(
                label,
                decl.clock_signal.clone(),
                decl.is_posedge,
                decl.property.clone(),
            ))
        } else {
            // Inline property with @(posedge clk)
            let (clock_signal, is_posedge, remainder) = if let Some(at_idx) = prop_body.find("@(") {
                let close_paren = prop_body[at_idx..].find(')')? + at_idx;
                let clock_str = &prop_body[at_idx + 2..close_paren];
                let (pos, sig) = if clock_str.contains("posedge") {
                    (true, clock_str.replace("posedge", "").trim().to_string())
                } else {
                    (false, clock_str.replace("negedge", "").trim().to_string())
                };
                (sig, pos, prop_body[close_paren + 1..].trim())
            } else {
                ("clk".to_string(), true, prop_body)
            };

            let mut remainder_str = remainder;
            let mut disable_cond = None;
            if remainder_str.starts_with("disable iff") {
                let d_open = remainder_str.find('(')?;
                let d_close = remainder_str.find(')')?;
                let cond_str = &remainder_str[d_open + 1..d_close];
                disable_cond = Some(Self::parse_expr(cond_str));
                remainder_str = remainder_str[d_close + 1..].trim();
            }

            let prop = Self::parse_property_expr(remainder_str);
            let final_prop = if let Some(cond) = disable_cond {
                SvaProperty::DisableIff {
                    condition: cond,
                    property: Box::new(prop),
                }
            } else {
                prop
            };

            Some(SvaDirective::new_cover(
                label,
                clock_signal,
                is_posedge,
                final_prop,
            ))
        }
    }

    /// Parses an SVA property expression containing `|->`, `|=>`, or pure sequence.
    pub fn parse_property_expr(expr: &str) -> SvaProperty {
        let trimmed = expr.trim().trim_end_matches(';').trim();

        if let Some(impl_idx) = trimmed.find("|->") {
            let ante_str = trimmed[..impl_idx].trim();
            let cons_str = trimmed[impl_idx + 3..].trim();
            let ante_seq = Self::parse_sequence_expr(ante_str);
            let cons_prop = Self::parse_property_expr(cons_str);
            SvaProperty::OverlappingImplication {
                antecedent: ante_seq,
                consequent: Box::new(cons_prop),
            }
        } else if let Some(impl_idx) = trimmed.find("|=>") {
            let ante_str = trimmed[..impl_idx].trim();
            let cons_str = trimmed[impl_idx + 3..].trim();
            let ante_seq = Self::parse_sequence_expr(ante_str);
            let cons_prop = Self::parse_property_expr(cons_str);
            SvaProperty::NonOverlappingImplication {
                antecedent: ante_seq,
                consequent: Box::new(cons_prop),
            }
        } else {
            SvaProperty::Seq(Self::parse_sequence_expr(trimmed))
        }
    }

    /// Parses a sequence expression, handling delays `##[min:max]` and repetition.
    pub fn parse_sequence_expr(expr: &str) -> SvaSequence {
        let trimmed = expr.trim();

        // Check for delay concatenation: seq1 ##[min:max] seq2 or seq1 ##delay seq2
        if let Some(hash_idx) = trimmed.find("##") {
            let left_str = trimmed[..hash_idx].trim();
            let rest = trimmed[hash_idx + 2..].trim();

            if rest.starts_with('[') {
                if let Some(close_bracket) = rest.find(']') {
                    let range_str = &rest[1..close_bracket];
                    let right_str = rest[close_bracket + 1..].trim();

                    let parts: Vec<&str> = range_str.split(':').collect();
                    let min: usize = parts[0].trim().parse().unwrap_or(0);
                    let max: Option<usize> = if parts.len() > 1 {
                        if parts[1].trim() == "$" {
                            None
                        } else {
                            parts[1].trim().parse().ok()
                        }
                    } else {
                        Some(min)
                    };

                    let left_seq = if left_str.is_empty() {
                        None
                    } else {
                        Some(Box::new(Self::parse_sequence_expr(left_str)))
                    };
                    let right_seq = Box::new(Self::parse_sequence_expr(right_str));

                    if let Some(left) = left_seq {
                        return SvaSequence::Concat {
                            left,
                            delay_min: min,
                            delay_max: max,
                            right: right_seq,
                        };
                    } else {
                        return SvaSequence::Delay {
                            min,
                            max,
                            seq: right_seq,
                        };
                    }
                }
            } else {
                // Fixed integer delay: ##1 seq
                let mut num_end = 0;
                while num_end < rest.len() && rest.as_bytes()[num_end].is_ascii_digit() {
                    num_end += 1;
                }
                if num_end > 0 {
                    let delay: usize = rest[..num_end].parse().unwrap_or(1);
                    let right_str = rest[num_end..].trim();
                    let right_seq = Box::new(Self::parse_sequence_expr(right_str));

                    if left_str.is_empty() {
                        return SvaSequence::Delay {
                            min: delay,
                            max: Some(delay),
                            seq: right_seq,
                        };
                    } else {
                        return SvaSequence::Concat {
                            left: Box::new(Self::parse_sequence_expr(left_str)),
                            delay_min: delay,
                            delay_max: Some(delay),
                            right: right_seq,
                        };
                    }
                }
            }
        }

        // Repetition: expr [*count]
        if let Some(rep_idx) = trimmed.find("[*") {
            let expr_str = trimmed[..rep_idx].trim();
            if let Some(pos) = trimmed[rep_idx..].find(']') {
                let close_b = pos + rep_idx;
                let count_str = &trimmed[rep_idx + 2..close_b];
                let count: usize = count_str.trim().parse().unwrap_or(1);
                return SvaSequence::ConsecutiveRepetition {
                    seq: Box::new(Self::parse_sequence_expr(expr_str)),
                    min: count,
                    max: Some(count),
                };
            }
        }

        SvaSequence::Expr(Self::parse_expr(trimmed))
    }

    /// Parses a boolean expression into `SvaExpr`.
    pub fn parse_expr(expr: &str) -> SvaExpr {
        let mut s = expr.trim();
        while s.starts_with('(') && s.ends_with(')') && Self::is_balanced(&s[1..s.len() - 1]) {
            s = s[1..s.len() - 1].trim();
        }

        // Logical OR: ||
        if let Some(pos) = Self::find_binary_op(s, "||") {
            let l = Self::parse_expr(&s[..pos]);
            let r = Self::parse_expr(&s[pos + 2..]);
            return SvaExpr::Or(Box::new(l), Box::new(r));
        }

        // Logical AND: &&
        if let Some(pos) = Self::find_binary_op(s, "&&") {
            let l = Self::parse_expr(&s[..pos]);
            let r = Self::parse_expr(&s[pos + 2..]);
            return SvaExpr::And(Box::new(l), Box::new(r));
        }

        // Equality: ==
        if let Some(pos) = Self::find_binary_op(s, "==") {
            let l = Self::parse_expr(&s[..pos]);
            let r = Self::parse_expr(&s[pos + 2..]);
            return SvaExpr::Eq(Box::new(l), Box::new(r));
        }

        // Inequality: !=
        if let Some(pos) = Self::find_binary_op(s, "!=") {
            let l = Self::parse_expr(&s[..pos]);
            let r = Self::parse_expr(&s[pos + 2..]);
            return SvaExpr::Neq(Box::new(l), Box::new(r));
        }

        // Inversion: !
        if s.starts_with('!') || s.starts_with('~') {
            return SvaExpr::Not(Box::new(Self::parse_expr(&s[1..])));
        }

        // Built-ins: $stable, $rose, $fell, $past, $isunknown
        if s.starts_with("$stable(") && s.ends_with(')') {
            let inner = s[8..s.len() - 1].trim();
            return SvaExpr::Stable(inner.to_string());
        }
        if s.starts_with("$rose(") && s.ends_with(')') {
            let inner = s[6..s.len() - 1].trim();
            return SvaExpr::Rose(inner.to_string());
        }
        if s.starts_with("$fell(") && s.ends_with(')') {
            let inner = s[6..s.len() - 1].trim();
            return SvaExpr::Fell(inner.to_string());
        }
        if s.starts_with("$isunknown(") && s.ends_with(')') {
            let inner = s[11..s.len() - 1].trim();
            return SvaExpr::IsUnknown(inner.to_string());
        }
        if s.starts_with("$past(") && s.ends_with(')') {
            let inner = s[6..s.len() - 1].trim();
            let parts: Vec<&str> = inner.split(',').collect();
            let sig = parts[0].trim().to_string();
            let cycles: usize = if parts.len() > 1 {
                parts[1].trim().parse().unwrap_or(1)
            } else {
                1
            };
            return SvaExpr::Past(sig, cycles);
        }

        // Literals: 1'b0, 1'b1, 0, 1
        if s == "1'b0" || s == "0" {
            return SvaExpr::Literal(Logic4Val::SCALAR_0);
        }
        if s == "1'b1" || s == "1" {
            return SvaExpr::Literal(Logic4Val::SCALAR_1);
        }

        SvaExpr::Signal(s.to_string())
    }

    fn is_balanced(s: &str) -> bool {
        let mut depth: i32 = 0;
        for c in s.chars() {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
        }
        depth == 0
    }

    fn find_binary_op(s: &str, op: &str) -> Option<usize> {
        let mut depth: i32 = 0;
        let bytes = s.as_bytes();
        let op_bytes = op.as_bytes();
        let len = bytes.len();
        let op_len = op_bytes.len();

        let mut i = 0;
        while i + op_len <= len {
            let b = bytes[i];
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
            } else if depth == 0 && &bytes[i..i + op_len] == op_bytes {
                return Some(i);
            }
            i += 1;
        }
        None
    }
}
