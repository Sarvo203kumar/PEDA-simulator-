//! Foundry PDK Specifications and Layer Maps.
//!
//! Provides foundry-accurate layer tables, physical design rules (DRC),
//! and process parameters for:
//! - SiEPIC / UBC Silicon Photonic PDK (220 nm SOI, 1550 nm TE/TM)
//! - AIM Photonics Platform (Full/Shallow etch, multi-level metals)
//! - GlobalFoundries Fotonix (9WG, 300 mm wafer platform)

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Major Silicon Photonic Foundry Platforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Foundry {
    SiEpicUbc,
    AimPhotonics,
    GfFotonix,
}

/// Purpose and nature of a GDSII mask layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LayerPurpose {
    WaveguideCore,
    WaveguideClad,
    SlabEtch,
    HeaterDoped,
    HeaterMetal,
    ViaContact,
    MetalPad,
    DeepTrench,
    PinRec,
    DevRec,
    TextAnnotation,
}

/// GDSII Layer Definition (Layer Number, Datatype, Purpose).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerDef {
    pub layer: u16,
    pub datatype: u16,
    pub name: String,
    pub purpose: LayerPurpose,
}

impl LayerDef {
    pub fn new(layer: u16, datatype: u16, name: impl Into<String>, purpose: LayerPurpose) -> Self {
        Self {
            layer,
            datatype,
            name: name.into(),
            purpose,
        }
    }
}

/// Physical Design Rules (DRC) for Silicon Photonic fabrication.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignRules {
    /// Minimum waveguide width in nanometers (typically 350 nm - 500 nm)
    pub min_waveguide_width_nm: f64,
    /// Minimum optical coupling gap in nanometers (typically 180 nm - 200 nm)
    pub min_coupling_gap_nm: f64,
    /// Minimum circular bend radius in micrometers (typically 5.0 um)
    pub min_bend_radius_um: f64,
    /// Minimum metal trace spacing in micrometers (typically 10.0 - 20.0 um)
    pub min_metal_spacing_um: f64,
    /// Minimum electrical pad dimension in micrometers (e.g. 80.0 um x 80.0 um)
    pub min_pad_dimension_um: f64,
}

/// Comprehensive Photonic Process Design Kit (PDK).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhotonicPdk {
    pub foundry: Foundry,
    pub version: String,
    pub nominal_wavelength_nm: f64,
    pub n_si: f64,
    pub n_sio2: f64,
    pub layers: HashMap<LayerPurpose, LayerDef>,
    pub rules: DesignRules,
}

impl PhotonicPdk {
    /// Canonical SiEPIC / UBC Silicon Photonic PDK:
    /// - 220 nm SOI strip (Layer 1/0)
    /// - 90 nm Slab rib (Layer 2/0)
    /// - TiN / Doped heater (Layer 11/0)
    /// - Metal 1 (Layer 12/0), Metal 2 (Layer 13/0)
    /// - PinRec (Layer 1/10), DevRec (Layer 68/0)
    pub fn siepic_ubc() -> Self {
        let mut layers = HashMap::new();
        layers.insert(LayerPurpose::WaveguideCore, LayerDef::new(1, 0, "Si_Strip", LayerPurpose::WaveguideCore));
        layers.insert(LayerPurpose::SlabEtch, LayerDef::new(2, 0, "Si_Rib_Slab", LayerPurpose::SlabEtch));
        layers.insert(LayerPurpose::HeaterDoped, LayerDef::new(11, 0, "Heater_TiN", LayerPurpose::HeaterDoped));
        layers.insert(LayerPurpose::ViaContact, LayerDef::new(12, 0, "Via_Contact", LayerPurpose::ViaContact));
        layers.insert(LayerPurpose::MetalPad, LayerDef::new(13, 0, "Metal_Pad", LayerPurpose::MetalPad));
        layers.insert(LayerPurpose::DeepTrench, LayerDef::new(21, 0, "Oxide_Undercut", LayerPurpose::DeepTrench));
        layers.insert(LayerPurpose::PinRec, LayerDef::new(1, 10, "PinRec", LayerPurpose::PinRec));
        layers.insert(LayerPurpose::DevRec, LayerDef::new(68, 0, "DevRec", LayerPurpose::DevRec));
        layers.insert(LayerPurpose::TextAnnotation, LayerDef::new(10, 0, "Text", LayerPurpose::TextAnnotation));

        let rules = DesignRules {
            min_waveguide_width_nm: 350.0,
            min_coupling_gap_nm: 200.0,
            min_bend_radius_um: 5.0,
            min_metal_spacing_um: 15.0,
            min_pad_dimension_um: 80.0,
        };

        Self {
            foundry: Foundry::SiEpicUbc,
            version: "v2.1.0".to_string(),
            nominal_wavelength_nm: 1550.0,
            n_si: 3.476,
            n_sio2: 1.444,
            layers,
            rules,
        }
    }

    /// AIM Photonics Foundry PDK:
    pub fn aim_photonics() -> Self {
        let mut layers = HashMap::new();
        layers.insert(LayerPurpose::WaveguideCore, LayerDef::new(20, 0, "SE_FullEtch", LayerPurpose::WaveguideCore));
        layers.insert(LayerPurpose::SlabEtch, LayerDef::new(21, 0, "CE_PartialEtch", LayerPurpose::SlabEtch));
        layers.insert(LayerPurpose::HeaterDoped, LayerDef::new(40, 0, "Heater", LayerPurpose::HeaterDoped));
        layers.insert(LayerPurpose::MetalPad, LayerDef::new(50, 0, "Metal1", LayerPurpose::MetalPad));
        layers.insert(LayerPurpose::PinRec, LayerDef::new(99, 1, "OptPin", LayerPurpose::PinRec));
        layers.insert(LayerPurpose::DevRec, LayerDef::new(99, 2, "DevRec", LayerPurpose::DevRec));

        let rules = DesignRules {
            min_waveguide_width_nm: 380.0,
            min_coupling_gap_nm: 180.0,
            min_bend_radius_um: 5.0,
            min_metal_spacing_um: 10.0,
            min_pad_dimension_um: 75.0,
        };

        Self {
            foundry: Foundry::AimPhotonics,
            version: "v4.0.0".to_string(),
            nominal_wavelength_nm: 1550.0,
            n_si: 3.476,
            n_sio2: 1.444,
            layers,
            rules,
        }
    }

    /// GlobalFoundries Fotonix (9WG) Platform:
    pub fn gf_fotonix() -> Self {
        let mut layers = HashMap::new();
        layers.insert(LayerPurpose::WaveguideCore, LayerDef::new(100, 0, "Si_Core", LayerPurpose::WaveguideCore));
        layers.insert(LayerPurpose::SlabEtch, LayerDef::new(101, 0, "Si_Slab", LayerPurpose::SlabEtch));
        layers.insert(LayerPurpose::HeaterDoped, LayerDef::new(110, 0, "Poly_Heater", LayerPurpose::HeaterDoped));
        layers.insert(LayerPurpose::MetalPad, LayerDef::new(130, 0, "TopMetal_Cu", LayerPurpose::MetalPad));
        layers.insert(LayerPurpose::PinRec, LayerDef::new(200, 0, "OptPin", LayerPurpose::PinRec));
        layers.insert(LayerPurpose::DevRec, LayerDef::new(201, 0, "DevRec", LayerPurpose::DevRec));

        let rules = DesignRules {
            min_waveguide_width_nm: 300.0,
            min_coupling_gap_nm: 150.0,
            min_bend_radius_um: 5.0,
            min_metal_spacing_um: 8.0,
            min_pad_dimension_um: 60.0,
        };

        Self {
            foundry: Foundry::GfFotonix,
            version: "v1.2.0".to_string(),
            nominal_wavelength_nm: 1550.0,
            n_si: 3.476,
            n_sio2: 1.444,
            layers,
            rules,
        }
    }

    /// Looks up the GDSII layer number and datatype for a given purpose.
    pub fn get_layer(&self, purpose: LayerPurpose) -> Option<(u16, u16)> {
        self.layers.get(&purpose).map(|l| (l.layer, l.datatype))
    }
}
