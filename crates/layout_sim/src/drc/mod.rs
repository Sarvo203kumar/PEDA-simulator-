use crate::geometry::Box2D;
use crate::database::Cell;

/// Design Rule Definition.
#[derive(Debug, Clone)]
pub enum DrcRule {
    /// Minimum Width on a given physical mask layer.
    MinWidth {
        layer_idx: usize,
        min_width_dbu: i64,
        rule_name: String,
    },
    /// Minimum Spacing between distinct features on the same layer.
    MinSpacing {
        layer_idx: usize,
        min_spacing_dbu: i64,
        rule_name: String,
    },
    /// Minimum Enclosure of an inner layer feature by an outer layer feature.
    Enclosure {
        inner_layer_idx: usize,
        outer_layer_idx: usize,
        min_enclosure_dbu: i64,
        rule_name: String,
    },
}

/// Design Rule Violation Marker.
#[derive(Debug, Clone)]
pub struct DrcViolation {
    pub rule_name: String,
    pub layer_idx: usize,
    pub bbox: Box2D,
    pub observed_dbu: i64,
    pub required_dbu: i64,
    pub message: String,
}

/// Comprehensive DRC Execution Report.
#[derive(Debug, Clone, Default)]
pub struct DrcReport {
    pub violations: Vec<DrcViolation>,
    pub rules_evaluated: usize,
}

impl DrcReport {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

/// Design Rule Checking (DRC) Engine.
pub struct DrcEngine {
    pub rules: Vec<DrcRule>,
}

impl DrcEngine {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn add_rule(&mut self, rule: DrcRule) {
        self.rules.push(rule);
    }

    /// Evaluates all configured DRC rules against shapes in a cell.
    pub fn run_drc(&self, cell: &Cell) -> DrcReport {
        let mut violations = Vec::new();

        for rule in &self.rules {
            match rule {
                DrcRule::MinWidth { layer_idx, min_width_dbu, rule_name } => {
                    let store = match cell.layer_shapes.get(*layer_idx) {
                        Some(s) => s,
                        None => continue,
                    };

                    for b in &store.boxes.boxes {
                        let w = b.width().min(b.height());
                        if w < *min_width_dbu {
                            violations.push(DrcViolation {
                                rule_name: rule_name.clone(),
                                layer_idx: *layer_idx,
                                bbox: *b,
                                observed_dbu: w,
                                required_dbu: *min_width_dbu,
                                message: format!(
                                    "Min Width violation: width {} dbu < required {} dbu",
                                    w, min_width_dbu
                                ),
                            });
                        }
                    }

                    for slice in store.polygon_slices() {
                        let bbox = slice.bbox;
                        let w = bbox.width().min(bbox.height());
                        if w < *min_width_dbu {
                            violations.push(DrcViolation {
                                rule_name: rule_name.clone(),
                                layer_idx: *layer_idx,
                                bbox,
                                observed_dbu: w,
                                required_dbu: *min_width_dbu,
                                message: format!(
                                    "Polygon min width violation: bbox width {} dbu < required {} dbu",
                                    w, min_width_dbu
                                ),
                            });
                        }
                    }
                }

                DrcRule::MinSpacing { layer_idx, min_spacing_dbu, rule_name } => {
                    let store = match cell.layer_shapes.get(*layer_idx) {
                        Some(s) => s,
                        None => continue,
                    };

                    let boxes = &store.boxes.boxes;
                    let n = boxes.len();

                    for i in 0..n {
                        for j in (i + 1)..n {
                            let b1 = &boxes[i];
                            let b2 = &boxes[j];

                            if b1.intersects(b2) {
                                continue; // Touching or overlapping is handled by connectivity or merge
                            }

                            // Calculate Manhattan / bounding separation
                            let dx = if b1.max.x < b2.min.x {
                                b2.min.x - b1.max.x
                            } else if b2.max.x < b1.min.x {
                                b1.min.x - b2.max.x
                            } else {
                                0
                            };

                            let dy = if b1.max.y < b2.min.y {
                                b2.min.y - b1.max.y
                            } else if b2.max.y < b1.min.y {
                                b1.min.y - b2.max.y
                            } else {
                                0
                            };

                            let sep = dx.max(dy);
                            if sep > 0 && sep < *min_spacing_dbu {
                                let error_bbox = b1.union(b2);
                                violations.push(DrcViolation {
                                    rule_name: rule_name.clone(),
                                    layer_idx: *layer_idx,
                                    bbox: error_bbox,
                                    observed_dbu: sep,
                                    required_dbu: *min_spacing_dbu,
                                    message: format!(
                                        "Min Spacing violation: separation {} dbu < required {} dbu",
                                        sep, min_spacing_dbu
                                    ),
                                });
                            }
                        }
                    }
                }

                DrcRule::Enclosure { inner_layer_idx, outer_layer_idx, min_enclosure_dbu, rule_name } => {
                    let inner_store = match cell.layer_shapes.get(*inner_layer_idx) {
                        Some(s) => s,
                        None => continue,
                    };
                    let outer_store = match cell.layer_shapes.get(*outer_layer_idx) {
                        Some(s) => s,
                        None => continue,
                    };

                    for inner_b in &inner_store.boxes.boxes {
                        let mut enclosed = false;
                        for outer_b in &outer_store.boxes.boxes {
                            let enc_left = inner_b.min.x - outer_b.min.x;
                            let enc_right = outer_b.max.x - inner_b.max.x;
                            let enc_bottom = inner_b.min.y - outer_b.min.y;
                            let enc_top = outer_b.max.y - inner_b.max.y;

                            let min_enc = enc_left.min(enc_right).min(enc_bottom).min(enc_top);
                            if min_enc >= *min_enclosure_dbu {
                                enclosed = true;
                                break;
                            }
                        }

                        if !enclosed {
                            violations.push(DrcViolation {
                                rule_name: rule_name.clone(),
                                layer_idx: *inner_layer_idx,
                                bbox: *inner_b,
                                observed_dbu: 0,
                                required_dbu: *min_enclosure_dbu,
                                message: format!(
                                    "Enclosure violation: inner shape at {:?} not enclosed by layer {} by {} dbu",
                                    inner_b, outer_layer_idx, min_enclosure_dbu
                                ),
                            });
                        }
                    }
                }
            }
        }

        DrcReport {
            violations,
            rules_evaluated: self.rules.len(),
        }
    }
}
