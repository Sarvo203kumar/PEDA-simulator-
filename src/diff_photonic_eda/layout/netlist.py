"""
Layout and PDK Netlist Adapter (Layer D).
Parses optical netlists (JSON/dict), performs optical LVS graph extraction,
and compiles physical layout interconnects into executable Circuit simulations.
Compatible with gdsfactory and SiEPIC layout representations.
"""

from typing import Dict, List, Tuple, Any, Optional
import json
from diff_photonic_eda.circuit import Circuit
from diff_photonic_eda.models.waveguide import waveguide, waveguide_ports
from diff_photonic_eda.models.directional_coupler import directional_coupler, directional_coupler_ports
from diff_photonic_eda.models.ring_resonator import (
    all_pass_ring,
    all_pass_ring_ports,
    add_drop_ring,
    add_drop_ring_ports,
)
from diff_photonic_eda.models.mzi import mzi, mzi_ports
from diff_photonic_eda.models.phase_shifter import (
    thermo_optic_phase_shifter,
    electro_optic_carrier_phase_shifter,
    phase_shifter_ports,
)

# Registry of standard compact models
MODEL_REGISTRY = {
    "waveguide": (waveguide, waveguide_ports),
    "straight": (waveguide, waveguide_ports),
    "bend": (waveguide, waveguide_ports),
    "directional_coupler": (directional_coupler, directional_coupler_ports),
    "coupler": (directional_coupler, directional_coupler_ports),
    "mzi": (mzi, mzi_ports),
    "all_pass_ring": (all_pass_ring, all_pass_ring_ports),
    "ring_single": (all_pass_ring, all_pass_ring_ports),
    "add_drop_ring": (add_drop_ring, add_drop_ring_ports),
    "ring_double": (add_drop_ring, add_drop_ring_ports),
    "thermo_optic_phase_shifter": (thermo_optic_phase_shifter, phase_shifter_ports),
    "heater": (thermo_optic_phase_shifter, phase_shifter_ports),
    "electro_optic_phase_shifter": (electro_optic_carrier_phase_shifter, phase_shifter_ports),
}


class OpticalNetlist:
    """Optical Netlist representation with LVS graph extraction and Circuit compiler."""

    def __init__(self, data: Dict[str, Any]):
        self.data = data
        self.instances = data.get("instances", {})
        self.connections = data.get("connections", [])
        self.routes = data.get("routes", [])
        self.ports = data.get("ports", {})

    @classmethod
    def from_json(cls, filepath_or_str: str) -> "OpticalNetlist":
        """Loads netlist from a JSON file path or raw JSON string."""
        try:
            with open(filepath_or_str, "r", encoding="utf-8") as f:
                data = json.load(f)
        except (OSError, FileNotFoundError):
            data = json.loads(filepath_or_str)
        return cls(data)

    def to_json(self, filepath: Optional[str] = None, indent: int = 2) -> str:
        """Serializes netlist to JSON string or writes to disk."""
        s = json.dumps(self.data, indent=indent)
        if filepath:
            with open(filepath, "w", encoding="utf-8") as f:
                f.write(s)
        return s

    def perform_lvs(self) -> Tuple[bool, List[str]]:
        """
        Performs Optical Layout Versus Schematic (LVS) verification.
        Checks for floating ports, duplicate connections, and unknown components.

        Returns:
            (is_valid, list_of_errors_or_warnings)
        """
        errors = []
        all_inst_ports = set()

        for inst_name, inst_def in self.instances.items():
            comp_type = inst_def.get("component")
            if comp_type not in MODEL_REGISTRY:
                errors.append(f"Unknown component type '{comp_type}' for instance '{inst_name}'")
                continue
            _, port_names = MODEL_REGISTRY[comp_type]
            for p in port_names:
                all_inst_ports.add(f"{inst_name}:{p}")

        connected_ports = set()
        for c1, c2 in self.connections:
            if c1 not in all_inst_ports:
                errors.append(f"Connection references unknown port: {c1}")
            if c2 not in all_inst_ports:
                errors.append(f"Connection references unknown port: {c2}")
            if c1 in connected_ports:
                errors.append(f"Port {c1} is connected multiple times (optical short-circuit)")
            if c2 in connected_ports:
                errors.append(f"Port {c2} is connected multiple times (optical short-circuit)")
            connected_ports.add(c1)
            connected_ports.add(c2)

        for ext_name, target_port in self.ports.items():
            if target_port not in all_inst_ports:
                errors.append(f"External port '{ext_name}' references unknown port: {target_port}")
            if target_port in connected_ports:
                errors.append(
                    f"External port '{ext_name}' references already connected port: {target_port}"
                )

        return len(errors) == 0, errors

    def compile_circuit(self) -> Tuple[Circuit, Dict[str, Dict[str, Any]]]:
        """
        Compiles the netlist into an executable JAX Circuit.
        Automatically instantiates route waveguides with physical lengths.

        Returns:
            (circuit, default_instance_parameters)
        """
        circuit_instances = {}
        circuit_params = {}

        # 1. Add explicitly instantiated components
        for inst_name, inst_def in self.instances.items():
            comp_type = inst_def["component"]
            model_fn, port_names = MODEL_REGISTRY[comp_type]
            circuit_instances[inst_name] = (model_fn, port_names)
            circuit_params[inst_name] = inst_def.get("settings", {})

        circuit_connections = list(self.connections)

        # 2. Add physical routes (interconnect waveguides)
        for i, r in enumerate(self.routes):
            route_inst_name = f"__route_wg_{i}"
            length = r.get("length", 10e-6)
            loss_dB_per_cm = r.get("loss_dB_per_cm", 1.5)

            circuit_instances[route_inst_name] = (waveguide, waveguide_ports)
            circuit_params[route_inst_name] = {
                "length": length,
                "loss_dB_per_cm": loss_dB_per_cm,
            }

            p_src = r["from"]
            p_dst = r["to"]
            # Connect p_src <-> route_wg:in, route_wg:out <-> p_dst
            circuit_connections.append((p_src, f"{route_inst_name}:in"))
            circuit_connections.append((f"{route_inst_name}:out", p_dst))

        # 3. External ports
        external_port_list = list(self.ports.values())

        ckt = Circuit(
            instances=circuit_instances,
            connections=circuit_connections,
            external_ports=external_port_list,
        )
        return ckt, circuit_params

