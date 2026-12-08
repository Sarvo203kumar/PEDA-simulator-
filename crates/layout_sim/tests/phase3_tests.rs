use layout_sim::{
    Layout, Box2D, Point, Polygon, Transform,
    OasisWriter, OasisReader,
    LayoutToNetlistExtractor, MosfetType,
    DrcEngine, DrcRule,
    LayerTech, ParasiticExtractor,
    TimingTriple, SdfInterconnect, SdfWriter,
};

#[test]
fn test_oasis_stream_binary_roundtrip() {
    let mut layout = Layout::new(1e-9); // 1 nm DBU
    let m1_idx = layout.get_or_create_layer(4, 0);
    let poly_idx = layout.get_or_create_layer(2, 0);

    let cell_idx = layout.create_cell("STANDARD_INV");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        let m1_store = cell.ensure_layer(m1_idx);
        m1_store.insert_box(Box2D::from_coords(100, 200, 1500, 800));
        m1_store.insert_box(Box2D::from_coords(2000, 200, 3500, 800));

        let poly_store = cell.ensure_layer(poly_idx);
        poly_store.insert_polygon(&Polygon::new(vec![
            Point::new(500, 100),
            Point::new(700, 100),
            Point::new(700, 1200),
            Point::new(500, 1200),
        ]));
    }

    let top_idx = layout.create_cell("OASIS_TOP");
    {
        let top = layout.cell_mut(top_idx).unwrap();
        top.add_instance(layout_sim::Instance::new(cell_idx, Transform::translation(1000, 2000)));
    }

    // Serialize to OASIS binary stream
    let mut buffer = Vec::new();
    {
        let mut writer = OasisWriter::new(&mut buffer);
        writer.write_layout(&layout, "OASIS_TEST_LIB").expect("Failed to write OASIS");
    }
    assert!(!buffer.is_empty());
    assert!(buffer.starts_with(b"%SEMI-OASIS\r\n"));

    // Deserialize back from OASIS
    let mut reader = OasisReader::new(&buffer[..]);
    let read_layout = reader.load_layout().expect("Failed to read OASIS");

    assert_eq!(read_layout.cells.len(), 2);
    let read_cell = &read_layout.cells[0];
    assert_eq!(read_cell.name, "STANDARD_INV");

    let m1_read_store = &read_cell.layer_shapes[m1_idx];
    assert_eq!(m1_read_store.boxes.len(), 2);
    assert_eq!(m1_read_store.boxes.boxes[0], Box2D::from_coords(100, 200, 1500, 800));
    assert_eq!(m1_read_store.boxes.boxes[1], Box2D::from_coords(2000, 200, 3500, 800));

    let poly_read_store = &read_cell.layer_shapes[poly_idx];
    assert_eq!(poly_read_store.polygons.len(), 1);
    assert_eq!(poly_read_store.polygons.polygon_slices[0].len, 4);

    let read_top = &read_layout.cells[1];
    assert_eq!(read_top.instances.len(), 1);
    assert_eq!(read_top.instances[0].transform.displacement, Point::new(1000, 2000));
}

#[test]
fn test_layout_to_netlist_mosfet_extraction() {
    let mut layout = Layout::new(1e-9);
    let diff_idx = layout.get_or_create_layer(1, 0); // Active Diffusion
    let poly_idx = layout.get_or_create_layer(2, 0); // Polysilicon Gates

    let cell_idx = layout.create_cell("CMOS_INVERTER");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        // NMOS Diffusion: [200, 200] to [1800, 800] -> Height = 600 nm, Width = 1600 nm
        cell.ensure_layer(diff_idx).insert_box(Box2D::from_coords(200, 200, 1800, 800));
        // PMOS Diffusion: [200, 1400] to [1800, 2600] -> Height = 1200 nm, Width = 1600 nm
        cell.ensure_layer(diff_idx).insert_box(Box2D::from_coords(200, 1400, 1800, 2600));

        // Shared Poly Gate crossing both diffusions: [800, 50] to [1000, 2750] -> Width = 200 nm
        cell.ensure_layer(poly_idx).insert_box(Box2D::from_coords(800, 50, 1000, 2750));
    }

    let cell = layout.cell(cell_idx).unwrap();
    let extractor = LayoutToNetlistExtractor::new(diff_idx, poly_idx);
    let circuit = extractor.extract_cell(cell);

    // Should extract 2 transistors: NMOS and PMOS
    assert_eq!(circuit.mosfets.len(), 2);

    let nmos = &circuit.mosfets[0];
    assert_eq!(nmos.mos_type, MosfetType::Nmos);
    // Gate intersection is [800, 200] to [1000, 800]: L = 200 nm, W = 600 nm
    assert_eq!(nmos.channel_length_nm, 200.0);
    assert_eq!(nmos.channel_width_nm, 600.0);
    assert_eq!(nmos.source_net, "VSS");

    let pmos = &circuit.mosfets[1];
    assert_eq!(pmos.mos_type, MosfetType::Pmos);
    // Gate intersection is [800, 1400] to [1000, 2600]: L = 200 nm, W = 1200 nm
    assert_eq!(pmos.channel_length_nm, 200.0);
    assert_eq!(pmos.channel_width_nm, 1200.0);
    assert_eq!(pmos.source_net, "VDD");

    let spice = circuit.to_spice_subckt();
    assert!(spice.contains(".subckt CMOS_INVERTER"));
    assert!(spice.contains("M1"));
    assert!(spice.contains("M2"));
    assert!(spice.contains("nmos_rvt"));
    assert!(spice.contains("pmos_rvt"));
    assert!(spice.contains("L=200.0n W=600.0n"));
    assert!(spice.contains("L=200.0n W=1200.0n"));
}

#[test]
fn test_design_rule_checking_engine() {
    let mut layout = Layout::new(1e-9);
    let m1_idx = layout.get_or_create_layer(4, 0);
    let contact_idx = layout.get_or_create_layer(3, 0);

    let cell_idx = layout.create_cell("DRC_TEST_CELL");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        let m1_store = cell.ensure_layer(m1_idx);
        // Valid box: width = 120, height = 500
        m1_store.insert_box(Box2D::from_coords(100, 100, 220, 600));
        // Width violation box: width = 40 (< 80 required)
        m1_store.insert_box(Box2D::from_coords(500, 100, 540, 600));

        // Spacing violation: between (500, 100)-(540, 600) and (570, 100)-(700, 600) -> spacing = 30 (< 60 required)
        m1_store.insert_box(Box2D::from_coords(570, 100, 700, 600));

        // Contact enclosed by M1
        let contact_store = cell.ensure_layer(contact_idx);
        // Contact at [120, 120] to [180, 180] inside [100, 100] to [220, 600] -> enclosure = 20 nm
        contact_store.insert_box(Box2D::from_coords(120, 120, 180, 180));
        // Contact with poor enclosure at [900, 100] to [960, 160] (no M1 around it)
        contact_store.insert_box(Box2D::from_coords(900, 100, 960, 160));
    }

    let cell = layout.cell(cell_idx).unwrap();
    let mut drc = DrcEngine::new();
    drc.add_rule(DrcRule::MinWidth {
        layer_idx: m1_idx,
        min_width_dbu: 80,
        rule_name: "M1.W.1 (Min Width 80nm)".to_string(),
    });
    drc.add_rule(DrcRule::MinSpacing {
        layer_idx: m1_idx,
        min_spacing_dbu: 60,
        rule_name: "M1.S.1 (Min Spacing 60nm)".to_string(),
    });
    drc.add_rule(DrcRule::Enclosure {
        inner_layer_idx: contact_idx,
        outer_layer_idx: m1_idx,
        min_enclosure_dbu: 15,
        rule_name: "M1.E.1 (Contact Enclosure by M1 >= 15nm)".to_string(),
    });

    let report = drc.run_drc(cell);
    assert!(!report.is_clean());
    assert_eq!(report.rules_evaluated, 3);
    assert!(report.violations.len() >= 3);

    let width_errors: Vec<_> = report.violations.iter().filter(|v| v.rule_name.contains("M1.W.1")).collect();
    assert_eq!(width_errors.len(), 1);
    assert_eq!(width_errors[0].observed_dbu, 40);

    let spacing_errors: Vec<_> = report.violations.iter().filter(|v| v.rule_name.contains("M1.S.1")).collect();
    assert_eq!(spacing_errors.len(), 1);
    assert_eq!(spacing_errors[0].observed_dbu, 30);

    let enclosure_errors: Vec<_> = report.violations.iter().filter(|v| v.rule_name.contains("M1.E.1")).collect();
    assert_eq!(enclosure_errors.len(), 1);
}

#[test]
fn test_ieee_1497_sdf_generator() {
    let mut layout = Layout::new(1e-9);
    let m1_idx = layout.get_or_create_layer(1, 0);

    let cell_idx = layout.create_cell("CLK_BUFFER");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        cell.ensure_layer(m1_idx).insert_box(Box2D::from_coords(0, 0, 100, 20000)); // 20 um line
    }

    let tech = vec![LayerTech::new(m1_idx, "M1", 0.08, 100.0, 150.0, 3.9)];
    let pex = ParasiticExtractor::new(1e-9, tech);
    let cell = layout.cell(cell_idx).unwrap();
    let summary = pex.extract_cell_summary(cell);

    let interconnects = vec![
        SdfInterconnect {
            net_name: "CLK_TREE_NET".to_string(),
            driver_port: "u_clk_buf/Y".to_string(),
            load_port: "u_reg_flop/CLK".to_string(),
            delay: TimingTriple::symmetrical(14.5),
        },
    ];

    let sdf_content = SdfWriter::generate_sdf_string("CLK_BUFFER", &[summary], &interconnects);

    assert!(sdf_content.contains("(SDFVERSION \"3.0\")"));
    assert!(sdf_content.contains("(DESIGN \"CLK_BUFFER\")"));
    assert!(sdf_content.contains("(TIMESCALE 1ps)"));
    assert!(sdf_content.contains("(INTERCONNECT u_clk_buf/Y u_reg_flop/CLK (12.3:14.5:18.1))"));
    assert!(sdf_content.contains("CLK_BUFFER.src"));
}
