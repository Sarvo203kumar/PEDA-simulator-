# Comprehensive QuestaSim Native Windows Desktop Workbench Specification
## Full Feature Reproduction: Menus, Multi-Cursor Waveform Engine, Radix Switching, Panes, and SVA/Coverage Views

**Document ID:** `SPEC-EDA-GUI-WIN32-002`  
**Status:** RESOLVED & AUDITED (EGM Multi-Persona Hostile Audit Completed)  
**Author:** Pure Rust EDA Systems Engineering Team  
**Reference Source:** Siemens QuestaSim 10.4e (`C:\questasim64_10.4e\tcl\vsim`, `vish.exe`, `vsim.exe`, `modelsim.ini`)  
**Target Platform:** Windows 10/11 x86_64 (`stable-x86_64-pc-windows-gnu`)

---

## 1. Executive Summary & Audited Architecture

Following REA reverse engineering analysis of Siemens QuestaSim 10.4e and EGM hostile reviews, the QuestaSim native desktop software integrates:

1. **Full 10-Menu Structure:**
   - **File:** `New`, `Open...`, `Save Format`, `Export VCD`, `Exit`
   - **Edit:** `Undo`, `Redo`, `Copy`, `Paste`, `Select All`, `Preferences...`
   - **View:** `Structure (Hierarchy)`, `Objects (Signals)`, `Waveform`, `Source Code`, `Coverage & SVA`, `Transcript Console`
   - **Compile:** `Compile...`, `Compile All`, `Compile Options...`
   - **Simulate:** `Start Simulation...`, `Run 10ns`, `Run 50ns`, `Run 100ns`, `Run 500ns`, `Run 1us`, `Run -All`, `Step Delta`, `Restart`, `Break`
   - **Add:** `To Wave (Selected Signal)`, `To Wave (All Signals)`, `To Wave (All in Region)`
   - **Wave:** `Zoom In`, `Zoom Out`, `Zoom Full`, `Add Marker 2`, `Toggle Marker`, `Radix -> Hex / Decimal / Binary / ASCII`
   - **Tools:** `Coverage Summary`, `SVA Assertion Browser`, `Memory Hex Editor`, `Waveform Compare`
   - **Window:** `Reset Layout to Default`, `Tile Panes`
   - **Help:** `About QuestaSim Pure Rust`, `Command Help`, `IEEE 1800-2023 Guide`

2. **Dual-Cursor Waveform Engine & Delta Math:**
   - **Cursor 1 (Primary Yellow Marker):** Tracks mouse scrubbing and updates signal values.
   - **Cursor 2 (Secondary Cyan Marker):** Placed via button or right-click.
   - **Delta Display:** $\Delta t = |t_2 - t_1|$, with frequency $f = 1 / \Delta t$ guarded against division-by-zero.

3. **Complete 4-State Radix Formatter:**
   - Hexadecimal, Decimal, Binary, and ASCII with proper $W$-width masking and X/Z propagation.

4. **Multi-View Modes in Pane 3:**
   - `Waveform`: GDI canvas with square waves, hex buses, cursors, markers.
   - `SourceCode`: SystemVerilog RTL source browser with line numbers.
   - `CoverageAndSva`: Functional coverage progress bars and SVA 4-state table (`PASS`, `FAIL`, `ACTIVE`, `VACUOUS`).

5. **Bottom Status Bar:**
   - Real-time simulation time, delta cycle, status, resolution, and selected net.
