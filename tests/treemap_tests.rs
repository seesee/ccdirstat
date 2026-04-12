use tuidiskstat::treemap::{squarify, LayoutRect};

#[test]
fn test_single_item() {
    let sizes = vec![(0usize, 1000u64)];
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);

    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].node_index, 0);
    assert!((rects[0].x - 0.0).abs() < 0.01);
    assert!((rects[0].y - 0.0).abs() < 0.01);
    assert!((rects[0].w - 80.0).abs() < 0.01);
    assert!((rects[0].h - 40.0).abs() < 0.01);
}

#[test]
fn test_two_equal_items() {
    let sizes = vec![(0, 500), (1, 500)];
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);

    assert_eq!(rects.len(), 2);

    let total_area: f64 = rects.iter().map(|r| r.w * r.h).sum();
    assert!((total_area - 80.0 * 40.0).abs() < 1.0);

    for r in &rects {
        let area = r.w * r.h;
        assert!((area - 1600.0).abs() < 1.0);
    }
}

#[test]
fn test_proportional_areas() {
    let sizes = vec![(0, 750), (1, 250)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    assert_eq!(rects.len(), 2);

    let area_0 = rects[0].w * rects[0].h;
    let area_1 = rects[1].w * rects[1].h;

    assert!((area_0 - 7500.0).abs() < 100.0);
    assert!((area_1 - 2500.0).abs() < 100.0);
}

#[test]
fn test_empty_input() {
    let sizes: Vec<(usize, u64)> = vec![];
    let rects = squarify(&sizes, 0.0, 0.0, 80.0, 40.0);
    assert!(rects.is_empty());
}

#[test]
fn test_no_overlap() {
    let sizes = vec![(0, 400), (1, 300), (2, 200), (3, 100)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    assert_eq!(rects.len(), 4);

    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let a = &rects[i];
            let b = &rects[j];
            let overlap_x = a.x < b.x + b.w - 0.01 && a.x + a.w > b.x + 0.01;
            let overlap_y = a.y < b.y + b.h - 0.01 && a.y + a.h > b.y + 0.01;
            assert!(
                !(overlap_x && overlap_y),
                "Rectangles {} and {} overlap: {:?} vs {:?}",
                i, j, a, b
            );
        }
    }
}

#[test]
fn test_rects_within_bounds() {
    let sizes = vec![(0, 500), (1, 300), (2, 200), (3, 150), (4, 50)];
    let rects = squarify(&sizes, 10.0, 20.0, 60.0, 30.0);

    for r in &rects {
        assert!(r.x >= 10.0 - 0.01, "x={} out of bounds", r.x);
        assert!(r.y >= 20.0 - 0.01, "y={} out of bounds", r.y);
        assert!(r.x + r.w <= 70.0 + 0.01, "right edge {} out of bounds", r.x + r.w);
        assert!(r.y + r.h <= 50.0 + 0.01, "bottom edge {} out of bounds", r.y + r.h);
    }
}

#[test]
fn test_aspect_ratios_reasonable() {
    let sizes = vec![(0, 600), (1, 600), (2, 400), (3, 400)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    for r in &rects {
        let aspect = if r.w > r.h { r.w / r.h } else { r.h / r.w };
        assert!(aspect < 5.0, "Aspect ratio {} too extreme for rect {:?}", aspect, r);
    }
}

#[test]
fn test_zero_size_items_excluded() {
    let sizes = vec![(0, 500), (1, 0), (2, 300)];
    let rects = squarify(&sizes, 0.0, 0.0, 100.0, 100.0);

    let indices: Vec<usize> = rects.iter().map(|r| r.node_index).collect();
    assert!(!indices.contains(&1), "Zero-size item should not get a rect");
}
