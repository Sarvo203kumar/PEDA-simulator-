"""
High-Speed Python Client for Photonic EDA REST Simulation Daemon.
Connects to Rust diff_photonic_service REST API for:
- Circuit netlist compilation and wavelength sweeps
- 2D finite-difference mode solving
- Electro-optic modulation transient simulation
- Clements unitary decomposition and calibration
- Multi-photon Boson Sampling permanents and quantum bunching
- Foundry PDK physical layout synthesis, GDSII mask generation, DRC, and Optical LVS
"""

import json
import os
import subprocess
import time
import urllib.error
import urllib.request
from typing import Any, Dict, List, Optional, Tuple, Union
import numpy as np


class PhotonicServiceError(Exception):
    """Exception raised when the Photonic EDA simulation service returns an error."""
    pass


def _find_service_binary() -> Optional[str]:
    candidates = [
        os.path.join(os.getcwd(), "target", "debug", "diff_photonic_service.exe"),
        os.path.join(os.getcwd(), "target", "release", "diff_photonic_service.exe"),
        os.path.join(os.getcwd(), "target", "debug", "diff_photonic_service"),
        os.path.join(os.getcwd(), "target", "release", "diff_photonic_service"),
    ]
    for c in candidates:
        if os.path.exists(c):
            return c
    return None


class PhotonicClient:
    """Client for interacting with the Rust diff_photonic_service HTTP REST API or direct CLI."""

    def __init__(
        self,
        base_url: str = "http://127.0.0.1:8080",
        timeout: float = 30.0,
        cli_mode: bool = False,
        binary_path: Optional[str] = None,
    ):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self.cli_mode = cli_mode
        self._binary_path = binary_path or _find_service_binary()
        self._proc: Optional[subprocess.Popen] = None

    @classmethod
    def spawn(cls, binary_path: Optional[str] = None, host: str = "127.0.0.1", port: int = 0, timeout: float = 15.0):
        """
        Spawns a local background diff_photonic_service server process or CLI client.
        """
        binary = binary_path or _find_service_binary()
        if binary is None or not os.path.exists(binary):
            raise FileNotFoundError(
                "diff_photonic_service binary not found. Build with 'cargo build -p diff_photonic_service --bin diff_photonic_service'"
            )

        env = os.environ.copy()
        env["HOST"] = host
        env["PORT"] = str(port)

        try:
            proc = subprocess.Popen(
                [binary],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                env=env,
            )

            bound_url = None
            start_time = time.time()
            while time.time() - start_time < timeout:
                if proc.poll() is not None:
                    break

                line = proc.stdout.readline() if proc.stdout else ""
                if "PHOTONIC_SERVICE_READY" in line:
                    bound_url = line.split("PHOTONIC_SERVICE_READY")[-1].strip()
                    break
                time.sleep(0.05)

            if bound_url:
                client = cls(base_url=bound_url, timeout=timeout, binary_path=binary)
                client._proc = proc
                return client
            else:
                try:
                    proc.kill()
                except Exception:
                    pass
        except Exception:
            pass

        # Fallback to direct process CLI dispatcher mode
        return cls(cli_mode=True, binary_path=binary)

    def close(self):
        """Terminate spawned service process if owned by this client."""
        if self._proc is not None:
            try:
                self._proc.terminate()
                self._proc.wait(timeout=2.0)
            except Exception:
                try:
                    self._proc.kill()
                except Exception:
                    pass
            self._proc = None

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc_val, exc_tb):
        self.close()

    def _cli_dispatch(self, method: str, path: str, data: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
        """Direct in-memory CLI invocation fallback when network sockets are restricted."""
        binary = self._binary_path or _find_service_binary()
        if not binary or not os.path.exists(binary):
            raise FileNotFoundError("diff_photonic_service binary not found")

        args = [binary, "--route", path, "--method", method]
        stdin_input = json.dumps(data) if data is not None else None

        res = subprocess.run(
            args,
            input=stdin_input,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            timeout=self.timeout,
        )
        if res.returncode != 0:
            raise PhotonicServiceError(f"Service error on {path}: {res.stderr or res.stdout}")

        return json.loads(res.stdout)

    def _request(self, method: str, path: str, data: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
        """Internal helper to send HTTP JSON requests with CLI fallback."""
        if self.cli_mode:
            return self._cli_dispatch(method, path, data)

        url = f"{self.base_url}{path}"
        headers = {"Content-Type": "application/json"}
        payload = json.dumps(data).encode("utf-8") if data is not None else None

        req = urllib.request.Request(url, data=payload, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                resp_bytes = resp.read()
                return json.loads(resp_bytes.decode("utf-8"))
        except urllib.error.HTTPError as e:
            error_body = e.read().decode("utf-8", errors="replace")
            raise PhotonicServiceError(f"HTTP {e.code} on {path}: {error_body}") from e
        except urllib.error.URLError:
            # Fall back cleanly to CLI dispatcher
            return self._cli_dispatch(method, path, data)

    # --- API Endpoints ---

    def health(self) -> Dict[str, Any]:
        """GET /api/v1/health"""
        return self._request("GET", "/api/v1/health")

    def compile_circuit(
        self,
        circuit_name: str,
        components: List[Dict[str, Any]],
        connections: List[Dict[str, str]],
        external_ports: List[str],
    ) -> Dict[str, Any]:
        """POST /api/v1/circuits/compile"""
        payload = {
            "circuit_name": circuit_name,
            "components": components,
            "connections": connections,
            "external_ports": external_ports,
        }
        return self._request("POST", "/api/v1/circuits/compile", payload)

    def simulate_wavelength_sweep(
        self,
        circuit: Dict[str, Any],
        wavelength_start_m: float,
        wavelength_stop_m: float,
        num_points: int,
    ) -> Dict[str, Any]:
        """POST /api/v1/simulate/wavelength_sweep"""
        payload = {
            "circuit": circuit,
            "wavelength_start_m": wavelength_start_m,
            "wavelength_stop_m": wavelength_stop_m,
            "num_points": num_points,
        }
        return self._request("POST", "/api/v1/simulate/wavelength_sweep", payload)

    def solve_mode(
        self,
        wavelength_m: float = 1.55e-6,
        width_um: float = 0.50,
        height_um: float = 0.22,
        n_core: float = 3.4777,
        n_clad: float = 1.444,
        nx: int = 50,
        ny: int = 40,
    ) -> Dict[str, Any]:
        """POST /api/v1/solvers/mode"""
        payload = {
            "wavelength_m": wavelength_m,
            "width_um": width_um,
            "height_um": height_um,
            "n_core": n_core,
            "n_clad": n_clad,
            "nx": nx,
            "ny": ny,
        }
        return self._request("POST", "/api/v1/solvers/mode", payload)

    def simulate_hom(
        self,
        split_ratio: float = 0.5,
        coherence_time_seconds: float = 1.0e-12,
        distinguishability: float = 0.0,
        num_delay_points: int = 51,
        max_delay_seconds: float = 5.0e-12,
    ) -> Dict[str, Any]:
        """POST /api/v1/quantum/hom"""
        payload = {
            "split_ratio": split_ratio,
            "coherence_time_seconds": coherence_time_seconds,
            "distinguishability": distinguishability,
            "num_delay_points": num_delay_points,
            "max_delay_seconds": max_delay_seconds,
        }
        return self._request("POST", "/api/v1/quantum/hom", payload)

    def decompose_clements(self, matrix: Union[np.ndarray, List[List[complex]]]) -> Dict[str, Any]:
        """
        POST /api/v1/quantum/clements/decompose
        Decomposes an M x M unitary matrix into a Clements optical mesh of MZIs.
        """
        arr = np.array(matrix, dtype=complex)
        matrix_re = arr.real.tolist()
        matrix_im = arr.imag.tolist()

        payload = {
            "matrix_re": matrix_re,
            "matrix_im": matrix_im,
        }
        return self._request("POST", "/api/v1/quantum/clements/decompose", payload)

    def sample_bosons(
        self,
        matrix: Union[np.ndarray, List[List[complex]]],
        input_fock: List[int],
        output_fock: List[int],
        distinguishability: float = 0.0,
    ) -> Dict[str, Any]:
        """
        POST /api/v1/quantum/boson_sampling
        Computes multi-photon transition probabilities using Ryser's permanent algorithm.
        """
        arr = np.array(matrix, dtype=complex)
        payload = {
            "matrix_re": arr.real.tolist(),
            "matrix_im": arr.imag.tolist(),
            "input_fock": input_fock,
            "output_fock": output_fock,
            "distinguishability": distinguishability,
        }
        return self._request("POST", "/api/v1/quantum/boson_sampling", payload)

    def synthesize_pdk(
        self,
        foundry: str,
        matrix: Union[np.ndarray, List[List[complex]]],
    ) -> Dict[str, Any]:
        """
        POST /api/v1/pdk/synthesize
        Synthesizes physical GDSII mask, places standard cells, and runs DRC & Optical LVS.
        """
        arr = np.array(matrix, dtype=complex)
        payload = {
            "foundry": foundry,
            "matrix_re": arr.real.tolist(),
            "matrix_im": arr.imag.tolist(),
        }
        return self._request("POST", "/api/v1/pdk/synthesize", payload)
