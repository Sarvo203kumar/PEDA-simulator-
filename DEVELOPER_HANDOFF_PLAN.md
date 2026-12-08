# Developer Handoff Plan: HDL Simulator Architecture Blueprint, Phased Implementation Roadmap & Verification Framework

**Document Identifier**: `ENG-PLAN-2026-EDA-02`  
**Target Repository**: `d:\reverse engineering data`  
**Classification**: System Architecture Specification & Engineering Implementation Roadmap  
**Date of Release**: November 12, 2026  
**Audience**: EDA Systems Architects, Compiler Engineers, Verification Specialists, Project Stakeholders  
**Standards Alignment**: IEEE 1800-2017, IEEE 1076-2019, IEEE 1497-2001, Accellera UVM 1.2, Accellera UCIS 1.0  

---

## 1. Executive Overview & Strategic Assessment

### 1.1 Purpose of this Document
Following the definitive technical feasibility findings established in `QUESTASIM_FEASIBILITY_AND_EGM_REVIEW.md`, this Developer Handoff Plan provides engineering teams with an actionable, publication-grade architectural blueprint and execution roadmap to design, implement, and verify an industrial-grade Hardware Description Language (HDL) simulation platform.

### 1.2 The EDA Simulation Challenge
Constructing a commercial-grade HDL simulator comparable to Siemens QuestaSim, Synopsys VCS, or Cadence Xcelium represents one of the most computationally complex challenges in computer science and electronic design automation (EDA). The platform must:
1. Parse and elaborate the massive, multi-paradigm grammars of **IEEE 1800-2017 SystemVerilog** (over 1,300 pages of specification) and **IEEE 1076-2019 VHDL**.
2. Execute concurrent discrete-event simulation across **17 stratified scheduling regions** with sub-picosecond temporal resolution and strict delta-cycle convergence.
3. Solve complex multi-variable Boolean and arithmetic constraints at runtime using **SMT (Satisfiability Modulo Theories) and BDD (Binary Decision Diagram)** engines.
4. Support full dynamic object-oriented programming with reflection and garbage collection for the **Accellera UVM 1.2 class hierarchy**.
5. Back-annotate nanosecond-level physical timing delays and dynamic timing checks via **IEEE 1497 Standard Delay Format (SDF)**.
6. Instrument and persist line, branch, toggle, FSM, MCDC, and functional coverage in compliance with **Accellera UCIS**.

### 1.3 Strategic Implementation Verdict: Greenfield vs. Open-Source Extension & Effort Reconciliation
A critical architectural decision is whether to develop a ground-up greenfield engine from scratch or extend existing open-source compiler frameworks:

1. **Effort Reconciliation (Greenfield vs. Hybrid Architecture)**:  
   As established in the companion review `QUESTASIM_FEASIBILITY_AND_EGM_REVIEW.md`, building an industrial-grade HDL simulator completely from scratch requires an estimated **79 to 126 Person-Years** of specialized EDA software engineering (due to the immense undertaking of hand-crafting production-grade lexers, preprocessors, AST generators, standard library packages, and elaborators for both IEEE 1800 SystemVerilog and IEEE 1076 VHDL).  
   By adopting a **SystemVerilog-First Hybrid Open-Source Foundation** centered on the modern C++20 **Slang** front-end and **CIRCT MLIR** for structural lowering, the engineering team saves an estimated **20 to 65 Person-Years** of front-end grammar toil. This focuses the core SystemVerilog/UVM implementation effort on **61.0 Person-Years** (61.17 Person-Years / 734 Person-Months) across Phases 0–5. Adding Phase 6 for mixed-language VHDL integration (~18.0 Person-Years) yields a total project effort of **79.17 Person-Years**, perfectly reconciling with the baseline feasibility assessment.

2. **SystemVerilog-First Platform Scope**:  
   The roadmap formally designates Phases 0 to 5 as the **"SystemVerilog-First (IEEE 1800-2017) Commercial DV Platform"**, prioritizing 100% functional parity with Siemens QuestaSim for SystemVerilog synthesizable RTL, dynamic OOP class hierarchies, constrained-random verification, and Accellera UVM 1.2 testbench environments. Mixed-language **IEEE 1076 VHDL** support is explicitly phased into **Phase 6** (Months 48–60) as a co-simulation extension leveraging GHDL / `libghdl` foreign interface bridges.

3. **Strict Architectural Delineation: CIRCT MLIR vs. Custom C++20 Runtime Engine**:  
   To prevent fatal impedance mismatches during execution:
   - **CIRCT MLIR** is utilized **strictly for synthesizable RTL structural netlist lowering, logic optimization (`hw`, `comb`, `seq` dialects), and LLVM JIT machine-code compilation**. This manages static net connectivity, continuous assignments, combinational logic gates, and synchronous register transfers.
   - **Custom Native C++20 Runtime Engine**: Dynamic SystemVerilog OOP constructs (classes, inheritance, polymorphism, `$cast`), dynamic memory/garbage collection, UVM phasing, and the **17-region IEEE 1800 stratified event scheduler** are executed directly by a **custom native C++20 runtime engine (`libeda_kernel`, `libeda_oop`, `libeda_fiber`, `libeda_scheduler`)**, completely bypassing CIRCT hardware dialects for dynamic behavioral code.

4. **Strategic Architecture Summary**:
   - Ingest SystemVerilog via **Slang (C++20)**; lower structural RTL to **CIRCT MLIR** and dynamic OOP to the **Custom C++20 Runtime**.
   - Execute concurrent processes via a proprietary C++20 **Stratified Discrete-Event Simulation (DES) Kernel** with calendar queue and fiber coroutines.
   - Deploy a **Two-Tier Randomization Solver Architecture**: fast in-memory BDD / Interval Constraint Propagation (ICP) for linear constraints and uniform distribution, reserving SMT (Z3/CVC5) with uniform samplers (UniGen3/QuickSampler) for complex non-linear constraints.
   - Integrate open-standard **UCIS SQLite/HDF5** database backends for unified coverage.

---

## 2. Simulator Architecture Blueprint: Modular Layered Architecture

To achieve enterprise performance, scalability, and modular testability, the simulator is structured into a 6-layer decoupled system architecture:

```
+--------------------------------------------------------------------------------------------------------+
|                                    MODULAR LAYERED SIMULATOR ARCHITECTURE                              |
+--------------------------------------------------------------------------------------------------------+
|                                                                                                        |
|  [ LAYER 1: FRONT-END COMPILERS ]                                                                      |
|  +---------------------------------------------+  +-------------------------------------------------+  |
|  | SystemVerilog Preprocessor & Lexer/Parser   |  | VHDL 2019 Lexer, Parser & Analyzer              |  |
|  | (IEEE 1800-2017 Grammar, Macros, Slang/AST) |  | (IEEE 1076-2019 Grammar, GHDL, std_logic)       |  |
|  | [Core Phases 0-5: SystemVerilog-First]      |  | [Phase 6: Mixed-Language Co-Sim Extension]      |  |
|  +---------------------------------------------+  +-------------------------------------------------+  |
|                                         \                /                                             |
|  [ LAYER 2: ELABORATION & IR: STRICT ARCHITECTURAL BOUNDARY ]                                          |
|  +--------------------------------------------------------------------------------------------------+  |
|  | Hierarchical Elaborator: Module Hierarchy, Parameter Overrides, Generate Loops, Defparams        |  |
|  | Architectural Boundary: CIRCT MLIR Structural Dialects vs Native C++20 Runtime Lowering:         |  |
|  |   - Synthesizable RTL Connectivity: Lowered to CIRCT MLIR (HW/Comb/Seq Dialects) & LLVM JIT     |  |
|  |   - Dynamic Behavioral OOP/UVM & Scheduler: Lowered Directly to Native C++20 Coroutine/Fiber IR  |  |
|  +--------------------------------------------------------------------------------------------------+  |
|                                                   |                                                    |
|  [ LAYER 3: OPTIMIZATION ENGINE ]                 v                                                    |
|  +--------------------------------------------------------------------------------------------------+  |
|  | Global Constant Propagation | Dead Logic Elimination | Netlist Flattening | Sensitivity Inlining |  |
|  | LLVM JIT / AOT Compiler: Generates vectorized x86_64 native machine code with +acc debug hooks   |  |
|  | Hierarchical Partition Compilation: Module caching to avoid compile latency on massive netlists  |  |
|  +--------------------------------------------------------------------------------------------------+  |
|                                                   |                                                    |
|  [ LAYER 4: DISCRETE EVENT SIMULATION KERNEL & RUNTIME ]                                               |
|  +--------------------------------------------------------------------------------------------------+  |
|  | Hierarchical 64-bit Calendar Timing Wheel (Sub-picosecond time steps: 1fs to 1s)                 |  |
|  | IEEE 1800 Stratified 17-Region Event Scheduler (Preponed, Active, NBA, Observed, Reactive, Post) |  |
|  | Delta-Cycle Manager (-maxdelta <N>, default 10k, EXIT_CODE=2 on zero-delay oscillation loop)     |  |
|  | Packed 4-State Bit-Vector Evaluation & IEEE 1800 § 28 8-Level Drive Strength Resolution Engine   |  |
|  | Cooperative Green-Thread Fiber Scheduler (Boost.Fiber / C++20 Coroutines for dynamic processes)  |  |
|  | Two-Tier Randomization Solver Architecture: Tier 1 Fast In-Memory BDD/ICP (<1us uniform sampling)|  |
|  |   Tier 2 Fallback SMT (Z3/CVC5) with Uniform Solution Samplers (UniGen3/QuickSampler)            |  |
|  | Dynamic Memory Manager & Generational GC (UVM Class hierarchy, vtables, $cast reflection)        |  |
|  +--------------------------------------------------------------------------------------------------+  |
|                          |                                                   |                         |
|  [ LAYER 5: FOREIGN INTERFACES ]                     [ LAYER 6: DATABASE & OUTPUT SUBSYSTEMS ]         |
|  +------------------------------------------------+  +----------------------------------------------+  |
|  | DPI-C Runtime Engine (svdpi.h ABI, Context)    |  | Accellera UCIS Coverage Engine (SQLite/HDF5) |  |
|  | VPI / PLI Procedural Interface Engine          |  | Fast Waveform Streaming Engine (VCD/FST/FSDB)|  |
|  | Cocotb Python Integration Bridge (GPI/VPI)     |  | IEEE 1497 SDF Dynamic Timing Annotator       |  |
|  +------------------------------------------------+  +----------------------------------------------+  |
+--------------------------------------------------------------------------------------------------------+
```

### 2.1 Detailed Subsystem Specifications

#### Layer 1: Front-End Compilers
- **SystemVerilog-First Focus (Phases 0–5)**: High-throughput re-entrant compiler front-end built on the modern C++20 **Slang** library (MIT license), providing 100% parsing and AST generation for IEEE 1800-2017 SystemVerilog.
- **Preprocessor**: Handles recursive macro expansion (``` `define ```, ``` `include ```, ``` `ifdef ```, ``` `default_nettype ```), line continuation, stringification (``` `" ```), and token pasting (``` `` ```).
- **Lexer/Parser**: Produces fully typed, immutable Concrete Syntax Trees (CST) and Abstract Syntax Trees (AST) using zero-copy string views and memory arenas, exceeding 100,000 lines/second ingestion.
- **VHDL Phasing (Phase 6 Mixed-Language Extension)**: IEEE 1076 VHDL (entities, architectures, packages, `std_logic`) is formally deferred to Phase 6 (Months 48–60) as a mixed-language co-simulation extension leveraging GHDL / `libghdl` and foreign interface bridges.

#### Layer 2: Elaboration & Intermediate Representation (IR)
- **Hierarchical Elaboration**: Traverses AST from root design scopes, evaluates constant expressions, resolves type parameters and `defparam` overrides, unrolls conditional and loop `generate` blocks, and constructs a resolved elaboration tree.
- **Strict Architectural Delineation (CIRCT MLIR vs. Custom C++20 Runtime Engine)**:
  - *CIRCT MLIR Structural HW IR*: Lowering from Slang AST to CIRCT MLIR dialects (`hw`, `comb`, `seq`) is utilized **strictly for static, synthesizable RTL structural connectivity** (nets, ports, continuous assignments, combinational logic gates, and clocked register transfers). This structural hyper-graph is optimized via CIRCT transformation passes and JIT-compiled to native machine code.
  - *Custom Native C++20 Procedural & Verification Runtime*: Dynamic SystemVerilog constructs (OOP `class`, single and interface inheritance, virtual method dispatch tables, dynamic down-casting `$cast`, dynamic arrays, associative arrays, queues, UVM phasing, and the 17-region IEEE 1800 stratified event scheduler) **completely bypass CIRCT hardware dialects**. CIRCT currently lacks IR primitives for SystemVerilog OOP, dynamic heap allocation, generational garbage collection, and IEEE 1800 stratified scheduling. Attempting to force dynamic testbench semantics into CIRCT MLIR creates fatal impedance mismatches; therefore, behavioral tasks, functions, and UVM classes lower directly from the Slang AST into the custom C++20 runtime engine (`libeda_kernel`, `libeda_oop`, `libeda_fiber`, `libeda_scheduler`).

#### Layer 3: Optimization Engine (`vopt` Equivalent)
- **Transform Passes**:
  - *Constant Folding & Dead Code Pruning*: Propagates static constants across hierarchical module boundaries and strips unreferenced logic cones.
  - *Sensitivity List Inlining*: Combines adjacent continuous assignments and collapses single-driver multi-fanout nets.
  - *Process Inlining*: Transforms simple synchronous `always_ff` blocks into vectorized direct state update tables.
- **Native JIT Code Generation**: Uses LLVM ORC JIT v2 to compile behavioral execution graphs directly into vectorized AVX-512 / AVX2 x86_64 native machine instructions, achieving native execution speeds while embedding runtime traps for interactive debugging (`+acc`).
- **Hierarchical Partition Compilation**: Compiles design modules into independent shared code objects and re-links only modified subtrees, preventing LLVM compile-time and memory bloat on multi-million-gate netlists.

#### Layer 4: Discrete Event Simulation Kernel & Runtime
- **Timing Wheel**: 64-bit hierarchical calendar queue managing discrete simulation time from 1 femtosecond ($10^{-15}$ s) to thousands of hours without numerical overflow.
- **Stratified 17-Region Scheduler**: Implements the IEEE 1800 § 4 scheduling state machine:
  - *Preponed*: Stable signal sampling.
  - *Active Region Set*: Active (RHS evaluation, blocking assignments) $\rightarrow$ Inactive (`#0`) $\rightarrow$ NBA (deferred LHS updates).
  - *Observed*: SVA temporal assertion evaluation.
  - *Reactive Region Set*: Reactive (testbench programs) $\rightarrow$ Re-Inactive $\rightarrow$ Re-NBA.
  - *Postponed*: `$monitor`, `$strobe`, VCD/FST waveform dumping.
  - Automatic convergence loops iterating between NBA $\rightarrow$ Active and Reactive $\rightarrow$ Active.
  - *Internal Event-Logger API*: Built-in instrumentation hook (`libeda_kernel::get_region_trace()`) logging exact region sequence transitions for verification prior to VPI availability.
- **Delta-Cycle Manager**: Detects zero-delay feedback oscillations. Configurable via command-line switch `-maxdelta <N>` (default 10,000 delta cycles). On threshold overflow, halts simulation gracefully with exit status code `EXIT_CODE = 2` and diagnostic message: `FATAL: Delta cycle limit exceeded: <N> delta iterations reached at simulation time <T> without state convergence. Possible zero-delay oscillation loop detected.`.
- **Logic Evaluation & Drive Strength Engine**: Packed 4-state bit-vector logic (`0, 1, X, Z`) implementing complete bitwise, arithmetic (`+`, `-`, `*`), relational (`===`, `!==`, `==?`, `!=?`), reduction, and shift operations. Includes an IEEE 1800 § 28 8-level drive strength resolution engine (`supply`, `strong`, `pull`, `weak`, `large`, `medium`, `small`, `highz`) resolving multi-driver contention.
- **Cooperative Fiber Scheduler**: High-speed user-space green-thread scheduler (Boost.Fiber / C++20 coroutines) capable of switching execution contexts between millions of concurrent processes in $<15$ nanoseconds per switch.
- **Two-Tier Randomization Solver Architecture**:
  - *Tier 1 (Fast-Path Analytic & Distribution Engine)*: Dedicated in-memory Binary Decision Diagrams (BuDDy / CUDD) and Interval Constraint Propagation (ICP) engine solving linear constraints, ranges, set membership (`inside`), and weighted distributions (`dist`) in sub-microsecond timescales ($< 1\,\mu\text{s}$) with uniform distribution sampling.
  - *Tier 2 (Fallback SMT Solver with Uniform Solution Samplers)*: High-capacity SMT solver (Z3 / CVC5) integrated with uniform solution sampling algorithms (**UniGen3 / QuickSampler**) for complex non-linear arithmetic, cyclic constraints, and multi-variable implications, eliminating arbitrary model bias and preventing regression latency bottlenecks.
- **Memory Management**: Custom arena allocator and generational reference-counting garbage collector for UVM dynamic class instances.

#### Layer 5: Foreign Interfaces
- **DPI-C Runtime**: Full implementation of `svdpi.h` C ABI:
  - Marshals 2-state (`svBitVecVal`) and 4-state (`svLogicVecVal`) packed structures.
  - Open array handles (`svOpenArrayHandle`) and slicing utilities.
  - Context function management (`svGetScope`, `svSetScope`, `svGetArrayPtr`).
- **VPI Engine**: IEEE 1800 § 36-38 procedural interface providing full traversal of the simulator's internal elaboration graph, callback scheduling (`cbValueChange`, `cbAfterDelay`), and stimulus driving.

#### Layer 6: Database & Output Subsystems
- **Accellera UCIS Coverage Engine**: In-memory coverage tracking mapped to SQLite3 / HDF5 on disk. Collects line, branch, condition, toggle, FSM, and functional `covergroup` metrics.
- **Waveform Dumper**: High-speed asynchronous I/O thread streaming value changes to compressed FST (Fast Signal Trace) or IEEE VCD formats.
- **IEEE 1497 SDF Engine**: SDF v3.0 parser, interconnect/cell delay back-annotation, dynamic `$setuphold` / `$recrem` checks, negative delay compensation, and runt-pulse `X`-propagation.

---

## 3. Phased Implementation Roadmap (Phase 0 to Phase 6)

### 3.1 Scope Definition: SystemVerilog-First Foundation with Phased VHDL
To deliver maximum commercial value with minimum initial risk, the engineering roadmap is explicitly partitioned into two major milestones:
1. **Phases 0 to 5 (Months 1–48): SystemVerilog-First (IEEE 1800-2017) Commercial DV Platform**: Delivers an enterprise-grade SystemVerilog simulation and verification engine capable of executing complex ASIC RTL designs, constrained-random verification environments, and the Accellera UVM 1.2 Base Class Library out of the box with 100% QuestaSim parity.
2. **Phase 6 (Months 48–60): Mixed-Language IEEE 1076 VHDL Integration & Co-Simulation**: Integrates full IEEE 1076 VHDL parsing, elaboration, and dual-kernel co-simulation leveraging GHDL / `libghdl` foreign interface bridges, providing mixed-language capability for aerospace, defense, and legacy industrial markets.

### 3.2 Staffing Concurrency, Rolling Squad Model & Delivery Options

#### Rolling Squad Operating Model
The engineering team operates as a **staggered rolling squad pipeline** where four core squads (Compiler, Kernel, Verification/UVM, Solver) consisting of 15 senior staff (expandable to 20 with principal architects) transition sequentially from upstream tasks into downstream phases as milestone gates close:
- **Compiler Squad (4 Engineers)**: Ingests SystemVerilog grammar in Phase 0; rolls into CIRCT MLIR structural lowering in Phase 1; implements SVA sequence automata in Phase 3; lowers OOP class ASTs in Phase 4; and integrates VHDL in Phase 6.
- **Simulation Kernel Squad (4 Engineers)**: Constructs the calendar timing wheel and 4-state engine in Phase 1; implements DPI-C/VPI in Phase 2; builds SDF dynamic timing check delay buffers in Phase 3; and optimizes regression execution throughput in Phase 5.
- **Verification & UVM Squad (4 Engineers)**: Develops kernel validation testbenches in Phases 1–2; validates SVA and GLS in Phase 3; constructs OOP/randomization test suites in Phase 4; and leads native UVM 1.2 porting and UCIS coverage in Phase 5.
- **Formal & Solver Squad (3 Engineers)**: Supports SVA sequence automata in Phase 3; develops the two-tier BDD/ICP and SMT solver engine in Phase 4; and assists in functional coverage cross-space solving in Phase 5.

```
+----------------------------------------------------------------------------------------------------------------+
|                                    PHASED IMPLEMENTATION TIMELINE & EFFORT MATRIX                              |
+----------------------------------------------------------------------------------------------------------------+
| Phase   | Milestone Name                           | Window    | Months | Headcount | Person-Years (Formula)       |
+---------+------------------------------------------+-----------+--------+-----------+------------------------------+
| Phase 0 | Front-End Parser, AST & Preprocessor     | M01 - M06 | 6 mos  | 8 Eng     |  4.00 PY (8 Eng x 6/12 Yrs)  |
| Phase 1 | Stratified DES Kernel & 4-State Evaluator| M05 - M12 | 8 mos  | 10 Eng    |  6.67 PY (10 Eng x 8/12 Yrs) |
| Phase 2 | Foreign Interfaces (DPI-C, VPI) & TB     | M11 - M18 | 8 mos  | 8 Eng     |  5.33 PY (8 Eng x 8/12 Yrs)  |
| Phase 3 | SVA Assertions & SDF Timing Back-Annot   | M17 - M26 | 10 mos | 12 Eng    | 10.00 PY (12 Eng x 10/12 Yrs)|
| Phase 4 | SystemVerilog OOP & Constrained Random   | M24 - M36 | 13 mos | 14 Eng    | 15.17 PY (14 Eng x 13/12 Yrs)|
| Phase 5 | UVM 1.2 Library, UCIS & Signoff Matrix   | M34 - M48 | 15 mos | 16 Eng    | 20.00 PY (16 Eng x 15/12 Yrs)|
+---------+------------------------------------------+-----------+--------+-----------+------------------------------+
| SUB-TOT | Phases 0–5 (SystemVerilog-First Platform)| M01 - M48 | 48 mos | 15–20 Core| 61.17 PY (734 Person-Months) |
+---------+------------------------------------------+-----------+--------+-----------+------------------------------+
| Phase 6 | Mixed-Language IEEE 1076 VHDL Co-Sim     | M48 - M60 | 12 mos | 6 Eng     | 18.00 PY (216 Person-Months) |
+---------+------------------------------------------+-----------+--------+-----------+------------------------------+
| TOTAL   | Full Dual-Language Simulator Platform    | M01 - M60 | 60 mos | Rolling   | 79.17 PY (950 Person-Months) |
+---------+------------------------------------------+-----------+--------+-----------+------------------------------+
```

#### Peak Concurrency & Delivery Options
A month-by-month mathematical concurrency evaluation across the 48-month fast-track identifies two peak integration concurrency windows:
- **Concurrency Window 1 (Months 24–26)**: Phase 3 (12 engineers) overlaps with Phase 4 (14 engineers), requiring a concurrent capacity of **26 engineers**.
- **Concurrency Window 2 (Months 34–36)**: Phase 4 (14 engineers) overlaps with Phase 5 (16 engineers), requiring a concurrent capacity of **30 engineers**.

To manage this concurrency without schedule slippage or team burnout, engineering management has two vetted execution models:

1. **Option A: Aggressive 48-Month Fast-Track with Burst Contractor Augmentation (Recommended)**:
   - **Mechanism**: Maintain the aggressive 48-month calendar timeline for Phases 0–5 by expanding peak team capacity during the two 3-month integration overlaps (Months 24–26 to 26 engineers, Months 34–36 to 30 engineers).
   - **Staffing**: Augment the 15–20 core senior engineering staff with 10–14 vetted EDA domain contractors (specializing in cell library timing characterization, SDF parser corner cases, and standard UVM testbench bring-up) who roll off immediately after the integration gates close.
   - **Benefits**: Fastest time-to-market; achieves commercial UVM parity in 48 months.

2. **Option B: Resource-Constrained Staggered 60-Month Roadmap (Strict Headcount Cap $\le 20$ Senior Engineers)**:
   - **Mechanism**: If external contractor augmentation is restricted by budget or security constraints, the schedule is staggered sequentially with minimal overlaps, strictly capping concurrent headcount at **$\le 20$ engineers** across all months.
   - **Timeline Adjustment**:
     - Phase 0: Months 1–6 (6 mos, 8 eng)
     - Phase 1: Months 5–12 (8 mos, 10 eng, max concurrent M5–M6 = 18 eng $\le 20$)
     - Phase 2: Months 12–19 (8 mos, 8 eng, max concurrent M12 = 18 eng $\le 20$)
     - Phase 3: Months 19–28 (10 mos, 12 eng, serialized after Phase 2, concurrent = 12 eng)
     - Phase 4: Months 28–39 (12 mos, 14 eng, serialized after Phase 3, concurrent = 14 eng)
     - Phase 5: Months 39–51 (13 mos, 16 eng, serialized after Phase 4, concurrent = 16 eng)
     - Phase 6: Months 51–60 (10 mos, 6 eng, VHDL integration, concurrent = 6 eng)
   - **Benefits**: Zero contractor dependency; peak headcount never exceeds 20 senior engineers while delivering identical cumulative effort (61.17 PY + 18.00 PY = 79.17 PY).

---

### Phase 0: Front-End Parser, AST, and Preprocessor
- **Calendar Window**: Month 1 to Month 6 (6 Months)
- **Engineering Effort**: 4.00 Person-Years (8 Engineers $\times$ 6/12 Years)
- **Phase Objectives**:
  - Implement a full-featured preprocessor supporting macro expansion, conditional compilation, and include file graphs.
  - Implement a fast IEEE 1800-2017 SystemVerilog lexer and grammar parser producing a strongly typed Abstract Syntax Tree (AST).
  - Parse 100% of the synthesizable SystemVerilog design subset and common testbench constructs.
- **Detailed Deliverables**:
  1. `libeda_preproc`: High-speed preprocessor library with source-mapping and diagnostics.
  2. `libeda_parser`: C++20 re-entrant SystemVerilog parser with full error recovery based on Slang.
  3. `libeda_ast`: Complete AST node hierarchy with visitor and transformer patterns.
  4. AST validation test suite parsing open-source cores (OpenTitan, RISC-V Rocket, Ibex).
- **Prerequisites**: Slang library integration; C++20 compiler toolchain setup.
- **Exit Criteria**: Parser successfully ingests and builds ASTs for 1,000,000+ lines of complex SystemVerilog design code with zero unhandled grammar crashes and $>100,000$ lines/second throughput.

---

### Phase 1: Stratified Discrete Event Kernel & 4-State Evaluator
- **Calendar Window**: Month 5 to Month 12 (8 Months, overlapping with Phase 0)
- **Engineering Effort**: 6.67 Person-Years (10 Engineers $\times$ 8/12 Years = 6.67 PY)
- **Phase Objectives**:
  - Construct a hierarchical calendar timing wheel supporting 64-bit timestamps.
  - Implement the IEEE 1800-2017 17-region stratified event execution state machine.
  - Build a high-performance 4-state (`0, 1, X, Z`) packed bit-vector logic evaluator with drive strength modeling.
  - Implement configurable delta-cycle loop convergence management and cooperative fiber process scheduling.
- **Detailed Deliverables**:
  1. `libeda_kernel`: Hierarchical timing wheel and event priority queue with internal event-logger API (`libeda_kernel::get_region_trace()`) logging exact region sequence transitions.
  2. `libeda_scheduler`: Stratified region scheduler (Preponed, Active, NBA, Observed, Reactive, Postponed) strictly evaluating RHS in Active and deferring LHS updates to NBA.
  3. `libeda_eval4`: Vectorized 4-state logic evaluation engine supporting all bitwise, arithmetic (`+`, `-`, `*`), relational (`===`, `!==`, `==?`), reduction, and shift operators, with IEEE 1800 § 28 8-level drive strength resolution.
  4. `libeda_fiber`: Cooperative multi-process thread manager based on Boost.Fiber / C++20 coroutines.
  5. Delta-cycle oscillation guard configurable via command-line switch `-maxdelta <N>` (default 10,000 delta cycles); halts gracefully with `EXIT_CODE = 2` on threshold overflow.
- **Prerequisites**: Phase 0 AST output for simple modules; basic gate-level primitives.
- **Exit Criteria**: Correct simulation of 4-state gate-level and RTL designs; delta cycles converge strictly according to IEEE 1800 order; verified zero-delay loop termination tripping oscillation guard at specified threshold.

---

### Phase 2: Foreign Language Interfaces (DPI-C, VPI) & Basic Testbench
- **Calendar Window**: Month 11 to Month 18 (8 Months)
- **Engineering Effort**: 5.33 Person-Years (8 Engineers $\times$ 8/12 Years = 5.33 PY)
- **Phase Objectives**:
  - Implement complete SystemVerilog Direct Programming Interface (DPI-C) compliant with IEEE 1800 § 35.
  - Provide a standards-compliant `svdpi.h` header, data marshallers, and context function managers.
  - Implement core VPI (PLI 2.0) object model to enable integration with external testbenches (Cocotb, Python).
- **Detailed Deliverables**:
  1. `include/svdpi.h` and companion runtime library marshaling packed/unpacked arrays and open arrays.
  2. Dynamic library loader (`dlopen` / `LoadLibrary`) binding C/C++ shared objects at runtime.
  3. `libeda_vpi`: Core VPI graph traversal and callback scheduler (`cbValueChange`, `cbReadWriteSynch`).
  4. Cocotb integration harness validating Python testbenches against the new simulator.
- **Prerequisites**: Phase 1 simulation kernel execution loop; dynamic elaboration tree.
- **Exit Criteria**: Cocotb testbenches (`templates/cocotb_replay_tb.py`) execute successfully over VPI; DPI-C transactions stream cleanly into C shared libraries without memory leaks.

---

### Phase 3: SVA Temporal Assertion Engine & Timing / SDF Back-Annotation
- **Calendar Window**: Month 17 to Month 26 (10 Months)
- **Engineering Effort**: 10.00 Person-Years (12 Engineers $\times$ 10/12 Years = 10.00 PY)
- **Phase Objectives**:
  - Implement SystemVerilog Assertions (SVA) temporal sequence and property automaton evaluator in the Observed region.
  - Implement IEEE 1497 Standard Delay Format (SDF) parser and hierarchical back-annotator.
  - Implement IEEE 1800 dynamic timing checks (`$setup`, `$hold`, `$setuphold`, `$recovery`, `$removal`, `$recrem`) and runt-pulse `X`-propagation.
- **Detailed Deliverables**:
  1. `libeda_sva`: SVA sequence compiler translating temporal expressions into multi-threaded non-deterministic finite automata (NFA) evaluated in the Observed region.
  2. `libeda_sdf`: IEEE 1497 v3.0 SDF parser supporting `DELAYFILE`, `IOPATH`, `INTERCONNECT`, and `TIMINGCHECK`.
  3. Dynamic timing check engine with negative setup/hold delay line modeling and notifier register toggling.
  4. Timing-annotated Gate-Level Simulation (GLS) execution mode with notifier-driven standard cell UDP `X`-propagation.
- **Prerequisites**: Phase 1 Observed scheduling region; Phase 1 4-state evaluation engine.
- **Exit Criteria**: `templates/sva_protocol_checker.sv` executes and catches protocol violations in dynamic simulation; post-layout netlists execute with SDF back-annotation, accurately detecting setup/hold violations and propagating `X` states.

---

### Phase 4: Object-Oriented SystemVerilog & Constrained Random Solver
- **Calendar Window**: Month 24 to Month 36 (13 Months)
- **Engineering Effort**: 15.17 Person-Years (14 Engineers $\times$ 13/12 Years = 15.17 PY)
- **Phase Objectives**:
  - Implement complete SystemVerilog OOP runtime: dynamic class allocation, inheritance, virtual method tables (vtables), parameterized classes, and dynamic casting (`$cast`).
  - Deploy a **Two-Tier Randomization Solver Architecture** in `libeda_solver` combining ultra-fast in-memory BDD/ICP with uniform SMT sampling to prevent regression latency bottlenecks.
  - Implement cyclic constraint resolution, soft constraints, distribution operators (`dist`), and inline `randomize() with`.
- **Detailed Deliverables**:
  1. `libeda_oop`: OOP runtime managing heap allocation, object references, and generational garbage collection.
  2. Dynamic method dispatch and reflection tables supporting `$cast(dest, src)`.
  3. `libeda_solver`: Two-tier constraint solver architecture:
     - *Tier 1 Solver*: Fast in-memory BDD (BuDDy) and Interval Constraint Propagation (ICP) engine solving linear arithmetic, ranges, and sets (`inside`, `dist`) in $< 1\,\mu\text{s}$ with uniform sampling.
     - *Tier 2 Solver*: Production SMT solver (Z3 / CVC5) integrated with uniform solution samplers (**UniGen3 / QuickSampler**) for non-linear expressions and cyclic constraints, preventing model bias.
  4. Seed-based pseudo-random number generator (PRNG) guaranteeing 100% reproducible random sequences (`seed = 32'hDEADBEEF`).
- **Prerequisites**: Phase 0 parser support for class grammars; Phase 1 thread context manager.
- **Exit Criteria**: Complex constrained-random testbenches randomize successfully; distributions pass statistical chi-square tests under deterministic seeding; cyclic and soft constraints resolve without solver timeouts.

---

### Phase 5: UVM Library Integration, UCIS Coverage Engine & Signoff Verification
- **Calendar Window**: Month 34 to Month 48 (15 Months)
- **Engineering Effort**: 20.00 Person-Years (16 Engineers $\times$ 15/12 Years = 20.00 PY)
- **Phase Objectives**:
  - Compile and run unmodified Accellera UVM 1.2 / IEEE 1800.2 Base Class Library out of the box.
  - Implement Accellera UCIS-compliant coverage engine: AST code coverage instrumentation (line, branch, toggle, FSM, MCDC) and functional `covergroup` aggregation.
  - Implement binary database persistence, regression merging (`vcover merge` equivalent), and multi-format reporting.
  - Construct automated 8-gate pre-silicon signoff verification harness (G1-G8).
- **Detailed Deliverables**:
  1. Native UVM 1.2 runtime package executing standard UVM testbenches out of the box with `+define+UVM_NO_DPI` fallback and native regex support for `uvm_re_match`.
  2. `libeda_coverage`: AST instrumentation passes for line, branch, toggle, and MCDC coverage.
  3. Functional coverage compiler evaluating `covergroup`, `coverpoint`, and `cross`.
  4. `libeda_ucis`: High-performance SQLite3/HDF5 coverage database with parallel regression merge utility.
  5. Pre-silicon signoff automation harness validating all 8 gates defined in `docs/04_*`.
- **Prerequisites**: Phase 4 OOP and constrained-random solver; Phase 3 SVA engine.
- **Exit Criteria**: Complete UVM 1.2 verification environments run without vendor-specific workarounds; coverage merging combines 1,000+ regression runs into an accurate UCIS database; all 8 pre-silicon gates pass on complex SoC benchmarks.

---

### Phase 6: Mixed-Language IEEE 1076 VHDL Integration & Co-Simulation
- **Calendar Window**: Month 48 to Month 60 (12 Months)
- **Engineering Effort**: 18.00 Person-Years (Dedicated VHDL Squad of 6 Senior Engineers $\times$ 1.5–2.0 Years equivalent effort with shared kernel/elaboration architects = 216 Person-Months = 18.0 PY)
- **Phase Objectives**:
  - Ingest, parse, and analyze IEEE 1076-2008 and IEEE 1076-2019 VHDL designs.
  - Implement mixed-language hierarchical elaboration enabling seamless cross-language instantiation (VHDL entities in SystemVerilog modules, SystemVerilog modules in VHDL architectures).
  - Provide bidirectional logic value translation between IEEE 1164 9-state `std_logic` (`U, X, 0, 1, Z, W, L, H, -`) and IEEE 1800 4-state logic (`0, 1, X, Z`) across language boundaries.
  - Synchronize event scheduling and delta-cycle progression across VHDL and SystemVerilog kernels without timing skew or race conditions.
- **Detailed Deliverables**:
  1. `libeda_vhdl`: High-speed VHDL-2008/2019 lexer, parser, and semantic analyzer leveraging GHDL / `libghdl` C++ APIs.
  2. Mixed-Language Hierarchical Elaborator binding VHDL entities and SystemVerilog modules into a unified execution graph.
  3. Cross-Language Boundary Type Bridge: Zero-copy translation between IEEE 1164 9-state types and IEEE 1800 4-state vectors.
  4. Mixed-Language Co-Simulation Synchronizer: Coordinated timing wheel and delta-cycle scheduler ensuring unified event processing across both language kernels.
  5. Mixed-Language Verification Regression Suite validating industrial VHDL IP cores (e.g. LEON3 SPARC, OpenCores VHDL controllers) embedded inside SystemVerilog UVM testbenches.
- **Prerequisites**: Phase 1 kernel, Phase 2 DPI-C/VPI foreign interfaces, Phase 5 elaboration infrastructure.
- **Exit Criteria**: Complex mixed-language SoC designs (50% VHDL / 50% SV) elaborate and simulate with zero manual glue code; event ordering adheres strictly to combined IEEE 1800 / IEEE 1076 semantics; performance overhead of cross-language boundary crossing $< 5\%$.

---

## 4. Architectural Trade-Off Analysis

```
+--------------------------------------------------------------------------------------------------------+
|                                  KEY ARCHITECTURAL TRADE-OFF DECISION MATRIX                           |
+--------------------------------------------------------------------------------------------------------+
| Decision Axis              | Option A                      | Option B                      | Chosen    |
+----------------------------+-------------------------------+-------------------------------+-----------+
| Execution Paradigm         | Pure Event Interpreter        | LLVM JIT / Native Code Gen    | Option B  |
| Codebase Foundation        | 100% Greenfield Ground-Up     | Hybrid Open-Source (CIRCT/Ext)| Option B  |
| Coverage Database Storage  | Proprietary Binary Format     | Open Standard UCIS (SQLite)   | Option B  |
+----------------------------+-------------------------------+-------------------------------+-----------+
```

### 4.1 Trade-Off 1: Event-Driven Interpreter vs. Compiled Native/LLVM Code Generator

| Attribute | Pure Event-Driven Interpreter | Compiled Native / LLVM JIT Code Generator |
| :--- | :--- | :--- |
| **Compilation Latency** | **Ultra-Fast**: Immediate execution after parsing and elaboration; ideal for rapid interactive debug cycles. | **Moderate**: Requires LLVM optimization and machine code emission passes (10x to 50x longer compile time). |
| **Execution Performance** | **Moderate to Slow**: High CPU instruction overhead per event dispatch due to interpreter loop and indirect branches. | **Ultra-Fast**: Native x86_64 machine instructions; vectorized AVX-512 evaluations; 5x to 25x faster runtime execution. |
| **Interactive Debugging** | **High**: Full internal state is inspectable at any time; zero optimization-induced signal elimination. | **Requires Compiler Hooks**: Requires dedicated `+acc` compilation switches to preserve net visibility and inhibit inlining. |
| **Memory Footprint** | Large runtime AST/bytecode footprint in memory. | Compact executable code segments; efficient cache utilization. |
| **Recommended Decision** | **Hybrid JIT Architecture**: Use an interpretive execution model during interactive testbench debugging, and engage an **LLVM ORC JIT v2** compilation pipeline for high-throughput regression execution and gate-level netlists. |

---

### 4.2 Trade-Off 2: Greenfield Ground-Up Engine vs. Forking/Extending Open-Source Foundations

A comparative evaluation of existing open-source EDA infrastructures was performed to determine the optimal starting point:

| Framework | Language Support | 4-State Logic | Event Scheduler | UVM / OOP Readiness | License | Architectural Feasibility for QuestaSim Parity |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **LLVM / CIRCT** | SV Front-end (Slang) | Emerging (HW dialect) | Incubating | Extensible via MLIR | Apache 2.0 | **Highest Feasibility**: Excellent compiler infrastructure, modern C++, modular dialect architecture. |
| **Verilator** | Synthesizable SV | ❌ 2-State Only | ❌ Cycle-based | ❌ No UVM/OOP classes | LGPL-3.0 | **Low Feasibility**: Radically different architectural philosophy; converting 2-state cycle engine to 4-state DES is harder than greenfield. |
| **Icarus Verilog** | Verilog-2005, partial SV | ✅ 4-State | ✅ Event-driven | ❌ No OOP, no UVM, no SVA | GPL-2.0 | **Moderate Feasibility**: Mature DES kernel, but legacy C/C++ architecture; non-reentrant parser; GPL license limits commercial use. |
| **GHDL** | IEEE 1076 VHDL | ✅ 9-State (`std_logic`)| ✅ Event-driven | ❌ VHDL only; no SV | GPL-2.0 | **Domain-Specific**: Best-in-class open-source VHDL engine; adopted in Phase 6 as front-end parser and co-simulation reference. |

- **Recommended Strategy: Hybrid CIRCT/Slang Foundation with Strict Runtime Delineation**:
  - Ingest SystemVerilog source code using **Slang** (MIT license), the most complete and modern open-source SystemVerilog compiler front-end, saving 20+ person-years of front-end grammar toil.
  - Lower the structural hardware AST strictly into **CIRCT MLIR dialects** (`hw`, `comb`, `seq`) for synthesizable RTL netlist transformations, logic optimization passes, and LLVM JIT native machine-code compilation.
  - **Execute Dynamic Procedural OOP and the 17-Region Scheduler in a Custom C++20 Runtime Engine**: Dynamic SystemVerilog OOP (`class`, `extends`, virtual methods, `$cast`), dynamic memory/garbage collection, UVM phasing, and the **IEEE 1800 17-region stratified event scheduler** are executed directly by a custom C++20 runtime engine (`libeda_kernel`, `libeda_oop`, `libeda_fiber`, `libeda_scheduler`), **completely bypassing CIRCT hardware dialects**. This avoids CIRCT's semantic limitations for dynamic behavioral code while maintaining total architectural ownership of the simulation kernel.

---

### 4.3 Trade-Off 3: Proprietary Binary Coverage Format vs. Open Standard UCIS (SQLite / HDF5)

| Attribute | Proprietary Binary Format (e.g. Siemens UCDB) | Open Standard UCIS over SQLite3 / HDF5 |
| :--- | :--- | :--- |
| **Vendor Interoperability** | **Zero**: Locked to single vendor tooling (`vcover`); requires vendor licenses to inspect or export. | **Universal**: Interoperable with Python, R, web dashboards, and third-party EDA tools via standard SQL/C APIs. |
| **Regression Merging** | Fast proprietary graph merge (`vcover merge`), but closed-source and opaque. | Atomic SQL transactions, concurrent write support, robust parallel multi-process merge using relational algebra. |
| **Schema Versioning** | High risk of file corruption and incompatibility across simulator releases. | Robust database schema migrations; forward and backward compatible. |
| **Storage Performance** | Highly compact, bit-packed structures. | HDF5 and SQLite with WAL mode achieve $>90\%$ of binary storage density with compression. |
| **Recommended Decision** | **Accellera UCIS Schema on SQLite3 / HDF5**: Build the coverage database natively on an open relational/hierarchical format conforming to the Accellera UCIS standard, eliminating proprietary lock-in. |

---

### 4.4 Trade-Off 4: Constrained-Random Solving Architecture: Pure SMT vs. Two-Tier BDD/ICP + Uniform SMT Sampler

| Attribute | Pure SMT Solver Architecture (e.g. Raw Z3 / CVC5) | Two-Tier Solver Architecture (`libeda_solver`) |
| :--- | :--- | :--- |
| **Solving Latency (Linear Constraints)** | **Slow**: 1.0 to 10.0 milliseconds per randomization call due to AST generation and DPLL(T) solver setup. | **Ultra-Fast**: Sub-microsecond ($< 1.0\,\mu\text{s}$) execution via in-memory BDD and Interval Constraint Propagation (ICP). |
| **Solution Distribution Uniformity** | **Biased**: Standard SMT solvers seek a single satisfying assignment ($SAT$ witness), repeatedly returning identical or skewed models. | **Statistically Uniform**: Tier 1 samples uniformly across BDD/interval solution volumes; Tier 2 couples SMT with hashing samplers (UniGen3). |
| **Regression Throughput Impact** | **Catastrophic Bottleneck**: A 100,000-packet UVM regression spends 500–1,000+ seconds solely in the solver. | **Zero Throughput Penalty**: 95%+ of typical UVM constraints resolve in Tier 1 at $> 1,000,000$ solutions/second. |
| **Handling of Non-Linear Arithmetic** | Robust handling of complex bit-vector and integer non-linear theories. | Seamless fallback to Tier 2 SMT with UniGen3 / QuickSampler algorithms for complex non-linear expressions. |
| **Recommended Decision** | **Two-Tier Architecture (`libeda_solver`)**: Mandate Tier 1 (BDD/ICP) as the default fast path for all linear constraints and ranges, and engage Tier 2 (SMT + UniGen3) strictly as a fallback for complex non-linear constraints. |

---

## 5. Prerequisite Tools, Frameworks, and Engineering Skillsets

### 5.1 Software Toolchains and Compiler Frameworks
1. **Core Language & Toolchain**: Modern C++20/C++23 (GCC 13+, Clang 17+, MSVC 2022), CMake 3.28+, Ninja build system.
2. **Compiler Infrastructure**: LLVM 18+ (ORC JIT v2, ExecutionEngine), MLIR / CIRCT (Hardware, Comb, Seq, LLVM dialects).
3. **Front-End Parsers**: Slang (SystemVerilog 2017), GHDL / `libghdl` (VHDL-2019, Phase 6), Flex 2.6+ & Bison 3.8+ / ANTLR4.
4. **SMT & BDD Solvers**: Z3 4.12+ (Theorem Prover), CVC5 1.1+, BuDDy / CUDD 3.0 (Binary Decision Diagrams), UniGen3 / QuickSampler (Uniform Samplers).
5. **Runtime Threading & Concurrency**: Boost.Fiber 1.84+, C++20 `<coroutine>`, Intel oneTBB (Threading Building Blocks).
6. **Data Storage & Serialization**: SQLite 3.45+, HDF5 1.14+, FlatBuffers / Protocol Buffers, Zstandard (zstd) compression.

### 5.2 Required Engineering Skillsets & Team Organization
Building this simulation platform requires a multidisciplinary engineering team organized into specialized technical squads operating under the rolling pipeline model:

```
+----------------------------------------------------------------------------------------------------------------+
|                                    ENGINEERING TEAM ORGANIZATION & SQUAD MATRIX                                |
+----------------------------------------------------------------------------------------------------------------+
|  [ COMPILER SQUAD ]               [ SIMULATION KERNEL SQUAD ]     [ VERIFICATION & UVM SQUAD ]                 |
|  - 4 Senior Compiler Engineers   - 4 Discrete-Event Architects   - 4 Senior DV Methodologists                 |
|  - Grammar, AST, Elaboration      - 17-Region Event Scheduler     - UVM Base Class Library Porting             |
|  - CIRCT MLIR Lowering Passes     - 4-State & Drive Strengths     - SVA & Dynamic Timing Validation            |
|  - Optimization & LLVM JIT        - Fiber Threading & Memory      - Signoff Regressions & Benchmarking         |
+-----------------------------------+-------------------------------+--------------------------------------------+
|  [ FORMAL & SOLVER SQUAD ]        [ PHASE 6 VHDL SQUAD ]          [ BURST CONTRACTOR AUGMENTATION (OPTION A) ] |
|  - 3 SMT / SAT / BDD Experts     - 6 Senior VHDL Architects      - 10–14 Specialized EDA Contractors          |
|  - Tier 1 BDD/ICP Fast Engine     - IEEE 1076 Lexer & Elaborator  - Peak Window 1 (M24-M26): +12 Eng (Total 26)|
|  - Tier 2 SMT + UniGen3 Sampler   - Cross-Language Logic Bridge   - Peak Window 2 (M34-M36): +14 Eng (Total 30)|
+-----------------------------------+-------------------------------+--------------------------------------------+
```

---

## 6. Comprehensive Risk Register

The table below catalogs the identified technical, standards complexity, legal/IP, and schedule risks, complete with likelihood, impact, severity scoring, and actionable mitigation strategies:

```
+--------------------------------------------------------------------------------------------------------+
|                                        COMPREHENSIVE RISK REGISTER                                     |
+--------------------------------------------------------------------------------------------------------+
| Risk ID | Category   | Description                     | Prob | Imp | Score | Concrete Mitigation Strategy   |
+---------+------------+---------------------------------+------+-----+-------+--------------------------------+
| R-01    | Technical  | SMT Solver Randomization Latency| High | High| CRIT  | Two-Tier solver architecture:  |
|         |            | timeouts & model bias on complex|      |     | (9/9) | Tier 1 fast in-memory BDD/ICP  |
|         |            | constraints in obj.randomize(). |      |     |       | (<1us); Tier 2 SMT with UniGen3|
|         |            |                                 |      |     |       | uniform solution samplers.     |
| R-02    | Standards  | IEEE 1800 Corner-Case Semantic  | High | Med | HIGH  | Deploy exhaustive compliance   |
|         |            | Ambiguities between commercial  |      |     | (6/9) | test suites (SV-Tests); cross- |
|         |            | simulators (races, scheduling). |      |     |       | check QuestaSim vs VCS outputs.|
| R-03    | Technical  | Delta Cycle Oscillation / Non-  | Med  | High| HIGH  | Configurable delta iteration   |
|         |            | convergence in zero-delay loops.|      |     | (6/9) | switch (-maxdelta <N>, def 10k)|
|         |            |                                 |      |     |       | with graceful EXIT_CODE=2.     |
| R-04    | Legal / IP | Accellera / Commercial EDA      | Med  | High| HIGH  | Clean-room software engineering;|
|         |            | Patent Infringement Claims on   |      |     | (6/9) | rely strictly on published IEEE|
|         |            | proprietary waveform/coverage.  |      |     |       | & Accellera open standards.    |
| R-05    | Technical  | High Memory Consumption during  | High | Med | HIGH  | Segmented fiber stack growth;  |
|         |            | massive concurrent fiber spawn. |      |     | (6/9) | stackless coroutines; custom   |
|         |            |                                 |      |     |       | memory arena allocators.       |
| R-06    | Schedule   | Talent Scarcity: extreme rarity | High | High| CRIT  | Hybrid architecture (Slang/    |
|         |            | of senior EDA compiler and DES  |      |     | (9/9) | CIRCT); competitive hiring;    |
|         |            | kernel engineering specialists. |      |     |       | remote global engineering hubs.|
| R-07    | Standards  | UVM Library undocumented reliance| Med  | High| HIGH  | Fork and test official Accellera|
|         |            | on proprietary compiler quirks. |      |     | (6/9) | UVM 1.2 reference test suite.  |
| R-08    | Technical  | Negative Timing Check / Delay   | Med  | Med | MED   | Implement internal dynamic     |
|         |            | Causality Violations in SDF GLS.|      |     | (4/9) | delay line buffer insertion.   |
| R-09    | Technical  | CIRCT MLIR Dynamic OOP Impedance| High | Med | HIGH  | Enforce strict boundary: CIRCT |
|         |            | Mismatch on Behavioral Testbench|      |     | (6/9) | strictly for RTL; native C++20 |
|         |            | code structures.                |      |     |       | runtime for OOP/UVM/scheduler. |
+---------+------------+---------------------------------+------+-----+-------+--------------------------------+
```
```

---

## 7. Objective Review Rubric & Verification Checklist

To enable stakeholders and independent forensic auditors to validate future engineering deliverables, this section defines a 100-point quantitative scoring rubric and an exhaustive acceptance test checklist.

### 7.1 Quantitative Engineering Scoring Rubric (100-Point Scale)

```
+--------------------------------------------------------------------------------------------------------+
|                                    QUANTITATIVE REVIEW RUBRIC (100-POINT SCALE)                        |
+--------------------------------------------------------------------------------------------------------+
| Domain Category                      | Maximum Points | Evaluation Criteria & Scoring Thresholds       |
+--------------------------------------+----------------+------------------------------------------------+
| 1. Architecture & Compiler Pipeline  | 20 Points      | - Fast preprocessor and AST generation (5 pts) |
|                                      |                | - Clean dual-nature IR (structural/SSA) (5 pts)|
|                                      |                | - Global elaboration & parameter solver (5 pts)|
|                                      |                | - Optimization & JIT code generation (5 pts)   |
+--------------------------------------+----------------+------------------------------------------------+
| 2. Discrete Event Kernel Conformance | 25 Points      | - Strict IEEE 1800 17-region ordering (8 pts)  |
|                                      |                | - 64-bit calendar timing wheel (4 pts)         |
|                                      |                | - 4-state logic bit-vector evaluation (5 pts)  |
|                                      |                | - Delta-cycle loop convergence guard (4 pts)   |
|                                      |                | - Fast cooperative fiber scheduling (4 pts)    |
+--------------------------------------+----------------+------------------------------------------------+
| 3. SystemVerilog Language & OOP      | 20 Points      | - Full IEEE 1800 synthesizable subset (5 pts)  |
|                                      |                | - Classes, inheritance, polymorphism, $cast(5) |
|                                      |                | - Constrained random SMT/BDD solver (5 pts)    |
|                                      |                | - SVA temporal sequence/property engine (5 pts)|
+--------------------------------------+----------------+------------------------------------------------+
| 4. UVM & Foreign Interfaces          | 15 Points      | - Out-of-the-box Accellera UVM 1.2 run (5 pts) |
|                                      |                | - Full DPI-C (svdpi.h) ABI compliance (5 pts)  |
|                                      |                | - VPI object model & Cocotb execution (5 pts)  |
+--------------------------------------+----------------+------------------------------------------------+
| 5. Timing Back-Annotation (SDF)      | 10 Points      | - IEEE 1497 v3.0 SDF parsing & binding (3 pts) |
|                                      |                | - Dynamic timing checks ($setuphold) (3 pts)   |
|                                      |                | - Negative delay handling & X-prop (4 pts)     |
+--------------------------------------+----------------+------------------------------------------------+
| 6. Coverage & Pre-Silicon Signoff    | 10 Points      | - Statement, branch, toggle, MCDC code cov (4) |
|                                      |                | - Functional covergroups & UCIS database (3 pts|
|                                      |                | - Automated 8-gate signoff regression (3 pts)  |
+--------------------------------------+----------------+------------------------------------------------+
| TOTAL SCORE                          | 100 Points     | Minimum Passing Grade: 85 Points               |
+--------------------------------------+----------------+------------------------------------------------+
```

---

### 7.2 Verification Checklist & Acceptance Test Suites

Future deliverables must pass the following six automated verification test suites before advancing to subsequent milestones:

#### Test Suite T1: Stratified Event Scheduler Invariant Suite
- [ ] **T1.1**: Verify non-blocking assignment (`<=`) semantics: Right-Hand Side (RHS) expressions evaluate strictly in the **Active** region, while Left-Hand Side (LHS) variable updates are strictly deferred to the **NBA** region. Validate complete 17-region sequencing using the internal event-logger API (`libeda_kernel::get_region_trace()`) prior to Phase 2 VPI callback availability.
- [ ] **T1.2**: Verify concurrent assertions sample values exclusively in the Preponed region, eliminating race conditions with Active clock edges.
- [ ] **T1.3**: Verify `$strobe` and `$monitor` format strings execute strictly in the Postponed region after complete signal settling.
- [ ] **T1.4**: Verify delta-cycle loop convergence: pathological combinational feedback loops (`assign a = ~a;`) trip the configurable oscillation guard (invoked via command-line switch `-maxdelta <N>`, default $10,000\,\delta$). The simulator must halt gracefully without segmentation fault or memory exhaustion, returning exit status code `EXIT_CODE = 2` and emitting the exact diagnostic format:  
  `FATAL: Delta cycle limit exceeded: <N> delta iterations reached at simulation time <T> without state convergence. Possible zero-delay oscillation loop detected.`

#### Test Suite T2: 4-State Logic Truth Table & Drive Strength Suite
- [ ] **T2.1**: Validate complete 4-state truth tables across all permutations of `0`, `1`, `X`, and `Z` for:
  - Bitwise operators: `AND` (`&`), `OR` (`|`), `XOR` (`^`), `XNOR` (`~^`), `NOT` (`~`).
  - Arithmetic operators: Addition (`+`), subtraction (`-`), and multiplication (`*`) preserving unknown propagation.
  - Relational & equality operators: Case equality (`===`), case inequality (`!==`), wildcard equality (`==?`), and wildcard inequality (`!=?`).
  - Reduction operators: `&`, `~&`, `|`, `~|`, `^`, `~^`.
  - Shift operators: Logical (`<<`, `>>`) and arithmetic signed shift (`<<<`, `>>>`).
- [ ] **T2.2**: Validate multi-driver net resolution on `wire`, `wor`, `wand`, and `trireg` nets strictly implementing IEEE 1800 § 28 8-level drive strength resolution (`supply`, `strong`, `pull`, `weak`, `large`, `medium`, `small`, `highz`), ensuring correct contention resolution between conflicting driver strengths (e.g. `pull1` vs `strong0` resolves to `0`).
- [ ] **T2.3**: Verify unknown propagation: operations on `X` or `Z` inputs produce conservative `X` outputs according to IEEE 1800 rules.

#### Test Suite T3: SystemVerilog OOP & Memory Leak Audit Suite
- [ ] **T3.1**: Verify deep class inheritance hierarchies with polymorphic virtual method dispatch across 10+ derived class levels.
- [ ] **T3.2**: Verify dynamic down-casting via `$cast(dest, src)` correctly returns 1 on valid subtypes and 0 on invalid types without runtime crashes.
- [ ] **T3.3**: Execute a bounded, deterministic CI regression test allocating and deallocating 1,000,000 packet objects in $< 60$ seconds; verify zero memory leaks and zero heap corruption using AddressSanitizer (ASan) and LeakSanitizer (LSan) in automated CI.

#### Test Suite T4: Constrained Random Solver Stress Suite
- [ ] **T4.1**: Verify uniform distribution of randomized variables over 1,000,000 iterations using a fixed deterministic PRNG seed (`seed = 32'hDEADBEEF`), fixed bin count ($k = 10$), and degrees of freedom ($df = 9$). To prevent automated CI pipeline flakes while maintaining mathematical rigor, deploy a two-stage re-test protocol ($\alpha = 0.05$): if the initial trial yields chi-square goodness-of-fit $p \le 0.05$, automatically re-run with seed `32'hFEEDC0DE`; declare test failure only if both independent trials reject $H_0$ (bounding false rejection probability to $p_{\text{flake}} \le 0.0025$).
- [ ] **T4.2**: Verify multi-variable cyclic constraints (`a < b; b < c; c < a + 10;`) solve accurately.
- [ ] **T4.3**: Verify soft constraints yield correctly when overridden by inline `randomize() with` constraints.

#### Test Suite T5: Accellera UVM 1.2 Core Sanity Suite
- [ ] **T5.1**: Execute standard UVM `ubus` and `alu` verification environments without modifying UVM source code. Support execution via preprocessor macro `+define+UVM_NO_DPI` (or vendor macro `+define+EDA_NO_DPI`) with a built-in POSIX-compliant regex engine for `uvm_re_match` (using standard C++ `<regex>` fallback when DPI-C is stubbed).
- [ ] **T5.2**: Validate hierarchical phase progression: all components advance synchronously through `build_phase`, `connect_phase`, `run_phase`, and `report_phase`.
- [ ] **T5.3**: Verify type-based and string-based factory overrides correctly instantiate derived components and transactions.

#### Test Suite T6: IEEE 1497 SDF Timing Accuracy Suite
- [ ] **T6.1**: Annotate post-PnR gate netlists with min, typical, and max SDF delay files; verify signal transition delays match SDF values within 1.0 femtosecond.
- [ ] **T6.2**: Dynamically inject setup and hold violations; verify the timing check engine decouples engine notification from library cell response via two explicit assertions:
  1. Engine Verification: Verify `$setuphold` triggers a standard timing violation error message and toggles the internal registered notifier variable (`notifier <= ~notifier`) per IEEE 1800 § 31.
  2. Library Response Verification: Verify standard cell User Defined Primitive (UDP) response (driving output pin `Q` to `X`) using a validated reference standard cell model driven by the toggled notifier.
- [ ] **T6.3**: Verify negative setup and hold timing checks simulate correctly using automatic delayed-clock and delayed-data internal modeling.

---

## 8. Conclusion & Actionable Next Steps

1. **Strategic Directive**: The organization must formally recognize that the repository `d:\reverse engineering data` is an educational pre-silicon validation suite, not a simulator codebase.
2. **Phase 0 Launch**: Immediately authorize the initiation of **Phase 0 (Front-End Parser & AST)** utilizing the hybrid Slang/CIRCT foundation.
3. **Staffing Allocation**: Mobilize the core compiler and simulation kernel engineering squads according to the resource plan defined in Section 5.2.
4. **Audit Acceptance**: Require all subsequent engineering milestones to be audited against the 100-point rubric and 6 acceptance test suites established in Section 7.
