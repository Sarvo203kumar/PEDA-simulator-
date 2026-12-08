# Guide 06: Formal Property Verification & Logical Equivalence Checking (LEC)

Dynamic simulation cannot explore every possible state permutation of a complex digital chip. **Formal Verification** uses mathematical solvers to exhaustively prove that the design satisfies all requirements under every legal input scenario.

---

## 1. The Two Pillars of Formal Pre-Silicon Validation

| Formal Technique | What it Proves | When to Run | Open-Source Tool |
| :--- | :--- | :--- | :--- |
| **Formal Property Verification (FPV / ABV)** | Proves that SystemVerilog Assertions (`assert property`) hold true for all reachable states across infinite time. | During RTL development and protocol verification. | **SymbiYosys (`sby`)** |
| **Logical Equivalence Checking (LEC)** | Mathematically proves that the synthesized or post-PnR gate netlist matches the golden RTL logic 100%. | After Synthesis and after Place-and-Route. | **Yosys (`equiv_*`)** |

---

## 2. Assertion-Based Verification (SVA)

SystemVerilog Assertions (SVA) specify design properties declaratively.

### Core Constructs:
* **`assert property`:** Proves that an invariant holds. If it fails, a formal engine produces a minimal counterexample trace.
* **`assume property`:** Restricts inputs to legal protocol behavior (e.g. valid data cannot be `X`).
* **`cover property`:** Proves that an interesting corner-case state is mathematically reachable.

### Example: AXI Handshake Property
```systemverilog
// Protocol Rule: Once VALID is asserted, it MUST remain high until READY is asserted.
// DATA must also remain stable while waiting for READY.
property p_valid_data_stable;
  @(posedge clk) disable iff (!rst_n)
  (valid_in && !ready_in) |=> (valid_in && $stable(data_in));
endproperty

a_valid_data_stable: assert property (p_valid_data_stable)
  else $error("[SVA ERROR] Valid or Data changed before Ready was received!");
```

### Running Formal Property Verification with SymbiYosys (`sby`):
Create a configuration file (`check_formal.sby`):
```ini
[options]
mode bmc
depth 20

[engines]
smtbmc z3

[script]
read -formal chip_top.v
prep -top chip_top

[files]
chip_top.v
```
Execute formal proof:
```bash
sby -f check_formal.sby
```
* **Result:** Either `PASS` (mathematically proven) or `FAIL` with a VCD counter-example showing the exact clock cycle sequence that broke the assertion.

---

## 3. Logical Equivalence Checking (LEC)

During chip implementation, tools optimize logic, insert scan chains, and balance clock trees. **LEC proves that no logic was corrupted** during these transformations.

```
       +------------+
       | Golden RTL |
       +------------+
              |
              v (Synthesis / PnR)
       +-------------------------+
       | Mapped Gate Netlist     |
       +-------------------------+
              |
              +--------> [ Yosys LEC Engine ] <--------+
                                  |
                                  v
                      +-----------------------+
                      | SUCCESS: 0 Mismatches |
                      | Formally Equivalent!  |
                      +-----------------------+
```

### Automated Yosys LEC Script (`run_lec.ys`):
```tcl
# 1. Read Golden RTL Implementation
read_verilog -sv src/chip_top.v
prep -flatten -top chip_top
splitnets -ports
design -stash golden

# 2. Read Synthesized Gate-Level Netlist
read_verilog -sv gate_netlist/chip_top_synth.v
read_verilog -lib /path/to/pdk/sky130_fd_sc_hd.v
prep -flatten -top chip_top
splitnets -ports
design -stash gate

# 3. Create Equivalence Miter Circuit
design -copy-from golden -as golden chip_top
design -copy-from gate   -as gate   chip_top
equiv_make golden gate miter

# 4. Prove Equivalence
hierarchy -top miter
equiv_simple
equiv_status -assert
```

If the gate netlist is logically identical to the RTL, Yosys outputs:
```text
Equivalence check result: SUCCESS (0 unproven equivalence points)
```
If an error exists (e.g. an inverted reset or dropped multiplexer input), Yosys highlights the exact failing flip-flop or primary output pin.

