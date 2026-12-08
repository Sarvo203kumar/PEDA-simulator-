//! IEEE 1800-2023 § 28 8-Level Drive Strength Resolution
//!
//! Resolves multiple drivers on physical nets according to strength hierarchies:
//! - Supply (7), Strong (6), Pull (5), Large (4), Weak (3), Medium (2), Small (1), HighZ (0)
//! - Net types: `wire` (Table 28-4), `wor` (Table 28-5), `wand` (Table 28-6), `trireg` (charge retention).

use crate::logic4::Logic4Val;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriveStrength {
    HighZ = 0,
    Small = 1,
    Medium = 2,
    Weak = 3,
    Large = 4,
    Pull = 5,
    Strong = 6,
    Supply = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NetKind {
    Wire,
    Wor,
    Wand,
    Trireg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverVal {
    pub value: Logic4Val,
    pub strength0: DriveStrength,
    pub strength1: DriveStrength,
}

impl DriverVal {
    pub const fn new(value: Logic4Val, strength0: DriveStrength, strength1: DriveStrength) -> Self {
        Self { value, strength0, strength1 }
    }

    #[inline]
    pub fn effective_strength(&self) -> DriveStrength {
        let is_z = (self.value.aval & 1) == 0 && (self.value.bval & 1) != 0;
        let is_1 = (self.value.aval & 1) != 0 && (self.value.bval & 1) == 0;
        let is_0 = (self.value.aval & 1) == 0 && (self.value.bval & 1) == 0;

        if is_z {
            DriveStrength::HighZ
        } else if is_1 {
            self.strength1
        } else if is_0 {
            self.strength0
        } else {
            // Unknown X uses minimum of str0 and str1
            if (self.strength0 as u8) < (self.strength1 as u8) {
                self.strength0
            } else {
                self.strength1
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriregState {
    pub charge: Logic4Val,
    pub strength: DriveStrength,
    pub decay_time: u64,
}

/// Normalizes any `Logic4Val` (scalar or vector word) to its 1-bit scalar state:
/// - Bit 0 is 1: `Logic4Val::SCALAR_1`
/// - Bit 0 is 0: `Logic4Val::SCALAR_0`
/// - Bit 0 is Z: `Logic4Val::SCALAR_Z`
/// - Bit 0 is X: `Logic4Val::SCALAR_X`
#[inline(always)]
pub fn normalize_scalar(v: Logic4Val) -> Logic4Val {
    if (v.bval & 1) != 0 {
        if (v.aval & 1) == 0 {
            Logic4Val::SCALAR_Z
        } else {
            Logic4Val::SCALAR_X
        }
    } else if (v.aval & 1) != 0 {
        Logic4Val::SCALAR_1
    } else {
        Logic4Val::SCALAR_0
    }
}

/// Resolves a net driven by zero or more drivers according to IEEE 1800-2023 § 28.
pub fn resolve_net_strength(
    kind: NetKind,
    drivers: &[DriverVal],
    trireg: Option<&TriregState>,
) -> Logic4Val {
    if drivers.is_empty() {
        return match kind {
            NetKind::Trireg => trireg.map_or(Logic4Val::SCALAR_Z, |t| normalize_scalar(t.charge)),
            _ => Logic4Val::SCALAR_Z,
        };
    }

    // Filter active (non-HighZ) drivers
    let mut max_str = DriveStrength::HighZ;
    for d in drivers {
        let str_val = d.effective_strength();
        if str_val > max_str {
            max_str = str_val;
        }
    }

    if max_str == DriveStrength::HighZ {
        return match kind {
            NetKind::Trireg => trireg.map_or(Logic4Val::SCALAR_Z, |t| normalize_scalar(t.charge)),
            _ => Logic4Val::SCALAR_Z,
        };
    }

    // Accumulate dominant drivers of max_str
    let mut dominant_val: Option<Logic4Val> = None;

    let is_1 = |v: Logic4Val| (v.aval & 1) != 0 && (v.bval & 1) == 0;
    let is_0 = |v: Logic4Val| (v.aval & 1) == 0 && (v.bval & 1) == 0;

    for d in drivers {
        if d.effective_strength() == max_str {
            let v = d.value;
            dominant_val = Some(match dominant_val {
                None => normalize_scalar(v),
                Some(acc) => match kind {
                    NetKind::Wire => {
                        // Table 28-4: 0 vs 0 -> 0; 1 vs 1 -> 1; 1 vs 0 -> X; any X -> X
                        if is_1(acc) && is_1(v) {
                            Logic4Val::SCALAR_1
                        } else if is_0(acc) && is_0(v) {
                            Logic4Val::SCALAR_0
                        } else {
                            Logic4Val::SCALAR_X
                        }
                    }
                    NetKind::Wor => {
                        // Table 28-5: 1 vs 0 -> 1; 1 vs 1 -> 1; 1 vs X -> 1; 0 vs 0 -> 0; 0 vs X -> X; X vs X -> X
                        if is_1(acc) || is_1(v) {
                            Logic4Val::SCALAR_1
                        } else if is_0(acc) && is_0(v) {
                            Logic4Val::SCALAR_0
                        } else {
                            Logic4Val::SCALAR_X
                        }
                    }
                    NetKind::Wand => {
                        // Table 28-6: 0 vs 1 -> 0; 0 vs 0 -> 0; 0 vs X -> 0; 1 vs 1 -> 1; 1 vs X -> X; X vs X -> X
                        if is_0(acc) || is_0(v) {
                            Logic4Val::SCALAR_0
                        } else if is_1(acc) && is_1(v) {
                            Logic4Val::SCALAR_1
                        } else {
                            Logic4Val::SCALAR_X
                        }
                    }
                    NetKind::Trireg => {
                        if is_1(acc) && is_1(v) {
                            Logic4Val::SCALAR_1
                        } else if is_0(acc) && is_0(v) {
                            Logic4Val::SCALAR_0
                        } else {
                            Logic4Val::SCALAR_X
                        }
                    }
                },
            });
        }
    }

    dominant_val.unwrap_or(Logic4Val::SCALAR_Z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wor_vector_and_scalar_resolution() {
        let d_vec1 = DriverVal::new(Logic4Val::ONE, DriveStrength::Strong, DriveStrength::Strong);
        let d_scal1 = DriverVal::new(Logic4Val::SCALAR_1, DriveStrength::Strong, DriveStrength::Strong);
        let d_vec0 = DriverVal::new(Logic4Val::ZERO, DriveStrength::Strong, DriveStrength::Strong);
        let d_scal0 = DriverVal::new(Logic4Val::SCALAR_0, DriveStrength::Strong, DriveStrength::Strong);
        let d_vecx = DriverVal::new(Logic4Val::X, DriveStrength::Strong, DriveStrength::Strong);
        let d_scalx = DriverVal::new(Logic4Val::SCALAR_X, DriveStrength::Strong, DriveStrength::Strong);

        // Wor: 1 vs 1 -> 1 (vector & scalar combinations)
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec1, d_vec1], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec1, d_scal1], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_scal1, d_scal1], None), Logic4Val::SCALAR_1);

        // Wor: 1 vs 0 -> 1
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec1, d_vec0], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_scal0, d_vec1], None), Logic4Val::SCALAR_1);

        // Wor: 1 vs X -> 1
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec1, d_vecx], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_scalx, d_scal1], None), Logic4Val::SCALAR_1);

        // Wor: 0 vs 0 -> 0
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec0, d_vec0], None), Logic4Val::SCALAR_0);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_scal0, d_vec0], None), Logic4Val::SCALAR_0);

        // Wor: 0 vs X -> X
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vec0, d_vecx], None), Logic4Val::SCALAR_X);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_scalx, d_scal0], None), Logic4Val::SCALAR_X);

        // Wor: X vs X -> X
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_vecx, d_vecx], None), Logic4Val::SCALAR_X);
    }

    #[test]
    fn test_wand_vector_and_scalar_resolution() {
        let d_vec1 = DriverVal::new(Logic4Val::ONE, DriveStrength::Strong, DriveStrength::Strong);
        let d_scal1 = DriverVal::new(Logic4Val::SCALAR_1, DriveStrength::Strong, DriveStrength::Strong);
        let d_vec0 = DriverVal::new(Logic4Val::ZERO, DriveStrength::Strong, DriveStrength::Strong);
        let d_scal0 = DriverVal::new(Logic4Val::SCALAR_0, DriveStrength::Strong, DriveStrength::Strong);
        let d_vecx = DriverVal::new(Logic4Val::X, DriveStrength::Strong, DriveStrength::Strong);
        let d_scalx = DriverVal::new(Logic4Val::SCALAR_X, DriveStrength::Strong, DriveStrength::Strong);

        // Wand: 1 vs 1 -> 1 (vector & scalar combinations)
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec1, d_vec1], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec1, d_scal1], None), Logic4Val::SCALAR_1);

        // Wand: 0 vs 1 -> 0
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec0, d_vec1], None), Logic4Val::SCALAR_0);
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_scal1, d_vec0], None), Logic4Val::SCALAR_0);

        // Wand: 0 vs X -> 0
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec0, d_vecx], None), Logic4Val::SCALAR_0);
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_scalx, d_scal0], None), Logic4Val::SCALAR_0);

        // Wand: 1 vs X -> X
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec1, d_vecx], None), Logic4Val::SCALAR_X);
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_scalx, d_scal1], None), Logic4Val::SCALAR_X);

        // Wand: 0 vs 0 -> 0
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_vec0, d_vec0], None), Logic4Val::SCALAR_0);
    }

    #[test]
    fn test_wire_vector_and_scalar_resolution() {
        let d_vec1 = DriverVal::new(Logic4Val::ONE, DriveStrength::Strong, DriveStrength::Strong);
        let d_scal1 = DriverVal::new(Logic4Val::SCALAR_1, DriveStrength::Strong, DriveStrength::Strong);
        let d_vec0 = DriverVal::new(Logic4Val::ZERO, DriveStrength::Strong, DriveStrength::Strong);

        assert_eq!(resolve_net_strength(NetKind::Wire, &[d_vec1, d_vec1], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wire, &[d_vec1, d_scal1], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wire, &[d_vec1, d_vec0], None), Logic4Val::SCALAR_X);
    }

    #[test]
    fn test_drive_strength_dominance() {
        let d_supply1 = DriverVal::new(Logic4Val::ONE, DriveStrength::Supply, DriveStrength::Supply);
        let d_strong0 = DriverVal::new(Logic4Val::ZERO, DriveStrength::Strong, DriveStrength::Strong);

        // Supply 1 beats Strong 0 on Wire, Wor, and Wand
        assert_eq!(resolve_net_strength(NetKind::Wire, &[d_supply1, d_strong0], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wor, &[d_supply1, d_strong0], None), Logic4Val::SCALAR_1);
        assert_eq!(resolve_net_strength(NetKind::Wand, &[d_supply1, d_strong0], None), Logic4Val::SCALAR_1);
    }

    #[test]
    fn test_highz_and_trireg() {
        let d_z = DriverVal::new(Logic4Val::Z, DriveStrength::HighZ, DriveStrength::HighZ);
        assert_eq!(resolve_net_strength(NetKind::Wire, &[d_z], None), Logic4Val::SCALAR_Z);
        assert_eq!(resolve_net_strength(NetKind::Wire, &[], None), Logic4Val::SCALAR_Z);

        let tr = TriregState {
            charge: Logic4Val::ONE,
            strength: DriveStrength::Large,
            decay_time: 1000,
        };
        assert_eq!(resolve_net_strength(NetKind::Trireg, &[], Some(&tr)), Logic4Val::SCALAR_1);
    }
}
