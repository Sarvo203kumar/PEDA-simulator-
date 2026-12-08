# 09. KLayout Native Reconstruction & Multiphysics Building Simulator Specification

**Target**: Pure Rust High-Performance EDA Layout & Multiphysics Mask Simulator (`crates/layout_sim`)  
**Methodology**: Evidence-Guided Methodology (EGM) derived from REA Reverse Engineering of KLayout (`klayout_db.dll`, `klayout_tl.dll`)  
**Status**: Ready for EGM Swarm Architectural Audit & Implementation  

---

## 1. Executive Summary & Objective

Based on REA native binary inspection of KLayout's 64-bit binaries on Windows, KLayout's layout engine revolves around:
1. Scaled integer Database Units (DBU) avoiding IEEE 754 precision drift.
2. Hierarchical Directed Acyclic Graph (DAG) for cells and instances.
3. Flat vs. Deep region Boolean clipping engines.
4. Fast spatial bounding box queries.

This specification defines the pure Rust reconstruction crate **`layout_sim`** integrated into the workspace `Cargo.toml`. It unifies KLayout's core geometric database with a three-pillar EDA **Building Simulator**:
- **Pillar 1: Semiconductor Process & Litho Emulation** (Aerial intensity, threshold resist, layer deposition & directional etch).
- **Pillar 2: Thermal & Stress Simulation** (Windowed metal density, effective anisotropic conductivity, 2D/3D finite-difference heat diffusion solver, thermomechanical stress).
- **Pillar 3: Macro & Floorplan Architectural Simulation** (Macro placement, HPWL wirelength, Rent's rule interconnect demand, routing congestion density maps).

---

## 2. Mathematical Formulations & Algorithms

### 2.1 Integer Coordinate Space & DBU
All layout coordinates $(x, y) \in \mathbb{Z}^2$ are stored in integer units:
$$\text{Physical Coordinate } (X, Y) = (x \cdot \text{DBU}, y \cdot \text{DBU})$$
where default $\text{DBU} = 10^{-9}\text{ m} = 1\text{ nm}$ ($0.001\,\mu\text{m}$).

### 2.2 Hierarchical Transformation
Instances apply an affine transformation $T$:
$$T(p) = R \cdot p + t$$
where $R$ is an orthogonal rotation matrix (multiples of $90^\circ$, plus optional reflection) and $t = (t_x, t_y) \in \mathbb{Z}^2$.

### 2.3 Pillar 1: Semiconductor Lithography & Process Simulation
* **Lithography Aerial Image**: Convolving binary mask transmission $M(x, y) \in \{0, 1\}$ with a Gaussian optical transfer point-spread function (PSF) $h(r) = \frac{1}{2\pi \sigma^2} e^{-r^2 / (2\sigma^2)}$:
  $$I(x, y) = M(x, y) * h(x, y)$$
  Resist develops where $I(x, y) \ge I_{th}$.
* **Etch & Deposition**: Directional (anisotropic) vertical rate $R_v$ and isotropic horizontal rate $R_h$, updating 2.5D layer elevation profiles $Z(x, y)$.

### 2.4 Pillar 2: Thermal & Joule Heating Simulation
* **Windowed Metal Density**: For a sliding window $W_k$ of size $L \times L$:
  $$\rho_m(W_k) = \frac{1}{L^2} \iint_{W_k} \mathbb{I}_{\text{metal}}(x, y) \, dx dy$$
* **Effective Thermal Conductivity**:
  $$k_{\text{eff}}(x, y) = k_{\text{dielectric}} + \rho_m(x, y) \cdot (k_{\text{metal}} - k_{\text{dielectric}})$$
* **Heat Diffusion Equation (Poisson / Steady-State)**:
  $$\nabla \cdot (k_{\text{eff}}(x, y) \nabla T(x, y)) + Q(x, y) = 0$$
  Discretized on an $N \times M$ grid via 5-point finite-difference stencil and solved via Gauss-Seidel / Jacobi relaxation.
* **Thermal Stress**:
  $$\sigma_{\text{thermal}}(x, y) \approx E \cdot \alpha \cdot (T(x, y) - T_{\text{ref}})$$

### 2.5 Pillar 3: Macro & Floorplan Congestion Simulation
* **Interconnect Estimation (Rent's Rule)**:
  $$N_{\text{pins}} = k \cdot G^p$$
  where $G$ is gate/transistor count, $k$ is average pin factor, and $p \in [0.5, 0.8]$ is Rent's exponent.
* **Routing Congestion Map**:
  For each net with bounding box $[x_{\min}, x_{\max}] \times [y_{\min}, y_{\max}]$:
  $$\text{Demand}_x(x, y) = \frac{1}{y_{\max} - y_{\min} + 1}, \quad \text{Demand}_y(x, y) = \frac{1}{x_{\max} - x_{\min} + 1}$$
  Total congestion is $\sum \text{Demand}$ normalized by channel capacity.

---

## 3. Rust Architectural Blueprint (`crates/layout_sim`)

```
crates/layout_sim/
├── Cargo.toml
└── src/
    ├── lib.rs                     # Top-level exports and facade
    ├── geometry/                  # DBU Points, Boxes, Polygons, Transforms
    │   ├── mod.rs
    │   ├── point.rs
    │   ├── bbox.rs
    │   ├── polygon.rs
    │   └── transform.rs
    ├── database/                  # Hierarchical layout database
    │   ├── mod.rs
    │   ├── layout.rs              # Layout, Layer, Cell
    │   ├── cell.rs
    │   ├── shapes.rs
    │   └── instance.rs
    ├── spatial/                   # Spatial indexing (R-Tree / Bounding Box)
    │   └── mod.rs
    ├── io/                        # Stream format parsers & writers
    │   ├── mod.rs
    │   └── gdsii.rs               # Binary GDSII stream reader & writer
    ├── region/                    # Polygon sets, clipping, boolean ops
    │   └── mod.rs
    └── simulator/                 # The 3-Pillar Multiphysics Building Simulator
        ├── mod.rs
        ├── semiconductor.rs       # Pillar 1: Litho aerial image & 2.5D profile
        ├── thermal.rs             # Pillar 2: Metal density & finite-difference thermal solver
        └── macro_floorplan.rs     # Pillar 3: Macro placement, HPWL & routing congestion
```
