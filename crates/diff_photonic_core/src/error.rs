//! Error types for the differentiable photonic EDA framework.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PhotonicError {
    DimensionMismatch { expected: usize, found: usize },
    SingularMatrix(String),
    NonPassiveMatrix { max_singular_value: f64 },
    NonReciprocalMatrix { max_asymmetry: f64 },
    PortNotFound(String),
    DuplicatePort(String),
    IllegalConnection(String),
    DanglingPort(String),
    InvalidParameter { name: String, reason: String },
    SimulationError(String),
    IoError(String),
}

impl fmt::Display for PhotonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionMismatch { expected, found } => {
                write!(f, "Dimension mismatch: expected {expected}, found {found}")
            }
            Self::SingularMatrix(msg) => write!(f, "Singular or uninvertible matrix: {msg}"),
            Self::NonPassiveMatrix { max_singular_value } => {
                write!(f, "Matrix violates passivity: max singular value {max_singular_value:.6} > 1.0")
            }
            Self::NonReciprocalMatrix { max_asymmetry } => {
                write!(f, "Matrix violates reciprocity: max asymmetry |S_ij - S_ji| = {max_asymmetry:.6e}")
            }
            Self::PortNotFound(port) => write!(f, "Optical port not found: '{port}'"),
            Self::DuplicatePort(port) => write!(f, "Duplicate optical port: '{port}'"),
            Self::IllegalConnection(msg) => write!(f, "Illegal optical connection: {msg}"),
            Self::DanglingPort(port) => write!(f, "Dangling unrouted optical port: '{port}'"),
            Self::InvalidParameter { name, reason } => {
                write!(f, "Invalid parameter '{name}': {reason}")
            }
            Self::SimulationError(msg) => write!(f, "Simulation error: {msg}"),
            Self::IoError(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for PhotonicError {}

pub type Result<T> = std::result::Result<T, PhotonicError>;
