//! Photonic circuit representation, component instances, and connection topology.

use diff_photonic_core::{PhotonicError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A physical optical connection linking two component ports.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Connection {
    pub from: String, // e.g. "wg1.out"
    pub to: String,   // e.g. "ring1.in"
}

impl Connection {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// An external circuit port mapped to an internal component port.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalPort {
    pub name: String,    // e.g. "in0"
    pub maps_to: String, // e.g. "dc_in.in0"
}

impl ExternalPort {
    pub fn new(name: impl Into<String>, maps_to: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            maps_to: maps_to.into(),
        }
    }
}

/// Component instance inside a circuit netlist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentInstance {
    pub id: String,
    pub model_type: String,
    pub port_names: Vec<String>,
    pub parameters: HashMap<String, f64>,
}

impl ComponentInstance {
    pub fn new(id: impl Into<String>, model_type: impl Into<String>, port_names: Vec<String>) -> Self {
        Self {
            id: id.into(),
            model_type: model_type.into(),
            port_names,
            parameters: HashMap::new(),
        }
    }

    pub fn with_param(mut self, key: impl Into<String>, val: f64) -> Self {
        self.parameters.insert(key.into(), val);
        self
    }
}

/// Photonic integrated circuit netlist.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CircuitNetlist {
    pub name: String,
    pub components: HashMap<String, ComponentInstance>,
    pub connections: Vec<Connection>,
    pub external_ports: Vec<ExternalPort>,
}

impl CircuitNetlist {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            components: HashMap::new(),
            connections: Vec::new(),
            external_ports: Vec::new(),
        }
    }

    pub fn add_component(&mut self, comp: ComponentInstance) -> Result<()> {
        if self.components.contains_key(&comp.id) {
            return Err(PhotonicError::DuplicatePort(format!(
                "Component ID '{}' already exists",
                comp.id
            )));
        }
        self.components.insert(comp.id.clone(), comp);
        Ok(())
    }

    pub fn connect(&mut self, from: impl Into<String>, to: impl Into<String>) -> Result<()> {
        let from_str = from.into();
        let to_str = to.into();

        // Validate that ports exist in components
        self.validate_port_exists(&from_str)?;
        self.validate_port_exists(&to_str)?;

        self.connections.push(Connection::new(from_str, to_str));
        Ok(())
    }

    pub fn expose_port(&mut self, name: impl Into<String>, maps_to: impl Into<String>) -> Result<()> {
        let maps_str = maps_to.into();
        self.validate_port_exists(&maps_str)?;
        self.external_ports.push(ExternalPort::new(name, maps_str));
        Ok(())
    }

    fn validate_port_exists(&self, full_port: &str) -> Result<()> {
        let parts: Vec<&str> = full_port.split('.').collect();
        if parts.len() != 2 {
            return Err(PhotonicError::PortNotFound(format!(
                "Invalid port format '{full_port}'. Expected 'component.port'"
            )));
        }
        let comp_id = parts[0];
        let port_name = parts[1];

        let comp = self
            .components
            .get(comp_id)
            .ok_or_else(|| PhotonicError::PortNotFound(format!("Component '{comp_id}' not found")))?;

        if !comp.port_names.iter().any(|p| p == port_name) {
            return Err(PhotonicError::PortNotFound(format!(
                "Port '{port_name}' not found on component '{comp_id}'"
            )));
        }
        Ok(())
    }
}
