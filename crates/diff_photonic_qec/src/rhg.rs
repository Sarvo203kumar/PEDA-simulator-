//! # 3D Raussendorf-Harrington-Gottesman (RHG) Topological Cluster State
//! Represents 3D cubic optical measurement-based quantum computing lattices,
//! primal/dual error surfaces, and topological syndrome defect extraction.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LatticeCoord {
    pub x: usize,
    pub y: usize,
    pub z: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauliError {
    None,
    X,
    Y,
    Z,
}

#[derive(Debug, Clone)]
pub struct RhgLattice {
    pub size_x: usize,
    pub size_y: usize,
    pub size_z: usize,
    /// Physical error on each lattice site (x, y, z)
    pub errors: Vec<Vec<Vec<PauliError>>>,
}

impl RhgLattice {
    pub fn new(size_x: usize, size_y: usize, size_z: usize) -> Self {
        let errors = vec![vec![vec![PauliError::None; size_z]; size_y]; size_x];
        Self {
            size_x,
            size_y,
            size_z,
            errors,
        }
    }

    /// Injects random independent Pauli errors with probability p_error.
    pub fn inject_errors(&mut self, p_error: f64) {
        for x in 0..self.size_x {
            for y in 0..self.size_y {
                for z in 0..self.size_z {
                    // Deterministic pseudo-random generation
                    let seed = ((x * 73856093) ^ (y * 19349663) ^ (z * 83492791)) as f64;
                    let rand_val = (seed.sin() * 43758.5453).fract().abs();

                    if rand_val < p_error {
                        // 1/3 chance of X, Y, or Z
                        let err_type = (rand_val * 3.0 / p_error) as u32;
                        self.errors[x][y][z] = match err_type {
                            0 => PauliError::X,
                            1 => PauliError::Y,
                            _ => PauliError::Z,
                        };
                    } else {
                        self.errors[x][y][z] = PauliError::None;
                    }
                }
            }
        }
    }

    /// Manually injects a specific Pauli error on a specific site.
    pub fn set_error(&mut self, coord: LatticeCoord, error: PauliError) {
        if coord.x < self.size_x && coord.y < self.size_y && coord.z < self.size_z {
            self.errors[coord.x][coord.y][coord.z] = error;
        }
    }

    /// Extracts primal syndrome defect coordinates (locations where parity check fails).
    pub fn extract_primal_defects(&self) -> Vec<LatticeCoord> {
        let mut defects = Vec::new();

        // Parity checks around elementary cubes
        for x in 0..self.size_x.saturating_sub(1) {
            for y in 0..self.size_y.saturating_sub(1) {
                for z in 0..self.size_z.saturating_sub(1) {
                    let mut error_count = 0;
                    // Check edges of the unit cube
                    let cube_sites = [
                        (x, y, z), (x + 1, y, z), (x, y + 1, z), (x, y, z + 1),
                        (x + 1, y + 1, z), (x + 1, y, z + 1), (x, y + 1, z + 1), (x + 1, y + 1, z + 1)
                    ];

                    for &(cx, cy, cz) in &cube_sites {
                        match self.errors[cx][cy][cz] {
                            PauliError::X | PauliError::Y => error_count += 1,
                            _ => {}
                        }
                    }

                    if error_count % 2 == 1 {
                        defects.push(LatticeCoord { x, y, z });
                    }
                }
            }
        }

        defects
    }

    /// Manhattan distance between two defects in the 3D lattice.
    pub fn distance(c1: &LatticeCoord, c2: &LatticeCoord) -> usize {
        (c1.x as isize - c2.x as isize).unsigned_abs()
            + (c1.y as isize - c2.y as isize).unsigned_abs()
            + (c1.z as isize - c2.z as isize).unsigned_abs()
    }
}
