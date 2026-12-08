//! # diff_photonic_gui
//!
//! Native Photonic EDA Interactive GUI Workbench & Multiphysics Visualizer:
//! - Hardware-independent 2D rasterizer and pixel buffer engine with BMP / SVG export.
//! - Spectral Bode plot renderer (transmission spectrum vs wavelength with dB scaling, ticks, multi-curves).
//! - 2D semi-vectorial mode profile false-color heatmap with Inferno/Viridis colormaps and core boundary overlay.
//! - Hong-Ou-Mandel quantum coincidence dip visualizer with visibility badges.
//! - State machine coordinating multi-panel simulation dashboards.

pub mod color;
pub mod framebuffer;
pub mod mode_view;
pub mod plot_view;
pub mod quantum_view;
pub mod workbench;

pub use color::Rgba;
pub use framebuffer::PixelBuffer;
pub use mode_view::{FdtdTopologyRenderer, ModeProfileRenderer};
pub use plot_view::{SpectralCurve, SpectralPlotRenderer};
pub use quantum_view::{HomPlotRenderer, JsaPlotRenderer, WignerPlotRenderer};
pub use workbench::{PhotonicWorkbench, ViewTab};
