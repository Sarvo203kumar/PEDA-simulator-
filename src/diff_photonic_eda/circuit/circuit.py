"""
Circuit Graph and Netlist Evaluator (Layer C).
Builds composite scattering matrices and evaluates interconnected photonic circuits.
"""

from typing import Dict, List, Tuple, Callable, Any
import numpy as np
import jax
import jax.numpy as jnp
from diff_photonic_eda.circuit.s_matrix import schur_complement_reduction


class Circuit:
    """
    Differentiable Photonic Circuit graph.
    Interconnects component instances and evaluates the aggregate external S-matrix.
    """

    def __init__(
        self,
        instances: Dict[str, Tuple[Callable, List[str]]],
        connections: List[Tuple[str, str]],
        external_ports: List[str],
    ):
        """
        Initializes a Photonic Circuit topology.

        Args:
            instances: Mapping of instance_name -> (model_function, port_names)
                       e.g. {"wg1": (waveguide_model, ["in", "out"])}
            connections: List of tuples specifying connected port pairs:
                         e.g. [("wg1:out", "wg2:in")]
            external_ports: List of ports exposed externally:
                            e.g. ["wg1:in", "wg2:out"]
        """
        self.instances = instances
        self.connections = connections
        self.external_ports = external_ports

        # Compile port mappings
        self._compile_topology()

    def _compile_topology(self):
        """Compiles global port indices, external/internal partitions, and connection permutation."""
        self.port_to_idx = {}
        self.idx_to_port = []
        current_idx = 0

        self.instance_port_ranges = {}
        for inst_name, (fn, port_names) in self.instances.items():
            start = current_idx
            for p in port_names:
                full_port = f"{inst_name}:{p}"
                self.port_to_idx[full_port] = current_idx
                self.idx_to_port.append(full_port)
                current_idx += 1
            self.instance_port_ranges[inst_name] = (start, current_idx)

        total_ports = current_idx
        self.total_ports = total_ports

        # Map external ports to global indices
        self.ext_indices_list = [self.port_to_idx[p] for p in self.external_ports]
        self.ext_indices = jnp.array(self.ext_indices_list, dtype=jnp.int32)

        # Identify internal ports
        connected_ports_set = set()
        for p1, p2 in self.connections:
            if p1 not in self.port_to_idx or p2 not in self.port_to_idx:
                raise ValueError(f"Unknown port in connection: ({p1}, {p2})")
            connected_ports_set.add(p1)
            connected_ports_set.add(p2)

        self.int_indices_list = [self.port_to_idx[p] for p in sorted(list(connected_ports_set))]
        self.int_indices = jnp.array(self.int_indices_list, dtype=jnp.int32)

        # Validate that all ports are accounted for
        accounted = set(self.ext_indices_list) | set(self.int_indices_list)
        if len(accounted) != total_ports:
            unconnected = [self.idx_to_port[i] for i in range(total_ports) if i not in accounted]
            raise ValueError(f"Floating unassigned ports detected in circuit: {unconnected}")

        # Build internal connection permutation matrix C of shape (M, M)
        # where M = len(internal_indices)
        int_to_sub = {idx: i for i, idx in enumerate(self.int_indices_list)}
        M = len(self.int_indices_list)
        C = np.zeros((M, M), dtype=np.complex128)

        for p1, p2 in self.connections:
            idx1 = self.port_to_idx[p1]
            idx2 = self.port_to_idx[p2]
            sub1 = int_to_sub[idx1]
            sub2 = int_to_sub[idx2]
            C[sub1, sub2] = 1.0 + 0.0j
            C[sub2, sub1] = 1.0 + 0.0j

        self.connection_matrix = jnp.array(C, dtype=jnp.complex128)

    def evaluate(
        self,
        instance_params: Dict[str, Dict[str, Any]],
        wavelength: jnp.ndarray,
    ) -> jnp.ndarray:
        """
        Evaluates the circuit S-matrix at the given wavelength(s).

        Args:
            instance_params: Dictionary of parameter dictionaries for each instance.
                             e.g. {"wg1": {"length": 10e-6, "loss": 0.5}}
            wavelength: Array of optical wavelengths in meters. Shape (K,) or scalar.

        Returns:
            S_ext: External S-matrix evaluated at wavelengths.
                   Shape (K, E, E) or (E, E).
        """
        wavelength = jnp.atleast_1d(wavelength)
        K = wavelength.shape[0]

        # Evaluate S-matrices for each instance
        instance_s_matrices = {}
        for inst_name, (fn, port_names) in self.instances.items():
            params = instance_params.get(inst_name, {})
            # Model returns shape (..., P, P)
            S_inst = fn(wavelength=wavelength, **params)
            instance_s_matrices[inst_name] = S_inst

        # Assemble block-diagonal composite matrix S_composite: shape (K, total_ports, total_ports)
        S_composite = jnp.zeros((K, self.total_ports, self.total_ports), dtype=jnp.complex128)

        for inst_name, (start, end) in self.instance_port_ranges.items():
            S_inst = instance_s_matrices[inst_name]
            # Ensure shape is (K, P, P)
            if S_inst.ndim == 2:
                S_inst = jnp.broadcast_to(S_inst, (K, S_inst.shape[0], S_inst.shape[1]))
            S_composite = S_composite.at[:, start:end, start:end].set(S_inst)

        # Solve Schur complement reduction
        S_ext = schur_complement_reduction(
            S=S_composite,
            external_indices=self.ext_indices,
            internal_indices=self.int_indices,
            connection_matrix=self.connection_matrix,
        )

        # Squeeze batch dimension if scalar wavelength was provided
        if S_ext.shape[0] == 1:
            return jnp.squeeze(S_ext, axis=0)
        return S_ext

