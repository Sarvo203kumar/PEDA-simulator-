//! Unit tests for Pure Rust IEEE 1076 VHDL Lexer, Parser & Mixed Elaboration
//! Part of Phase 6: Mixed-Language IEEE 1076 VHDL Integration & Co-Simulation

use frontend::vhdl_ast::*;
use frontend::vhdl_parser::VhdlParser;
use frontend::mixed_elaboration::{MixedElaborator, LanguageKind};
use frontend::parser::{ElaboratedDesign, HdlPort, PortDirection};
use std::collections::HashMap;

#[test]
fn test_parse_vhdl_entity_with_generics_and_ports() {
    let vhdl_src = r#"
        -- 4-tap FIR filter entity definition
        entity dsp_fir_filter is
            generic (
                DATA_WIDTH : integer := 16;
                COEFF_WIDTH : integer := 16;
                TAPS : integer := 4
            );
            port (
                clk : in std_logic;
                rst_n : in std_logic;
                data_in : in std_logic_vector(15 downto 0);
                valid_in : in std_logic;
                data_out : out std_logic_vector(31 downto 0);
                valid_out : out std_logic
            );
        end entity dsp_fir_filter;
    "#;

    let unit = VhdlParser::parse(vhdl_src).expect("Failed to parse VHDL source");
    assert_eq!(unit.entities.len(), 1);

    let entity = &unit.entities[0];
    assert_eq!(entity.name, "dsp_fir_filter");
    assert_eq!(entity.generics.len(), 3);
    assert_eq!(entity.generics[0].name, "DATA_WIDTH");
    assert_eq!(entity.generics[0].default_val, Some(16));
    assert_eq!(entity.generics[1].name, "COEFF_WIDTH");
    assert_eq!(entity.generics[1].default_val, Some(16));
    assert_eq!(entity.generics[2].name, "TAPS");
    assert_eq!(entity.generics[2].default_val, Some(4));

    assert_eq!(entity.ports.len(), 6);
    assert_eq!(entity.ports[0].name, "clk");
    assert_eq!(entity.ports[0].direction, VhdlPortDirection::In);
    assert_eq!(entity.ports[0].width, 1);

    assert_eq!(entity.ports[1].name, "rst_n");
    assert_eq!(entity.ports[1].direction, VhdlPortDirection::In);

    assert_eq!(entity.ports[2].name, "data_in");
    assert_eq!(entity.ports[2].direction, VhdlPortDirection::In);
    assert_eq!(entity.ports[2].width, 16);

    assert_eq!(entity.ports[3].name, "valid_in");
    assert_eq!(entity.ports[3].direction, VhdlPortDirection::In);
    assert_eq!(entity.ports[3].width, 1);

    assert_eq!(entity.ports[4].name, "data_out");
    assert_eq!(entity.ports[4].direction, VhdlPortDirection::Out);
    assert_eq!(entity.ports[4].width, 32);

    assert_eq!(entity.ports[5].name, "valid_out");
    assert_eq!(entity.ports[5].direction, VhdlPortDirection::Out);
    assert_eq!(entity.ports[5].width, 1);
}

#[test]
fn test_parse_vhdl_architecture_with_signals_and_processes() {
    let vhdl_src = r#"
        architecture rtl of dsp_fir_filter is
            signal reg0 : std_logic_vector(15 downto 0);
            signal reg1 : std_logic_vector(15 downto 0);
            signal accum : std_logic_vector(31 downto 0);
        begin
            process(clk, rst_n)
            begin
                if rst_n = '0' then
                    reg0 <= (others => '0');
                    reg1 <= (others => '0');
                    accum <= (others => '0');
                    valid_out <= '0';
                elsif rising_edge(clk) then
                    if valid_in = '1' then
                        reg0 <= data_in;
                        reg1 <= reg0;
                        valid_out <= '1';
                    else
                        valid_out <= '0';
                    end if;
                end if;
            end process;

            data_out <= accum;
        end architecture rtl;
    "#;

    let unit = VhdlParser::parse(vhdl_src).expect("Failed to parse VHDL architecture");
    assert_eq!(unit.architectures.len(), 1);

    let arch = &unit.architectures[0];
    assert_eq!(arch.name, "rtl");
    assert_eq!(arch.entity_name, "dsp_fir_filter");

    assert_eq!(arch.signals.len(), 3);
    assert_eq!(arch.signals[0].name, "reg0");
    assert_eq!(arch.signals[0].width, 16);
    assert_eq!(arch.signals[1].name, "reg1");
    assert_eq!(arch.signals[1].width, 16);
    assert_eq!(arch.signals[2].name, "accum");
    assert_eq!(arch.signals[2].width, 32);

    assert_eq!(arch.processes.len(), 1);
    let proc = &arch.processes[0];
    assert_eq!(proc.sensitivity_list, vec!["clk", "rst_n"]);
    assert!(!proc.statements.is_empty());

    assert_eq!(arch.concurrent_assignments.len(), 1);
    assert_eq!(arch.concurrent_assignments[0].0, "data_out");
    assert_eq!(arch.concurrent_assignments[0].1, "accum");
}

#[test]
fn test_mixed_elaboration_sv_top_vhdl_sub() {
    // 1. Construct SV Top Elaborated Design
    let mut sv_top = ElaboratedDesign::new("tb_top");
    sv_top.parameters.insert("DATA_WIDTH".to_string(), 16);
    sv_top.ports.push(HdlPort {
        name: "clk".to_string(),
        direction: PortDirection::Output,
        width: 1,
        data_type: "logic".to_string(),
    });
    sv_top.ports.push(HdlPort {
        name: "rst_n".to_string(),
        direction: PortDirection::Output,
        width: 1,
        data_type: "logic".to_string(),
    });
    sv_top.ports.push(HdlPort {
        name: "data_in".to_string(),
        direction: PortDirection::Output,
        width: 16,
        data_type: "logic [15:0]".to_string(),
    });
    sv_top.ports.push(HdlPort {
        name: "data_out".to_string(),
        direction: PortDirection::Input,
        width: 32,
        data_type: "logic [31:0]".to_string(),
    });

    // 2. Construct VHDL Submodule Entity
    let mut vhdl_sub = VhdlEntity::new("dsp_fir_filter");
    vhdl_sub.generics.push(VhdlGeneric {
        name: "DATA_WIDTH".to_string(),
        type_name: "integer".to_string(),
        default_val: Some(16),
    });
    vhdl_sub.ports.push(VhdlPort {
        name: "clk".to_string(),
        direction: VhdlPortDirection::In,
        type_name: "std_logic".to_string(),
        width: 1,
        default_val: None,
    });
    vhdl_sub.ports.push(VhdlPort {
        name: "rst_n".to_string(),
        direction: VhdlPortDirection::In,
        type_name: "std_logic".to_string(),
        width: 1,
        default_val: None,
    });
    vhdl_sub.ports.push(VhdlPort {
        name: "data_in".to_string(),
        direction: VhdlPortDirection::In,
        type_name: "std_logic_vector".to_string(),
        width: 16,
        default_val: None,
    });
    vhdl_sub.ports.push(VhdlPort {
        name: "data_out".to_string(),
        direction: VhdlPortDirection::Out,
        type_name: "std_logic_vector".to_string(),
        width: 32,
        default_val: None,
    });

    // 3. Elaborate Mixed Hierarchy
    let param_overrides = HashMap::new();
    let graph = MixedElaborator::elaborate_sv_top_with_vhdl_sub(
        &sv_top,
        &vhdl_sub,
        None,
        "u_filter",
        &param_overrides,
    ).expect("Mixed elaboration failed");

    assert_eq!(graph.top_instance, "tb_top");
    assert_eq!(graph.nodes.len(), 2);

    let sv_node = &graph.nodes[0];
    assert_eq!(sv_node.language, LanguageKind::SystemVerilog);
    assert_eq!(sv_node.instance_path, "tb_top");

    let vhdl_node = &graph.nodes[1];
    assert_eq!(vhdl_node.language, LanguageKind::Vhdl);
    assert_eq!(vhdl_node.instance_path, "tb_top.u_filter");
    assert_eq!(vhdl_node.boundary_ports.len(), 4);

    // Verify boundary port directions
    let clk_b = vhdl_node.boundary_ports.iter().find(|b| b.vhdl_port_name == "clk").unwrap();
    assert!(clk_b.is_sv_to_vhdl);
    assert_eq!(clk_b.width, 1);

    let out_b = vhdl_node.boundary_ports.iter().find(|b| b.vhdl_port_name == "data_out").unwrap();
    assert!(!out_b.is_sv_to_vhdl);
    assert_eq!(out_b.width, 32);
}
