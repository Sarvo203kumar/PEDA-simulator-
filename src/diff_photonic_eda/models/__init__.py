"""Compact models library."""

from diff_photonic_eda.models.waveguide import waveguide, waveguide_ports
from diff_photonic_eda.models.directional_coupler import directional_coupler, directional_coupler_ports
from diff_photonic_eda.models.ring_resonator import (
    all_pass_ring,
    all_pass_ring_ports,
    add_drop_ring,
    add_drop_ring_ports,
    analytical_ring_metrics,
)
from diff_photonic_eda.models.mzi import mzi, mzi_ports, analytical_mzi_metrics
from diff_photonic_eda.models.phase_shifter import (
    thermo_optic_phase_shifter,
    electro_optic_carrier_phase_shifter,
    phase_shifter_ports,
)
from diff_photonic_eda.models.touchstone import (
    read_touchstone,
    write_touchstone,
    interpolate_touchstone_at_wavelengths,
)

__all__ = [
    "waveguide",
    "waveguide_ports",
    "directional_coupler",
    "directional_coupler_ports",
    "all_pass_ring",
    "all_pass_ring_ports",
    "add_drop_ring",
    "add_drop_ring_ports",
    "analytical_ring_metrics",
    "mzi",
    "mzi_ports",
    "analytical_mzi_metrics",
    "thermo_optic_phase_shifter",
    "electro_optic_carrier_phase_shifter",
    "phase_shifter_ports",
    "read_touchstone",
    "write_touchstone",
    "interpolate_touchstone_at_wavelengths",
]

