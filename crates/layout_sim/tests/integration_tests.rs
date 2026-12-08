use layout_sim::{
    Layout, Box2D, Point, Polygon, Transform, Orientation,
    GdsWriter, GdsReader, Region, PackedSpatialIndex,
    LithoSimulator, ProcessEmulation, Grid2D,
    ThermalSimulator, MacroBlock, Net, FloorplanSimulator,
};

#[test]
fn test_geometry_and_transformations() {
    let p = Point::new(100, 200);
    let t = Transform::new(50, 50, Orientation::R90);
    let p_transformed = t.apply_point(p);
    // R90: (x, y) -> (-y, x) => (-200, 100) + (50, 50) = (-150, 150)
    assert_eq!(p_transformed, Point::new(-150, 150));

    let b = Box2D::from_coords(0, 0, 100, 50);
    assert_eq!(b.width(), 100);
    assert_eq!(b.height(), 50);
    assert_eq!(b.area(), 5000);

    let poly = Polygon::from_box(&b);
    assert_eq!(poly.area(), 5000.0);
    assert!(poly.contains_point(&Point::new(50, 25)));
    assert!(!poly.contains_point(&Point::new(150, 25)));
}

#[test]
fn test_hierarchical_database_and_arenas() {
    let mut layout = Layout::new(1e-9); // 1 nm DBU
    let m1_idx = layout.get_or_create_layer(1, 0);

    // Create Leaf Cell "INV"
    let inv_idx = layout.create_cell("INV");
    {
        let inv_cell = layout.cell_mut(inv_idx).unwrap();
        let store = inv_cell.ensure_layer(m1_idx);
        store.insert_box(Box2D::from_coords(0, 0, 1000, 2000));
        store.insert_box(Box2D::from_coords(1200, 0, 2200, 2000));
        assert_eq!(store.boxes.len(), 2);
    }

    // Create Top Cell "TOP" with two instances
    let top_idx = layout.create_cell("TOP");
    {
        let top_cell = layout.cell_mut(top_idx).unwrap();
        top_cell.add_instance(layout_sim::Instance::new(inv_idx, Transform::translation(0, 0)));
        top_cell.add_instance(layout_sim::Instance::new(inv_idx, Transform::translation(5000, 0)));
    }

    assert_eq!(layout.top_cells(), vec![top_idx]);

    let top_bbox = layout.compute_cell_bbox(top_idx);
    assert_eq!(top_bbox.min, Point::new(0, 0));
    assert_eq!(top_bbox.max, Point::new(7200, 2000));
}

#[test]
fn test_gdsii_binary_stream_roundtrip() {
    let mut layout = Layout::new(1e-9);
    let layer_idx = layout.get_or_create_layer(7, 0);
    let cell_idx = layout.create_cell("MY_BLOCK");

    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        let store = cell.ensure_layer(layer_idx);
        store.insert_box(Box2D::from_coords(100, 200, 500, 800));
        store.insert_box(Box2D::from_coords(1000, 2000, 3000, 4000));
    }

    // Serialize to binary GDSII
    let mut buffer = Vec::new();
    {
        let mut writer = GdsWriter::new(&mut buffer);
        writer.write_layout(&layout, "TEST_LIB").expect("Failed to write GDSII");
    }
    assert!(!buffer.is_empty());

    // Deserialize back from binary GDSII
    let mut reader = GdsReader::new(&buffer[..]);
    let read_layout = reader.load_layout().expect("Failed to read GDSII");

    assert_eq!(read_layout.cells.len(), 1);
    let read_cell = &read_layout.cells[0];
    assert_eq!(read_cell.name, "MY_BLOCK");

    let read_store = &read_cell.layer_shapes[0];
    assert_eq!(read_store.boxes.len(), 2);
    assert_eq!(read_store.boxes.boxes[0], Box2D::from_coords(100, 200, 500, 800));
    assert_eq!(read_store.boxes.boxes[1], Box2D::from_coords(1000, 2000, 3000, 4000));
}

#[test]
fn test_spatial_index() {
    let mut index = PackedSpatialIndex::new();
    index.insert(Box2D::from_coords(0, 0, 10, 10), 101);
    index.insert(Box2D::from_coords(50, 50, 100, 100), 102);
    index.insert(Box2D::from_coords(200, 200, 300, 300), 103);
    index.build();

    let query = Box2D::from_coords(5, 5, 60, 60);
    let hits = index.query_intersecting(&query);
    assert_eq!(hits, vec![101, 102]);
}

#[test]
fn test_region_operations() {
    let mut r = Region::new();
    r.insert_box(&Box2D::from_coords(0, 0, 100, 100));
    assert_eq!(r.total_area(), 10000.0);

    let window = Box2D::from_coords(50, 50, 150, 150);
    let clipped = r.intersect_box(&window);
    assert_eq!(clipped.total_area(), 2500.0); // 50x50 intersection
}

#[test]
fn test_pillar1_semiconductor_process_litho() {
    let mut mask = Grid2D::new(32, 32, 0.01, 0.01, 0.0f64);
    // Draw a square contact aperture in the center
    for y in 12..=20 {
        for x in 12..=20 {
            mask.set(x, y, 1.0);
        }
    }

    let litho = LithoSimulator::new(0.03, 0.3);
    let aerial = litho.simulate_aerial_image(&mask);
    assert!(*aerial.get(16, 16) > 0.5); // Center has high intensity
    assert!(*aerial.get(0, 0) < 0.05); // Far corner has near zero

    let resist = litho.develop_resist(&aerial);
    assert!(*resist.get(16, 16));
    assert!(!*resist.get(0, 0));

    let process = ProcessEmulation::default();
    let mut elevation = Grid2D::new(32, 32, 0.01, 0.01, 1.0f64);
    process.simulate_etch(&mut elevation, &resist, 0.5);
    // Unmasked area is etched down, masked area remains protected
    assert_eq!(*elevation.get(16, 16), 1.0);
    assert!(*elevation.get(0, 0) < 1.0);
}

#[test]
fn test_pillar2_thermal_and_stress_simulation() {
    let mut cell = layout_sim::Cell::new("DIE");
    let store = cell.ensure_layer(0);
    // Metal block in upper half
    store.insert_box(Box2D::from_coords(0, 5000, 10000, 10000));

    let die_bbox = Box2D::from_coords(0, 0, 10000, 10000);
    let density = ThermalSimulator::extract_metal_density(&cell, 0, &die_bbox, 16, 16);
    assert!(*density.get(8, 12) > 0.8); // Upper half has metal
    assert_eq!(*density.get(8, 2), 0.0); // Lower half has no metal

    let mut power = Grid2D::new(16, 16, density.dx, density.dy, 0.0f64);
    power.set(8, 8, 2.5e12); // Realistic localized heat source

    let thermal = ThermalSimulator::default();
    let temp = thermal.solve_temperature(&density, &power);

    // Heat sink at y=0 is kept at ambient (25.0 C)
    assert_eq!(*temp.get(8, 0), 25.0);
    // Core temperature at heat source rises above ambient
    assert!(*temp.get(8, 8) > 25.0);

    let stress = thermal.compute_thermal_stress(&temp);
    assert!(*stress.get(8, 8) > 0.0); // Compressive/tensile stress induced
}

#[test]
fn test_pillar3_macro_floorplan_congestion() {
    let m1 = MacroBlock::new("CPU_CORE", Box2D::from_coords(1000, 1000, 5000, 5000), 500_000);
    assert_eq!(m1.aspect_ratio(), 1.0);

    let sim = FloorplanSimulator::default();
    let expected_pins = sim.estimate_rent_pins(m1.gate_count);
    assert!(expected_pins > 1000.0);

    let net1 = Net::new("DATA_BUS", vec![Point::new(1_000_000, 1_000_000), Point::new(8_000_000, 8_000_000)]);
    assert_eq!(net1.hpwl(), 14_000_000.0);

    let nets = vec![
        net1,
        Net::new("CLK", vec![Point::new(4_000_000, 4_000_000), Point::new(6_000_000, 4_000_000), Point::new(5_000_000, 6_000_000)]),
    ];

    let congestion = sim.compute_congestion_map(&nets, 16, 16);
    assert!(*congestion.get(8, 8) > 0.0);
}
