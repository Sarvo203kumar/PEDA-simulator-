/// 2D Grid for spatial simulation fields (intensity, elevation, temperature, etc.)
#[derive(Debug, Clone)]
pub struct Grid2D<T> {
    pub width: usize,
    pub height: usize,
    pub dx: f64, // Grid resolution in meters or microns
    pub dy: f64,
    pub data: Vec<T>,
}

impl<T: Clone + Default> Grid2D<T> {
    pub fn new(width: usize, height: usize, dx: f64, dy: f64, init_val: T) -> Self {
        Self {
            width,
            height,
            dx,
            dy,
            data: vec![init_val; width * height],
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> &T {
        &self.data[y * self.width + x]
    }

    #[inline]
    pub fn get_mut(&mut self, x: usize, y: usize) -> &mut T {
        &mut self.data[y * self.width + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, val: T) {
        self.data[y * self.width + x] = val;
    }
}

/// Optical Proximity & Lithography Aerial Image Simulator
pub struct LithoSimulator {
    pub wavelength_nm: f64,
    pub numerical_aperture: f64,
    pub sigma_um: f64,
    pub threshold: f64,
}

impl Default for LithoSimulator {
    fn default() -> Self {
        Self {
            wavelength_nm: 193.0, // ArF immersion
            numerical_aperture: 1.35,
            sigma_um: 0.05, // 50 nm optical blur
            threshold: 0.35, // Aerial intensity resist threshold
        }
    }
}

impl LithoSimulator {
    pub fn new(sigma_um: f64, threshold: f64) -> Self {
        Self {
            wavelength_nm: 193.0,
            numerical_aperture: 1.35,
            sigma_um,
            threshold,
        }
    }

    /// Computes aerial image intensity using separable 1D horizontal & vertical Gaussian convolution passes.
    /// Scalability: O(2 * N^2 * K) rather than O(N^2 * K^2).
    pub fn simulate_aerial_image(&self, mask: &Grid2D<f64>) -> Grid2D<f64> {
        let (w, h) = (mask.width, mask.height);
        let radius = ((3.0 * self.sigma_um / mask.dx).ceil() as usize).max(1);

        // Compute 1D Gaussian kernel
        let mut kernel = Vec::with_capacity(2 * radius + 1);
        let mut sum = 0.0;
        for i in -(radius as isize)..=(radius as isize) {
            let dist = i as f64 * mask.dx;
            let val = (-0.5 * (dist / self.sigma_um).powi(2)).exp();
            kernel.push(val);
            sum += val;
        }
        for k in &mut kernel {
            *k /= sum;
        }

        // Horizontal Pass
        let mut temp = Grid2D::new(w, h, mask.dx, mask.dy, 0.0f64);
        for y in 0..h {
            for x in 0..w {
                let mut acc = 0.0;
                for (ki, i) in (-(radius as isize)..=(radius as isize)).enumerate() {
                    let sample_x = (x as isize + i).clamp(0, (w - 1) as isize) as usize;
                    acc += mask.get(sample_x, y) * kernel[ki];
                }
                temp.set(x, y, acc);
            }
        }

        // Vertical Pass
        let mut output = Grid2D::new(w, h, mask.dx, mask.dy, 0.0f64);
        for y in 0..h {
            for x in 0..w {
                let mut acc = 0.0;
                for (ki, i) in (-(radius as isize)..=(radius as isize)).enumerate() {
                    let sample_y = (y as isize + i).clamp(0, (h - 1) as isize) as usize;
                    acc += temp.get(x, sample_y) * kernel[ki];
                }
                output.set(x, y, acc);
            }
        }

        output
    }

    /// Generates binary photoresist profile based on intensity threshold.
    pub fn develop_resist(&self, aerial: &Grid2D<f64>) -> Grid2D<bool> {
        let mut resist = Grid2D::new(aerial.width, aerial.height, aerial.dx, aerial.dy, false);
        for i in 0..aerial.data.len() {
            resist.data[i] = aerial.data[i] >= self.threshold;
        }
        resist
    }
}

/// 2.5D Semiconductor Etch and Deposition Process Emulation
pub struct ProcessEmulation {
    pub vertical_etch_rate: f64,
    pub horizontal_etch_rate: f64,
}

impl Default for ProcessEmulation {
    fn default() -> Self {
        Self {
            vertical_etch_rate: 1.0, // anisotropic
            horizontal_etch_rate: 0.1, // undercut ratio
        }
    }
}

impl ProcessEmulation {
    /// Simulates layer profile etching into substrate or oxide elevation map.
    pub fn simulate_etch(
        &self,
        elevation: &mut Grid2D<f64>,
        resist_mask: &Grid2D<bool>,
        time_seconds: f64,
    ) {
        let (w, h) = (elevation.width, elevation.height);
        let v_depth = self.vertical_etch_rate * time_seconds;

        // Apply anisotropic vertical etch on unmasked areas
        for y in 0..h {
            for x in 0..w {
                if !resist_mask.get(x, y) {
                    let cur = *elevation.get(x, y);
                    elevation.set(x, y, (cur - v_depth).max(0.0));
                }
            }
        }
    }

    /// Simulates conformal dielectric / metal layer deposition.
    pub fn simulate_deposition(&self, elevation: &mut Grid2D<f64>, thickness: f64) {
        for val in &mut elevation.data {
            *val += thickness;
        }
    }
}
