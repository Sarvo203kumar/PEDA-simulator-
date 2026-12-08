//! # diff_photonic_cpo: Co-Packaged Optics & 3D Heterogeneous Chiplet Interconnect
//! Implements UCIe-A electrical-to-optical PHY modeling, multi-die dynamic electro-thermal
//! crosstalk simulation with closed-loop micro-heater tuning, and DWDM link budget analysis.

pub mod ucie_phy;
pub mod thermal_crosstalk;
pub mod dwdm_link;

pub use ucie_phy::{ModulationFormat, UciePhyConfig, EyeDiagramReport, UciePhyEngine};
pub use thermal_crosstalk::{ThermalCpoConfig, ThermalCpoReport, ThermalCpoEngine};
pub use dwdm_link::{DwdmLinkConfig, DwdmLinkReport, DwdmLinkEngine};
