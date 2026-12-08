# ==============================================================================
# Script: extract_questasim_data.tcl
# Purpose: Automates waveform dumping (VCD) and switching activity (SAIF)
#          generation directly in QuestaSim / ModelSim.
# Usage:
#   vsim -c -do "do scripts/extract_questasim_data.tcl top_tb /top_tb/dut"
# ==============================================================================

if { $argc < 2 } {
    puts "Error: Missing arguments."
    puts "Usage: do extract_questasim_data.tcl <top_module> <dut_path>"
    puts "Example: do extract_questasim_data.tcl top_tb /top_tb/dut"
    exit
}

set TOP_MODULE [lindex $argv 0]
set DUT_PATH   [lindex $argv 1]

puts "=========================================================="
puts " QuestaSim Data Extraction Automation"
puts " Top Module: $TOP_MODULE"
puts " DUT Path:   $DUT_PATH"
puts "=========================================================="

# 1. Load the design if not already elaborated
if {[string equal [sim_name] ""]} {
    vsim -coverage -voptargs="+acc" $TOP_MODULE
}

# 2. Configure VCD Waveform Dumping
puts "\[INFO\] Initializing VCD Waveform Capture..."
vcd file simulation_trace.vcd
vcd add -r $DUT_PATH/*

# 3. Configure Power & Switching Activity Capture (SAIF)
puts "\[INFO\] Initializing SAIF Switching Activity Monitoring..."
power add -r $DUT_PATH/*

# 4. Run Simulation
puts "\[INFO\] Running simulation..."
run -all

# 5. Flush and Export SAIF Report
puts "\[INFO\] Exporting SAIF report..."
power report -all -bsaif switching_activity.saif

# 6. Save Coverage Database
puts "\[INFO\] Saving UCDB coverage..."
coverage save -onexit simulation_coverage.ucdb

# 7. Finalize and Flush VCD
vcd flush
puts "\[SUCCESS\] VCD, SAIF, and UCDB extraction complete."
quit -f

