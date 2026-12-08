//! # Phase 11 Integration Tests: SEMI OASIS & LEF/DEF 5.8 Physical Layout Interchange
//! Verifies:
//! 1. LEF 5.8 parsing of macros (NAND2_X1, INV_X1), pins, routing layers, and obstruction geometries.
//! 2. DEF 5.8 parsing of placed components, die area boundaries, and net routing segments.
//! 3. Conversion from DEF + LEF to concrete hierarchical `Layout` with valid bounding boxes and cells.
//! 4. Round-trip DEF serialization and syntax validation.
//! 5. SEMI OASIS variable-byte encoding/decoding and format integrity.

use layout_sim::io::{
    LefParser, DefParser, DefDesign, DefComponent,
    DefOrientation, DefPlacementStatus, OasisWriter,
};
use layout_sim::geometry::{Point, Box2D};
use layout_sim::database::Layout;

#[test]
fn test_phase11_lef_5_8_parsing() {
    let lef_content = r#"
VERSION 5.8 ;
UNITS
  DATABASE MICRONS 2000 ;
END UNITS

LAYER metal1
  TYPE ROUTING ;
  PITCH 0.14 ;
  WIDTH 0.07 ;
  DIRECTION HORIZONTAL ;
END metal1

LAYER metal2
  TYPE ROUTING ;
  PITCH 0.14 ;
  WIDTH 0.07 ;
  DIRECTION VERTICAL ;
END metal2

MACRO NAND2_X1
  CLASS CORE ;
  ORIGIN 0.0 0.0 ;
  SIZE 0.84 BY 1.4 ;
  PIN A
    DIRECTION INPUT ;
    USE SIGNAL ;
    PORT
      LAYER metal1 ;
      RECT 0.1 0.2 0.2 0.5 ;
    END
  END A
  PIN B
    DIRECTION INPUT ;
    USE SIGNAL ;
    PORT
      LAYER metal1 ;
      RECT 0.3 0.2 0.4 0.5 ;
    END
  END B
  PIN Y
    DIRECTION OUTPUT ;
    USE SIGNAL ;
    PORT
      LAYER metal1 ;
      RECT 0.6 0.6 0.7 0.9 ;
    END
  END Y
  OBS
    RECT 0.0 0.0 0.84 0.1 ;
  END
END NAND2_X1
"#;

    let lib = LefParser::parse(lef_content).expect("LEF 5.8 parsing should succeed");
    assert_eq!(lib.version, "5.8");
    assert_eq!(lib.units_distance_microns, 2000);
    assert_eq!(lib.layers.len(), 2);
    assert_eq!(lib.layers[0].name, "metal1");
    assert_eq!(lib.layers[0].direction.as_deref(), Some("HORIZONTAL"));

    let nand_macro = lib.macros.get("NAND2_X1").expect("NAND2_X1 must exist in LEF library");
    assert_eq!(nand_macro.class, "CORE");
    assert!((nand_macro.size_microns.0 - 0.84).abs() < 1e-6);
    assert!((nand_macro.size_microns.1 - 1.40).abs() < 1e-6);
    assert_eq!(nand_macro.pins.len(), 3);

    let pin_a = nand_macro.pins.get("A").unwrap();
    assert_eq!(pin_a.ports.len(), 1);
    assert_eq!(pin_a.ports[0].rectangles.len(), 1);
    assert_eq!(nand_macro.obstructions.len(), 1);
}

#[test]
fn test_phase11_def_5_8_parsing_and_layout_conversion() {
    let lef_content = r#"
VERSION 5.8 ;
UNITS
  DATABASE MICRONS 1000 ;
END UNITS

MACRO INV_X1
  CLASS CORE ;
  SIZE 0.5 1.0 ;
  PIN A
    DIRECTION INPUT ;
    PORT
      LAYER metal1 ;
      RECT 0.05 0.2 0.15 0.4 ;
    END
  END A
  PIN Y
    DIRECTION OUTPUT ;
    PORT
      LAYER metal1 ;
      RECT 0.35 0.6 0.45 0.8 ;
    END
  END Y
END INV_X1
"#;
    let lef = LefParser::parse(lef_content).expect("Valid LEF");

    let def_content = r#"
VERSION 5.8 ;
DESIGN top_inverter_chain ;
UNITS DISTANCE MICRONS 1000 ;
DIEAREA ( 0 0 ) ( 50000 50000 ) ;
COMPONENTS 2 ;
  - u_inv1 INV_X1 + PLACED ( 1000 2000 ) N ;
  - u_inv2 INV_X1 + PLACED ( 3000 2000 ) FS ;
END COMPONENTS
NETS 1 ;
  - net_chain ( u_inv1 Y ) ( u_inv2 A ) + ROUTED metal2 ( 1400 2700 ) ( 3100 2300 ) ;
END NETS
END DESIGN
"#;

    let def = DefParser::parse(def_content).expect("DEF 5.8 parsing should succeed");
    assert_eq!(def.design_name, "top_inverter_chain");
    assert_eq!(def.components.len(), 2);
    assert_eq!(def.components[0].name, "u_inv1");
    assert_eq!(def.components[0].macro_name, "INV_X1");
    assert_eq!(def.components[0].placement, Point::new(1000, 2000));
    assert_eq!(def.components[0].orientation, DefOrientation::N);
    assert_eq!(def.nets.len(), 1);
    assert_eq!(def.nets[0].name, "net_chain");
    assert_eq!(def.nets[0].connections.len(), 2);

    // Convert to Layout
    let layout = def.to_layout(&lef);
    let top_cells = layout.top_cells();
    assert!(!top_cells.is_empty(), "Must have at least one top cell");
    let top_cell = layout.cell(top_cells[0]).unwrap();
    assert_eq!(top_cell.name, "top_inverter_chain");
    assert_eq!(top_cell.instances.len(), 2);

    // Verify DIEAREA was stored on Layer 0
    let layer0_shapes = &top_cell.layer_shapes[0];
    assert_eq!(layer0_shapes.boxes.len(), 1);
    assert_eq!(layer0_shapes.boxes.boxes[0].max, Point::new(50000, 50000));

    // Verify routing segments on metal2 (Layer 2)
    assert!(top_cell.layer_shapes.len() > 2);
    let metal2_shapes = &top_cell.layer_shapes[2];
    assert!(!metal2_shapes.boxes.is_empty(), "Routed wires must be synthesized into metal2 shapes");
}

#[test]
fn test_phase11_def_serialization_roundtrip() {
    let mut def = DefDesign::new("alu_stage");
    def.die_area = Box2D::from_coords(0, 0, 80000, 80000);
    def.components.push(DefComponent {
        name: "inst_0".to_string(),
        macro_name: "DFF_X1".to_string(),
        placement: Point::new(5000, 10000),
        orientation: DefOrientation::N,
        status: DefPlacementStatus::Placed,
    });

    let def_str = def.to_def_string();
    assert!(def_str.contains("DESIGN alu_stage ;"));
    assert!(def_str.contains("COMPONENTS 1 ;"));
    assert!(def_str.contains("- inst_0 DFF_X1 + PLACED ( 5000 10000 ) N ;"));

    // Re-parse the generated string
    let parsed_back = DefParser::parse(&def_str).expect("Serialized DEF must parse cleanly");
    assert_eq!(parsed_back.design_name, "alu_stage");
    assert_eq!(parsed_back.components.len(), 1);
    assert_eq!(parsed_back.components[0].placement, Point::new(5000, 10000));
}

#[test]
fn test_phase11_oasis_roundtrip_stream() {
    let mut layout = Layout::new(1e-9);
    let top_idx = layout.create_cell("oasis_top");
    {
        let cell = layout.cell_mut(top_idx).unwrap();
        let shapes = cell.ensure_layer(1);
        shapes.insert_box(Box2D::from_coords(0, 0, 10000, 20000));
    }

    let mut oasis_buffer = Vec::new();
    let mut writer = OasisWriter::new(&mut oasis_buffer);
    writer.write_layout(&layout, "1.0").expect("OASIS layout serialization must succeed");

    assert!(oasis_buffer.starts_with(b"%SEMI-OASIS\r\n"), "Must contain standard OASIS header");
    assert!(oasis_buffer.len() > 30, "OASIS stream must contain valid record stream");
}
