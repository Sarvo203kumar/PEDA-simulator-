#!/usr/bin/env python3
"""
Script: convert_gds_to_oasis_klayout.py
Purpose: Convert GDSII (.gds) mask layout to compressed OASIS (.oas) format,
         or inspect an existing OASIS file using KLayout Python API.

Run directly with Python (if klayout is installed: pip install klayout):
    python convert_gds_to_oasis_klayout.py input.gds output.oas

Or run in batch mode using the KLayout standalone binary:
    klayout -b -r convert_gds_to_oasis_klayout.py -rd input=input.gds -rd output=output.oas
"""

import sys
import os

try:
    import pya
except ImportError:
    try:
        import klayout.db as pya
    except ImportError:
        print("[ERROR] Neither 'pya' nor 'klayout.db' could be imported.")
        print("Please install KLayout Python bindings: pip install klayout")
        sys.exit(1)

def convert_layout(input_path, output_path):
    if not os.path.exists(input_path):
        print(f"[ERROR] Input file does not exist: {input_path}")
        sys.exit(1)

    print("==========================================================")
    print(" KLayout Layout Stream Converter & Inspector")
    print(f" Input File:  {input_path}")
    print(f" Output File: {output_path}")
    print("==========================================================")

    # 1. Initialize Layout and Load Stream
    layout = pya.Layout()
    print("[INFO] Reading input layout...")
    layout.read(input_path)

    # 2. Inspect Hierarchy and Geometry
    top_cell = layout.top_cell()
    if top_cell is None:
        print("[ERROR] No top cell found in the layout!")
        sys.exit(1)

    bbox = top_cell.bbox()
    dbu = layout.dbu  # Database units in micrometers

    width_um = (bbox.right - bbox.left) * dbu
    height_um = (bbox.top - bbox.bottom) * dbu
    area_mm2 = (width_um * height_um) / 1e6

    print(f"[INFO] Top Cell Name: {top_cell.name}")
    print(f"[INFO] Number of Cells in Hierarchy: {layout.cells()}")
    print(f"[INFO] Die Bounding Box (um): [{width_um:.3f} x {height_um:.3f}]")
    print(f"[INFO] Total Die Area: {area_mm2:.4f} mm²")

    # 3. Configure OASIS Save Options
    save_options = pya.SaveLayoutOptions()
    save_options.format = "OASIS"
    # Enable standard CBLOCK compression (reduces file size dramatically)
    save_options.oasis_cblock_compression = True
    save_options.oasis_repetition_threshold = 2

    print(f"[INFO] Writing compressed OASIS file to: {output_path}...")
    layout.write(output_path, save_options)

    # 4. Compare File Sizes
    in_size = os.path.getsize(input_path) / (1024 * 1024)
    out_size = os.path.getsize(output_path) / (1024 * 1024)
    reduction = (1.0 - (out_size / in_size)) * 100 if in_size > 0 else 0

    print("==========================================================")
    print(f"[SUCCESS] Conversion Finished!")
    print(f" Original GDSII Size: {in_size:.2f} MB")
    print(f" New OASIS Size:      {out_size:.2f} MB")
    print(f" Size Reduction:      {reduction:.1f}%")
    print("==========================================================")

if __name__ == "__main__":
    if len(sys.argv) >= 3:
        in_file = sys.argv[1]
        out_file = sys.argv[2]
    elif "input" in globals() and "output" in globals():
        in_file = globals()["input"]
        out_file = globals()["output"]
    else:
        print("Usage: python convert_gds_to_oasis_klayout.py <input.gds> <output.oas>")
        sys.exit(1)

    convert_layout(in_file, out_file)

