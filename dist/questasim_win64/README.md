# QuestaSim-64 v10.4e-rust Standalone Deployment Distribution

This directory contains the complete, self-contained, pure Rust standalone distribution of **QuestaSim-64 10.4e-rust**. It requires no FlexLM license server, no Visual Studio C++ runtime DLLs, and no web or Electron bloat.

---

## 1. Directory Structure

```
dist/questasim_win64/
├── bin/                        # 18 Native Win64 Executables
│   ├── vlib.exe                # Library creation utility
│   ├── vmap.exe                # Library logical mapping utility
│   ├── vdir.exe                # Library directory / manifest inspector
│   ├── vdel.exe                # Library deletion utility
│   ├── vcom.exe                # IEEE 1076 VHDL compiler
│   ├── vlog.exe                # IEEE 1800 SystemVerilog compiler
│   ├── vopt.exe                # Global RTL / Gate-Level design optimizer
│   ├── vsim.exe                # 17-region discrete-event simulation engine
│   ├── sim_gui.exe             # Native Win32 GDI GUI & AMS waveform workbench
│   ├── vcover.exe              # Accellera UCIS coverage database engine
│   ├── wlf2vcd.exe             # WLF to VCD waveform converter
│   ├── vcd2wlf.exe             # VCD to WLF waveform converter
│   ├── verror.exe              # Error code explanation utility
│   ├── vish.exe                # Tcl/Tk interactive verification shell
│   ├── questasim.exe           # Master unified launcher
│   ├── interconnect.exe        # IPC / multi-core socket co-simulation engine
│   ├── xrun.exe                # Single-step compilation & elaboration wrapper
│   └── xsim.exe                # Unified simulation runner
├── include/                    # C/C++ ABI Verification Headers
│   ├── scemi.h                 # Accellera SCE-MI 2.4 hardware emulation header
│   ├── svdpi.h                 # IEEE 1800-2023 SystemVerilog DPI-C standard header
│   ├── vpi_user.h              # IEEE 1800-2023 PLI / VPI standard header
│   ├── sv_vpi_user.h           # SystemVerilog VPI extensions
│   ├── veriuser.h              # Verilog PLI 1.0 legacy header
│   └── vpi_compatibility.h     # Cross-vendor compatibility macros
├── lib/                        # Pre-compiled Design Libraries
│   ├── std/                    # IEEE 1076 VHDL Standard Library (with _info)
│   ├── ieee/                   # IEEE 1164 & Numeric Std Library (with _info)
│   ├── uvm-1.2/                # Accellera UVM 1.2 SV Package Library (with _info)
│   └── src/                    # Standard Library VHDL/SV Source Files
├── modelsim.ini                # Default simulator configuration file
├── setenv.bat                  # One-click Windows environment initialization
└── README.md                   # This documentation
```

---

## 2. Environment Setup

To add the QuestaSim binaries and libraries to your current Windows command prompt or shell:

```cmd
call setenv.bat
```

This sets:
- `QUESTA_HOME` = Directory where `setenv.bat` resides.
- `MODEL_TECH` = `%QUESTA_HOME%\bin`
- `PATH` = `%MODEL_TECH%;%PATH%`
- `MODELSIM` = `%QUESTA_HOME%\modelsim.ini`

---

## 3. Pre-Compiled Standard Libraries

The following pre-compiled libraries are pre-registered in `modelsim.ini`:

1. **`std`** (`lib/std`):
   - Package `standard` (types `bit`, `boolean`, `integer`, `real`, `time`, `string`)
   - Package `textio` (file I/O, `line`, `readline`, `writeline`)
2. **`ieee`** (`lib/ieee`):
   - Package `std_logic_1164` (`std_ulogic`, `std_logic`, `std_logic_vector`, resolution functions)
   - Package `numeric_std` (`unsigned`, `signed`, arithmetic operators, resizing)
   - Package `math_real` (transcendental functions, mathematical constants)
3. **`uvm-1.2`** (`lib/uvm-1.2`):
   - Package `uvm_pkg` (`uvm_component`, `uvm_object`, `uvm_env`, `uvm_driver`, `uvm_monitor`, phases, reporting)

---

## 4. Hardware Emulation Interface (Accellera SCE-MI 2.4)

QuestaSim includes native support for the **Accellera Standard Co-Emulation Modeling Interface (SCE-MI 2.4)**:
- **Transaction Pipes**: High-throughput streaming data pipes (`scemi_pipe_c_open`, `scemi_pipe_c_send`, `scemi_pipe_c_receive`, `scemi_pipe_c_try_send`, `scemi_pipe_c_try_receive`, `scemi_pipe_c_flush`).
- **Controlled Clocks (`cclock`)**: Throttled clock domains advancing lock-step with software testbenches (`scemi_clock_advance`, `scemi_clock_current_cycle`).
- **C-ABI Header**: `include/scemi.h` is provided for compiling C/C++ co-emulation proxies.

---

## 5. Analog / Mixed-Signal (AMS) Waveform Engine

The native GUI (`sim_gui.exe`) includes a high-performance continuous real-valued Analog/Mixed-Signal rendering pipeline:
- **Continuous Traces**: Real-time floating-point analog signal rendering with automatic linear, staircase, and cubic spline interpolation.
- **Autoscaling & Physical Units**: Automatic span detection, baseline grid lines, and physical unit suffixes (`V`, `mV`, `mA`, `uA`).
- **Cursor Readouts**: Floating-point instantaneous value readouts along the cursor timeline.
- **SerDes Eye Diagrams**: High-speed digital differential eye diagram displays with UI-period slicing and jitter accumulation.

---

## 6. Quick Verification Walkthrough

```cmd
:: 1. Create a work library
vlib work

:: 2. Inspect available libraries
vdir lib/ieee
vdir lib/uvm-1.2

:: 3. Compile SystemVerilog or VHDL design
vlog my_design.sv
vcom my_filter.vhd

:: 4. Optimize design
vopt work.my_design -o my_design_opt

:: 5. Run simulation
vsim work.my_design_opt -c -do "run 100ns; quit -f"

:: 6. Launch GUI workbench with AMS waveform viewer
sim_gui
```
