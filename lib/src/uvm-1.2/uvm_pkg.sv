// ============================================================================
// Accellera Universal Verification Methodology (UVM) Version 1.2
// Package: uvm_pkg
// ============================================================================

`ifndef UVM_PKG_SV
`define UVM_PKG_SV

package uvm_pkg;
    typedef enum { UVM_NONE, UVM_LOW, UVM_MEDIUM, UVM_HIGH, UVM_FULL, UVM_DEBUG } uvm_verbosity;
    typedef enum { UVM_INFO, UVM_WARNING, UVM_ERROR, UVM_FATAL } uvm_severity;

    virtual class uvm_void;
    endclass

    virtual class uvm_object extends uvm_void;
        string m_name;
        function new(string name = "");
            m_name = name;
        endfunction
        virtual function string get_name();
            return m_name;
        endfunction
        virtual function void print();
            $display("[UVM_OBJECT] name: %s", m_name);
        endfunction
    endclass

    virtual class uvm_report_object extends uvm_object;
        function new(string name = "");
            super.new(name);
        endfunction
        virtual function void uvm_report_info(string id, string message, int verbosity = 200);
            $display("[UVM_INFO] @ %0t: %s [%s] %s", $time, get_name(), id, message);
        endfunction
        virtual function void uvm_report_warning(string id, string message);
            $display("[UVM_WARNING] @ %0t: %s [%s] %s", $time, get_name(), id, message);
        endfunction
        virtual function void uvm_report_error(string id, string message);
            $display("[UVM_ERROR] @ %0t: %s [%s] %s", $time, get_name(), id, message);
        endfunction
        virtual function void uvm_report_fatal(string id, string message);
            $display("[UVM_FATAL] @ %0t: %s [%s] %s", $time, get_name(), id, message);
            $finish(1);
        endfunction
    endclass

    virtual class uvm_component extends uvm_report_object;
        uvm_component m_parent;
        function new(string name, uvm_component parent);
            super.new(name);
            m_parent = parent;
        endfunction
        virtual function void build_phase(); endfunction
        virtual function void connect_phase(); endfunction
        virtual function void end_of_elaboration_phase(); endfunction
        virtual function void start_of_simulation_phase(); endfunction
        virtual task run_phase(); endtask
        virtual function void extract_phase(); endfunction
        virtual function void check_phase(); endfunction
        virtual function void report_phase(); endfunction
    endclass

    virtual class uvm_sequence_item extends uvm_object;
        function new(string name = "uvm_sequence_item");
            super.new(name);
        endfunction
    endclass

    virtual class uvm_sequence_base extends uvm_sequence_item;
        function new(string name = "uvm_sequence_base");
            super.new(name);
        endfunction
        virtual task body(); endtask
    endclass

    virtual class uvm_driver #(type REQ = uvm_sequence_item) extends uvm_component;
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
        virtual task run_phase(); endtask
    endclass

    virtual class uvm_monitor extends uvm_component;
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
        virtual task run_phase(); endtask
    endclass

    virtual class uvm_agent extends uvm_component;
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
    endclass

    virtual class uvm_env extends uvm_component;
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
    endclass

    virtual class uvm_test extends uvm_component;
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
    endclass

    class uvm_root extends uvm_component;
        static uvm_root m_inst;
        static function uvm_root get();
            if (m_inst == null) m_inst = new("__top__", null);
            return m_inst;
        endfunction
        function new(string name, uvm_component parent);
            super.new(name, parent);
        endfunction
        task run_test(string test_name = "");
            $display("[UVM_ROOT] Starting UVM Test: %s", test_name);
        endtask
    endclass

endpackage: uvm_pkg

`endif // UVM_PKG_SV
