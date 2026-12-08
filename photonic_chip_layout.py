"""
Photonic Chip Layout Compiler:
Synthesizes a physical silicon photonic layout mask (GDSII) from a linear optical circuit specification.
Outputs fabrication-ready GDSII file with optical waveguides, directional couplers, heaters, and metal pads.
"""

import math
from tiny_gds import GdsWriter

# GDS Layer Map (Standard Foundry Silicon Photonics)
LAYER_WG = 1       # Silicon Strip Waveguide (220nm Si)
LAYER_HEATER = 2   # TiN / NiCr Thermo-optic Micro-heater
LAYER_VIA = 3      # Contact Vias
LAYER_METAL = 4    # Metal Pads / Wiring (Wirebonding)
LAYER_GRATING = 5  # Grating Couplers (Fiber I/O)
LAYER_TEXT = 10    # Text labels / alignment markers

def generate_photonic_qpu_gds(circuit_desc, filename="photonic_qpu_chip.gds"):
    """
    Compiles a multi-mode photonic circuit into a physical silicon photonic GDSII layout.
    """
    writer = GdsWriter(filename, libname="PHOTONIC_QPU")
    writer.start_structure("PHOTONIC_QPU_TOP")

    modes = circuit_desc.get("modes", 2)
    components = circuit_desc.get("components", [])
    
    wg_width = 0.5         # 500 nm standard single-mode silicon waveguide
    pitch = 127.0          # Standard 127 um fiber array pitch
    
    # 1. Input Grating Couplers
    x_cursor = 0.0
    for m in range(modes):
        y_pos = -m * pitch
        # Draw Grating Coupler (10 um x 15 um periodic grating block)
        writer.add_box(LAYER_GRATING, x_cursor - 15.0, y_pos - 5.0, x_cursor, y_pos + 5.0)
        writer.add_text(LAYER_TEXT, f"OPT_IN_{m}", x_cursor - 30.0, y_pos - 2.0)
        # Lead waveguide
        writer.add_path(LAYER_WG, [(x_cursor, y_pos), (x_cursor + 50.0, y_pos)], width=wg_width)

    x_cursor += 50.0

    # 2. S-Bend Routing from Fiber Pitch (127 um) to Compact Chip Pitch (20 um)
    chip_pitch = 20.0
    s_bend_len = 100.0
    for m in range(modes):
        y_start = -m * pitch
        y_end = -m * chip_pitch
        # Generate smooth S-bend using cubic sine trajectory
        steps = 20
        pts = []
        for s in range(steps + 1):
            t = s / steps
            x = x_cursor + t * s_bend_len
            # smoothstep interpolation: y = y_start + (y_end - y_start) * (3*t^2 - 2*t^3)
            interp = 3 * (t**2) - 2 * (t**3)
            y = y_start + (y_end - y_start) * interp
            pts.append((x, y))
        writer.add_path(LAYER_WG, pts, width=wg_width)

    x_cursor += s_bend_len

    # 3. Component Synthesis (Directional Couplers & Phase Heaters)
    for comp in components:
        comp_type = comp.get("type", "BS")
        target_mode = comp.get("mode", 0)
        
        if comp_type == "BS":
            # 50:50 Directional Coupler (2 modes: target_mode and target_mode + 1)
            y1 = -target_mode * chip_pitch
            y2 = -(target_mode + 1) * chip_pitch
            y_mid = (y1 + y2) / 2.0
            gap = 0.2  # 200 nm coupling gap
            coupler_len = 15.0  # 15 um interaction length
            bend_len = 20.0
            
            # Straight lead-in
            writer.add_path(LAYER_WG, [(x_cursor, y1), (x_cursor + 10.0, y1)], width=wg_width)
            writer.add_path(LAYER_WG, [(x_cursor, y2), (x_cursor + 10.0, y2)], width=wg_width)
            x_cursor += 10.0
            
            # S-bend converging into coupling region (gap = 200 nm)
            y_c1 = y_mid + (wg_width / 2.0) + (gap / 2.0)
            y_c2 = y_mid - (wg_width / 2.0) - (gap / 2.0)
            
            writer.add_path(LAYER_WG, [(x_cursor, y1), (x_cursor + bend_len, y_c1)], width=wg_width)
            writer.add_path(LAYER_WG, [(x_cursor, y2), (x_cursor + bend_len, y_c2)], width=wg_width)
            x_cursor += bend_len
            
            # Coupling interaction region
            writer.add_path(LAYER_WG, [(x_cursor, y_c1), (x_cursor + coupler_len, y_c1)], width=wg_width)
            writer.add_path(LAYER_WG, [(x_cursor, y_c2), (x_cursor + coupler_len, y_c2)], width=wg_width)
            x_cursor += coupler_len
            
            # S-bend diverging back to chip_pitch
            writer.add_path(LAYER_WG, [(x_cursor, y_c1), (x_cursor + bend_len, y1)], width=wg_width)
            writer.add_path(LAYER_WG, [(x_cursor, y_c2), (x_cursor + bend_len, y2)], width=wg_width)
            x_cursor += bend_len
            
            writer.add_text(LAYER_TEXT, "50:50 DC", x_cursor - bend_len, y_mid)
            
        elif comp_type == "PS":
            # Thermo-optic Phase Shifter
            y = -target_mode * chip_pitch
            heater_len = 50.0  # 50 um heater strip
            heater_width = 2.0 # 2 um TiN strip over waveguide
            
            # Waveguide under heater
            writer.add_path(LAYER_WG, [(x_cursor, y), (x_cursor + heater_len, y)], width=wg_width)
            # Heater metal layer
            writer.add_box(LAYER_HEATER, x_cursor, y - heater_width/2.0, x_cursor + heater_len, y + heater_width/2.0)
            
            # Contact Vias & Metal Pads for wirebonding
            pad_size = 60.0
            pad_y = y + 40.0
            writer.add_box(LAYER_VIA, x_cursor + 5.0, y - 1.0, x_cursor + 9.0, y + 1.0)
            writer.add_box(LAYER_VIA, x_cursor + heater_len - 9.0, y - 1.0, x_cursor + heater_len - 5.0, y + 1.0)
            
            # Metal wirebonding pads
            writer.add_box(LAYER_METAL, x_cursor - 10.0, pad_y, x_cursor + pad_size - 10.0, pad_y + pad_size)
            writer.add_text(LAYER_TEXT, f"HEATER_{target_mode}", x_cursor, pad_y + 10.0)
            
            x_cursor += heater_len

    # 4. S-Bend Routing back to 127 um Output Fiber Pitch
    for m in range(modes):
        y_start = -m * chip_pitch
        y_end = -m * pitch
        steps = 20
        pts = []
        for s in range(steps + 1):
            t = s / steps
            x = x_cursor + t * s_bend_len
            interp = 3 * (t**2) - 2 * (t**3)
            y = y_start + (y_end - y_start) * interp
            pts.append((x, y))
        writer.add_path(LAYER_WG, pts, width=wg_width)

    x_cursor += s_bend_len

    # 5. Output Grating Couplers
    for m in range(modes):
        y_pos = -m * pitch
        writer.add_path(LAYER_WG, [(x_cursor, y_pos), (x_cursor + 50.0, y_pos)], width=wg_width)
        writer.add_box(LAYER_GRATING, x_cursor + 50.0, y_pos - 5.0, x_cursor + 65.0, y_pos + 5.0)
        writer.add_text(LAYER_TEXT, f"OPT_OUT_{m}", x_cursor + 70.0, y_pos - 2.0)

    # 6. Chip Boundary Box
    chip_width = x_cursor + 100.0
    chip_height = modes * pitch + 100.0
    writer.add_box(LAYER_TEXT, -50.0, 50.0, chip_width, -chip_height)
    writer.add_text(LAYER_TEXT, "QUANDELA-COMPATIBLE PHOTONIC QPU (1550nm SOI)", 0.0, 20.0)

    writer.end_structure()
    writer.close()
    return filename
