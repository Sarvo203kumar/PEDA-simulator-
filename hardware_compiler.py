"""
Hardware Compiler & Voltage Calibration Module:
Translates linear optical quantum circuit phases into physical DAC voltages and heater power.
Models thermal cross-talk and electrical drive limits for silicon photonic integrated chips.
"""

import math
import numpy as np

class PhotonicHardwareCompiler:
    def __init__(self, p_pi=0.020, resistance=100.0, v_ref=5.0, dac_bits=16):
        """
        :param p_pi: Electrical power in Watts required for a pi phase shift (default 20 mW).
        :param resistance: Heater resistance in Ohms (default 100 Ohms).
        :param v_ref: Reference full-scale voltage of the multi-channel DAC (default 5.0 V).
        :param dac_bits: Multi-channel DAC resolution (default 16 bits = 65536 levels).
        """
        self.p_pi = p_pi
        self.resistance = resistance
        self.v_ref = v_ref
        self.dac_bits = dac_bits
        self.max_dac_code = (1 << dac_bits) - 1

    def phase_to_voltage(self, phi: float) -> tuple[float, float, int]:
        """
        Calculates (Power in mW, Voltage in Volts, DAC Integer Code) for a target phase shift phi.
        """
        # Normalize phase to [0, 2*pi)
        phi_norm = phi % (2 * math.pi)
        if phi_norm < 0:
            phi_norm += 2 * math.pi

        # Required power: P = (phi / pi) * P_pi
        power_w = (phi_norm / math.pi) * self.p_pi
        power_mw = power_w * 1000.0

        # Required voltage: V = sqrt(P * R)
        voltage = math.sqrt(power_w * self.resistance)

        # DAC integer code
        dac_code = int(round((voltage / self.v_ref) * self.max_dac_code))
        dac_code = max(0, min(self.max_dac_code, dac_code))

        return power_mw, voltage, dac_code

    def compile_circuit_heaters(self, circuit_phases: dict[str, float]) -> dict[str, dict]:
        """
        Takes a mapping of heater_id -> target_phase and generates a hardware drive table.
        """
        drive_table = {}
        for heater_id, phi in circuit_phases.items():
            power_mw, voltage, dac_code = self.phase_to_voltage(phi)
            drive_table[heater_id] = {
                "target_phase_rad": round(phi, 4),
                "target_phase_deg": round(math.degrees(phi) % 360.0, 2),
                "power_mw": round(power_mw, 3),
                "drive_voltage_v": round(voltage, 4),
                "dac_code_16bit": dac_code,
                "dac_hex": f"0x{dac_code:04X}"
            }
        return drive_table

    def apply_thermal_crosstalk_correction(self, raw_phases: list[float], coupling_coeff: float = 0.05) -> list[float]:
        """
        Inverts the thermal cross-talk matrix C where Delta_Phi_actual = C * Delta_Phi_drive.
        """
        n = len(raw_phases)
        # Tridiagonal thermal cross-talk matrix
        C = np.eye(n)
        for i in range(n - 1):
            C[i, i + 1] = coupling_coeff
            C[i + 1, i] = coupling_coeff
            
        C_inv = np.linalg.inv(C)
        corrected_phases = np.dot(C_inv, raw_phases)
        return [float(p) for p in corrected_phases]
