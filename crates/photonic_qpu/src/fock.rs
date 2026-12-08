//! Fock state representation and combinatorial basis enumeration for photonic quantum states.

use std::fmt;

/// Represents a Fock state: |n_0, n_1, ..., n_{m-1}> with a specific photon number in each optical mode.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FockState {
    pub modes: Vec<usize>,
}

impl FockState {
    pub fn new(modes: Vec<usize>) -> Self {
        Self { modes }
    }

    pub fn num_modes(&self) -> usize {
        self.modes.len()
    }

    pub fn total_photons(&self) -> usize {
        self.modes.iter().sum()
    }

    /// Factorial product: prod(n_i!)
    pub fn factorial_prod(&self) -> f64 {
        let mut prod: f64 = 1.0;
        for &n in &self.modes {
            let mut f = 1.0;
            for k in 2..=n {
                f *= k as f64;
            }
            prod *= f;
        }
        prod
    }

    /// Generates all possible Fock states with `n_photons` distributed over `m_modes`.
    pub fn generate_basis(m_modes: usize, n_photons: usize) -> Vec<FockState> {
        let mut results = Vec::new();
        let mut current = vec![0; m_modes];
        Self::recurse_basis(0, m_modes, n_photons, &mut current, &mut results);
        results
    }

    fn recurse_basis(
        mode_idx: usize,
        m_modes: usize,
        remaining_photons: usize,
        current: &mut Vec<usize>,
        results: &mut Vec<FockState>,
    ) {
        if mode_idx == m_modes - 1 {
            current[mode_idx] = remaining_photons;
            results.push(FockState::new(current.clone()));
            return;
        }

        for k in 0..=remaining_photons {
            current[mode_idx] = k;
            Self::recurse_basis(mode_idx + 1, m_modes, remaining_photons - k, current, results);
        }
    }
}

impl fmt::Display for FockState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "|")?;
        for (i, &count) in self.modes.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{}", count)?;
        }
        write!(f, ">")
    }
}

impl fmt::Debug for FockState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self)
    }
}
