# Guide 07: Clock Domain Crossing (CDC) & Static Linting

Asynchronous Clock Domain Crossings (CDC) and coding violations are leading causes of post-silicon failures. Standard RTL simulation **cannot** detect metastability because digital simulators treat all transitions as instantaneous binary `0` or `1`.

---

## 1. The Physics of Metastability

When a signal changes value within the setup ($t_{su}$) or hold ($t_h$) timing window of a flip-flop clocked by an independent, asynchronous clock:
1. The internal master-slave latch cannot settle cleanly.
2. The flip-flop output voltage enters an undefined state between $0V$ and $V_{DD}$ for a prolonged duration.
3. Downstream combinational gates interpret this voltage unpredictably (some see `0`, some see `1`), causing **system lockup, corrupted registers, and silent failure**.

```
Clock A (100MHz)  ---|Data Source|---> [ ASYNCHRONOUS CROSSING ] ---> |Data Receiver|--- Clock B (33MHz)
                                              ^
                                              |
                                  Risk of METASTABILITY!
```

---

## 2. Standard CDC Synchronizers

### Technique 1: Two-Flip-Flop (2-FF) Synchronizer (Single-Bit Signals)
Used for slow, quasi-static control signals (e.g., enable bits, interrupts):

```
Async Input ---> [ D-FF 1 (Meta-flop) ] ---> [ D-FF 2 (Sync-flop) ] ---> Synchronized Output
                      ^                            ^
                      |                            |
                 Clock B (Destination)        Clock B (Destination)
```

* **Rule:** The two flip-flops must be placed physically adjacent in physical design to maximize Mean Time Between Failures (MTBF). Use synthesis attributes:
  ```verilog
  (* ASYNC_REG = "TRUE" *) reg sync_ff1, sync_ff2;
  ```

### Technique 2: Gray Code Pointers (Multi-Bit Buses)
* **Never pass a multi-bit binary counter across a clock domain.**
* In a binary counter from `0111` to `1000`, all 4 bits toggle at once. If bit skew causes them to arrive at different moments, the receiver reads false intermediate states (`1111`, `0000`, etc.).
* **Solution:** Convert pointers to **Gray Code**, where only **1 bit** changes between consecutive numbers (e.g. `000 -> 001 -> 011 -> 010`).

### Technique 3: Asynchronous Reset Synchronizers (RDC)
* An asynchronous reset must assert immediately when power drops, but must **deassert synchronously** with the clock edge to prevent race conditions:
```verilog
// Reset Synchronizer (Asynchronous Assert, Synchronous Deassert)
always @(posedge clk or negedge async_rst_n) begin
    if (!async_rst_n) begin
        rst_sync_1 <= 1'b0;
        sync_rst_n <= 1'b0;
    end else begin
        rst_sync_1 <= 1'b1;
        sync_rst_n <= rst_sync_1;
    end
end
```

---

## 3. Automated Static Linting with Verilator

Before any testbench or synthesis is run, execute automated linting to catch coding defects:

```bash
verilator --lint-only -Wall src/chip_top.v
```

### Critical Lint Violations to Eliminate:
| Lint Flag | Defect Detected | Consequence if Ignored |
| :--- | :--- | :--- |
| `LATCH` | Unintentional inferred latch | Incomplete `case` or `if` branch creates unwanted memory element, causing severe timing violations. |
| `WIDTH` | Bitwidth mismatch in assignment | High-order bits are silently truncated or low-order bits are zero-padded. |
| `COMBDLY` | Delayed combinational assignment (`assign #1 Y = A`) | Ignored during synthesis; causes simulation vs. synthesis mismatch. |
| `UNDRIVEN` | Wire declared but never assigned | Signal floats at high-Z (`Z`), propagating unknowns across the chip. |
| `UNOPTFLAT`| Combinational logic loop | Circular logic dependency causing simulation to hang or oscillate indefinitely. |

---

## 4. Pre-Silicon CDC Audit Rules
1. **Zero direct sampling:** Every signal from an external asynchronous clock domain must pass through a synchronizer before touching internal logic.
2. **False path declaration:** In SDC timing constraints, declare CDC paths as false paths only after verified synchronizers are in place:
   ```tcl
   set_false_path -from [get_clocks clk_a] -to [get_pins {*sync_reg_1*/D}]
   ```
3. **Reset Tree Timing:** Ensure reset deassertion satisfies minimum reset recovery and removal timing checks during Static Timing Analysis.

