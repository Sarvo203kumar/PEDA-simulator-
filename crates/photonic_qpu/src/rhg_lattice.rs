//! 3D Foliated Raussendorf-Harrington-Goyal (RHG) Topological Surface Code Lattice.
//! Models fault-tolerant measurement-based quantum computing (MBQC) on a 3D spatiotemporal
//! cluster state lattice where logical qubits are protected by topological anyon boundary
//! conditions and logical gates are synthesized via defect line braiding.
//!
//! References:
//! - R. Raussendorf, J. Harrington, K. Goyal, "A fault-tolerant one-way quantum computer", Ann. Phys. (2006).
//! - J. M. Bombin, "Topological order and error correction in cluster states", arXiv:1311.0879.

use std::collections::{HashMap, HashSet};

/// 3D Spatial and Temporal Discrete Coordinates (x, y, t)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RhgCoord {
    pub x: usize,
    pub y: usize,
    pub t: usize,
}

impl RhgCoord {
    pub fn new(x: usize, y: usize, t: usize) -> Self {
        Self { x, y, t }
    }

    /// Manhattan distance in 3D spacetime: |dx| + |dy| + |dt|
    pub fn manhattan_distance(&self, other: &RhgCoord) -> usize {
        (self.x as isize - other.x as isize).abs() as usize
            + (self.y as isize - other.y as isize).abs() as usize
            + (self.t as isize - other.t as isize).abs() as usize
    }
}

/// Face orientation on the 3D cubic lattice
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceOrientation {
    /// Normal to X axis (parallel to Y-T plane)
    XNormal,
    /// Normal to Y axis (parallel to X-T plane)
    YNormal,
    /// Normal to T axis (parallel to X-Y plane)
    TNormal,
}

/// Physical state of an individual face qubit in the cluster state
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QubitState {
    /// Nominal state with physical measurement outcome (+1 or -1)
    Measured(i8),
    /// Lost photon (heralded erasure error)
    Erased,
    /// Carved out as part of a topological defect line (measured in Z-basis)
    DefectZ,
}

/// 3D Cubic Raussendorf-Harrington-Goyal (RHG) Topological Cluster State
#[derive(Clone, Debug)]
pub struct RhgLattice {
    pub lx: usize,
    pub ly: usize,
    pub lt: usize,
    /// Face qubits indexed by ((x, y, t), orientation)
    pub faces: HashMap<(RhgCoord, FaceOrientation), QubitState>,
    /// Set of cells that are part of defect tubes
    pub defect_cells: HashSet<RhgCoord>,
}

impl RhgLattice {
    /// Initializes an error-free 3D RHG cluster state with all face stabilizers initialized to +1
    pub fn new(lx: usize, ly: usize, lt: usize) -> Self {
        assert!(lx >= 2 && ly >= 2 && lt >= 2, "Lattice dimensions must be at least 2x2x2");
        let mut faces = HashMap::new();

        // Populate face qubits:
        // X-normal faces: (0..=lx, 0..ly, 0..lt)
        for x in 0..=lx {
            for y in 0..ly {
                for t in 0..lt {
                    faces.insert((RhgCoord::new(x, y, t), FaceOrientation::XNormal), QubitState::Measured(1));
                }
            }
        }

        // Y-normal faces: (0..lx, 0..=ly, 0..lt)
        for x in 0..lx {
            for y in 0..=ly {
                for t in 0..lt {
                    faces.insert((RhgCoord::new(x, y, t), FaceOrientation::YNormal), QubitState::Measured(1));
                }
            }
        }

        // T-normal faces: (0..lx, 0..ly, 0..=lt)
        for x in 0..lx {
            for y in 0..ly {
                for t in 0..=lt {
                    faces.insert((RhgCoord::new(x, y, t), FaceOrientation::TNormal), QubitState::Measured(1));
                }
            }
        }

        Self {
            lx,
            ly,
            lt,
            faces,
            defect_cells: HashSet::new(),
        }
    }

    /// Total number of physical face qubits in the 3D lattice
    pub fn total_qubits(&self) -> usize {
        self.faces.len()
    }

    /// Injects a Pauli Z error (bit flip of measurement outcome) on a specific face
    pub fn inject_pauli_error(&mut self, coord: RhgCoord, orient: FaceOrientation) {
        if let Some(state) = self.faces.get_mut(&(coord, orient)) {
            if let QubitState::Measured(val) = *state {
                *state = QubitState::Measured(-val);
            }
        }
    }

    /// Injects a physical photon loss (heralded erasure) on a specific face
    pub fn inject_erasure(&mut self, coord: RhgCoord, orient: FaceOrientation) {
        if let Some(state) = self.faces.get_mut(&(coord, orient)) {
            *state = QubitState::Erased;
        }
    }

    /// Evaluates the 3D cell stabilizer parity:
    /// S_c = prod_{f in \partial c} m_f
    /// In an error-free cluster state, S_c = +1 for all bulk cells.
    /// Returns 1 for even parity, -1 for odd parity (syndrome defect), or 0 if cell contains erased or defect qubits.
    pub fn evaluate_cell_stabilizer(&self, cell: &RhgCoord) -> i8 {
        if self.defect_cells.contains(cell) {
            return 0;
        }

        let x = cell.x;
        let y = cell.y;
        let t = cell.t;

        // 6 boundary faces of unit cube [x, x+1] x [y, y+1] x [t, t+1]
        let boundary = [
            (RhgCoord::new(x, y, t), FaceOrientation::XNormal),
            (RhgCoord::new(x + 1, y, t), FaceOrientation::XNormal),
            (RhgCoord::new(x, y, t), FaceOrientation::YNormal),
            (RhgCoord::new(x, y + 1, t), FaceOrientation::YNormal),
            (RhgCoord::new(x, y, t), FaceOrientation::TNormal),
            (RhgCoord::new(x, y, t + 1), FaceOrientation::TNormal),
        ];

        let mut parity = 1i8;
        for key in &boundary {
            match self.faces.get(key) {
                Some(QubitState::Measured(val)) => parity *= val,
                Some(QubitState::Erased) => return 0,   // Heralded erasure: syndrome undetermined
                Some(QubitState::DefectZ) => return 0,  // Defect boundary: check inactive
                None => return 0,
            }
        }
        parity
    }

    /// Scans all bulk cells and detects anyonic syndrome defects (where S_c = -1)
    pub fn detect_syndrome_defects(&self) -> Vec<RhgCoord> {
        let mut defects = Vec::new();
        for x in 0..self.lx {
            for y in 0..self.ly {
                for t in 0..self.lt {
                    let cell = RhgCoord::new(x, y, t);
                    if self.evaluate_cell_stabilizer(&cell) == -1 {
                        defects.push(cell);
                    }
                }
            }
        }
        defects
    }

    /// Greedy Minimum-Weight Syndrome Decoder:
    /// Pairs up detected syndrome defects using 3D Manhattan metric and applies corrective Pauli flips
    /// along the shortest lattice chain connecting each pair.
    pub fn decode_and_correct(&mut self) -> Result<usize, String> {
        let defects = self.detect_syndrome_defects();
        if defects.is_empty() {
            return Ok(0);
        }
        if defects.len() % 2 != 0 {
            // In a closed lattice, defects always appear in pairs. On boundaries, defect chains can terminate on boundaries.
            // For odd defects, pair the remaining one to the nearest boundary.
        }

        let mut corrections_applied = 0;
        let mut matched = vec![false; defects.len()];

        for i in 0..defects.len() {
            if matched[i] {
                continue;
            }
            let mut best_j = None;
            let mut min_dist = usize::MAX;

            for j in (i + 1)..defects.len() {
                if !matched[j] {
                    let dist = defects[i].manhattan_distance(&defects[j]);
                    if dist < min_dist {
                        min_dist = dist;
                        best_j = Some(j);
                    }
                }
            }

            if let Some(j) = best_j {
                matched[i] = true;
                matched[j] = true;

                // Trace shortest Manhattan chain from defects[i] to defects[j] and flip shared faces
                let c1 = defects[i];
                let c2 = defects[j];
                self.correct_path_between(&c1, &c2);
                corrections_applied += 1;
            } else {
                // Terminate solitary defect to lattice boundary
                matched[i] = true;
                self.correct_to_boundary(&defects[i]);
                corrections_applied += 1;
            }
        }

        // Verify that syndrome defects are resolved
        let residual_defects = self.detect_syndrome_defects();
        if !residual_defects.is_empty() {
            return Err(format!("Decoding incomplete: {} residual defects remain", residual_defects.len()));
        }

        Ok(corrections_applied)
    }

    fn correct_path_between(&mut self, c1: &RhgCoord, c2: &RhgCoord) {
        let mut curr = *c1;

        // Move along X
        while curr.x < c2.x {
            self.inject_pauli_error(RhgCoord::new(curr.x + 1, curr.y, curr.t), FaceOrientation::XNormal);
            curr.x += 1;
        }
        while curr.x > c2.x {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y, curr.t), FaceOrientation::XNormal);
            curr.x -= 1;
        }

        // Move along Y
        while curr.y < c2.y {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y + 1, curr.t), FaceOrientation::YNormal);
            curr.y += 1;
        }
        while curr.y > c2.y {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y, curr.t), FaceOrientation::YNormal);
            curr.y -= 1;
        }

        // Move along T
        while curr.t < c2.t {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y, curr.t + 1), FaceOrientation::TNormal);
            curr.t += 1;
        }
        while curr.t > c2.t {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y, curr.t), FaceOrientation::TNormal);
            curr.t -= 1;
        }
    }

    fn correct_to_boundary(&mut self, cell: &RhgCoord) {
        // Simple boundary discharge: flip face toward x=0 boundary
        let mut curr = *cell;
        while curr.x > 0 {
            self.inject_pauli_error(RhgCoord::new(curr.x, curr.y, curr.t), FaceOrientation::XNormal);
            curr.x -= 1;
        }
    }

    /// Carves out a topological defect line by setting all qubits in the specified cell volume to Z-basis measurement
    pub fn carve_defect_line(&mut self, trajectory: &[RhgCoord]) {
        for &cell in trajectory {
            self.defect_cells.insert(cell);
            let x = cell.x;
            let y = cell.y;
            let t = cell.t;

            let faces_to_carve = [
                (RhgCoord::new(x, y, t), FaceOrientation::XNormal),
                (RhgCoord::new(x + 1, y, t), FaceOrientation::XNormal),
                (RhgCoord::new(x, y, t), FaceOrientation::YNormal),
                (RhgCoord::new(x, y + 1, t), FaceOrientation::YNormal),
                (RhgCoord::new(x, y, t), FaceOrientation::TNormal),
                (RhgCoord::new(x, y, t + 1), FaceOrientation::TNormal),
            ];

            for key in &faces_to_carve {
                if let Some(state) = self.faces.get_mut(key) {
                    *state = QubitState::DefectZ;
                }
            }
        }
    }

    /// Computes the 3D topological winding number (braiding invariant) between two defect line worldlines.
    /// When defect line A winds around defect line B in spacetime, a logical CNOT / phase gate is synthesized.
    pub fn compute_braiding_winding_number(path_a: &[RhgCoord], path_b: &[RhgCoord]) -> f64 {
        assert!(path_a.len() >= 2 && path_b.len() >= 2);
        let mut total_angle = 0.0;

        // Project relative displacement vector into transverse X-Y plane as time t evolves
        let min_len = path_a.len().min(path_b.len());
        for i in 0..(min_len - 1) {
            let dx0 = path_a[i].x as f64 - path_b[i].x as f64;
            let dy0 = path_a[i].y as f64 - path_b[i].y as f64;

            let dx1 = path_a[i + 1].x as f64 - path_b[i + 1].x as f64;
            let dy1 = path_a[i + 1].y as f64 - path_b[i + 1].y as f64;

            let angle0 = dy0.atan2(dx0);
            let angle1 = dy1.atan2(dx1);

            let mut dtheta = angle1 - angle0;
            while dtheta > std::f64::consts::PI {
                dtheta -= 2.0 * std::f64::consts::PI;
            }
            while dtheta < -std::f64::consts::PI {
                dtheta += 2.0 * std::f64::consts::PI;
            }

            total_angle += dtheta;
        }

        total_angle / (2.0 * std::f64::consts::PI)
    }
}
