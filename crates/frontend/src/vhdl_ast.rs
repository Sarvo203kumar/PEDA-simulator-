//! # IEEE 1076 VHDL Abstract Syntax Tree (AST)
//!
//! Standards-compliant AST definitions for VHDL-2008 and VHDL-2019:
//! - Primary design units: Entities, Architectures, Packages, Configurations.
//! - Interfaces: Ports, Generics, Signals, Constants.
//! - Structural hierarchy: Component declarations, Component instantiations (`port map`, `generic map`).
//! - Behavioral concurrency: Processes, Sensitivity lists, Concurrent signal assignments.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VhdlPortDirection {
    In,
    Out,
    InOut,
    Buffer,
}

impl VhdlPortDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            VhdlPortDirection::In => "in",
            VhdlPortDirection::Out => "out",
            VhdlPortDirection::InOut => "inout",
            VhdlPortDirection::Buffer => "buffer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlPort {
    pub name: String,
    pub direction: VhdlPortDirection,
    pub type_name: String,
    pub width: usize,
    pub default_val: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlGeneric {
    pub name: String,
    pub type_name: String,
    pub default_val: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlEntity {
    pub name: String,
    pub generics: Vec<VhdlGeneric>,
    pub ports: Vec<VhdlPort>,
}

impl VhdlEntity {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            generics: Vec::new(),
            ports: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlSignal {
    pub name: String,
    pub type_name: String,
    pub width: usize,
    pub default_val: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlComponentDecl {
    pub name: String,
    pub generics: Vec<VhdlGeneric>,
    pub ports: Vec<VhdlPort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlComponentInst {
    pub inst_name: String,
    pub component_name: String,
    pub generic_map: Vec<(String, i64)>,
    pub port_map: Vec<(String, String)>, // (formal, actual)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VhdlStatement {
    SignalAssign {
        target: String,
        expr: String,
        delay_ps: Option<u64>,
    },
    IfElse {
        condition: String,
        then_branch: Vec<VhdlStatement>,
        else_branch: Option<Vec<VhdlStatement>>,
    },
    CaseWhen {
        selector: String,
        arms: Vec<(String, Vec<VhdlStatement>)>,
    },
    Wait {
        on_signals: Vec<String>,
        until_condition: Option<String>,
        for_time_ps: Option<u64>,
    },
    Report {
        message: String,
        severity: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlProcess {
    pub label: Option<String>,
    pub sensitivity_list: Vec<String>,
    pub statements: Vec<VhdlStatement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VhdlArchitecture {
    pub name: String,
    pub entity_name: String,
    pub signals: Vec<VhdlSignal>,
    pub components: Vec<VhdlComponentDecl>,
    pub instantiations: Vec<VhdlComponentInst>,
    pub processes: Vec<VhdlProcess>,
    pub concurrent_assignments: Vec<(String, String)>, // (target, expr)
}

impl VhdlArchitecture {
    pub fn new(name: &str, entity_name: &str) -> Self {
        Self {
            name: name.to_string(),
            entity_name: entity_name.to_string(),
            signals: Vec::new(),
            components: Vec::new(),
            instantiations: Vec::new(),
            processes: Vec::new(),
            concurrent_assignments: Vec::new(),
        }
    }
}

/// A complete VHDL design unit container.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VhdlDesignUnit {
    pub entities: Vec<VhdlEntity>,
    pub architectures: Vec<VhdlArchitecture>,
}

impl VhdlDesignUnit {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            architectures: Vec::new(),
        }
    }

    pub fn find_entity(&self, name: &str) -> Option<&VhdlEntity> {
        self.entities.iter().find(|e| e.name.eq_ignore_ascii_case(name))
    }

    pub fn find_architecture(&self, entity_name: &str, arch_name: Option<&str>) -> Option<&VhdlArchitecture> {
        self.architectures.iter().find(|a| {
            a.entity_name.eq_ignore_ascii_case(entity_name)
                && arch_name.map_or(true, |an| a.name.eq_ignore_ascii_case(an))
        })
    }
}
