"""
Differentiable Photonic EDA Simulation Stack (diff-photonic-eda)
Clean-room open-source photonic circuit simulator with JAX automatic differentiation,
compact models, layout netlisting, statistical multi-physics, and quantum bridge.
"""

import jax

# Enable high-precision 64-bit complex and float operations for optical wavelength accuracy
jax.config.update("jax_enable_x64", True)

__version__ = "0.1.0"
