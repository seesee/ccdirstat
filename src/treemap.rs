#[derive(Debug, Clone)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub node_index: usize,
}

pub fn squarify(items: &[(usize, u64)], x: f64, y: f64, w: f64, h: f64) -> Vec<LayoutRect> {
    let mut sized: Vec<(usize, u64)> = items.iter().copied().filter(|&(_, s)| s > 0).collect();
    sized.sort_by(|a, b| b.1.cmp(&a.1));

    if sized.is_empty() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }

    let total_size: f64 = sized.iter().map(|&(_, s)| s as f64).sum();
    let total_area = w * h;

    let areas: Vec<f64> = sized
        .iter()
        .map(|&(_, s)| (s as f64 / total_size) * total_area)
        .collect();

    let mut result = Vec::with_capacity(sized.len());
    squarify_recursive(&sized, &areas, x, y, w, h, &mut result);
    result
}

fn squarify_recursive(
    items: &[(usize, u64)],
    areas: &[f64],
    x: f64, y: f64, w: f64, h: f64,
    result: &mut Vec<LayoutRect>,
) {
    if items.is_empty() || w <= 0.0 || h <= 0.0 {
        return;
    }

    if items.len() == 1 {
        result.push(LayoutRect { x, y, w, h, node_index: items[0].0 });
        return;
    }

    let short_side = w.min(h);

    let mut row: Vec<usize> = Vec::new();
    let mut row_area = 0.0;
    let mut best_worst_ratio = f64::MAX;

    for i in 0..items.len() {
        row.push(i);
        row_area += areas[i];

        let worst = worst_aspect_ratio(&row, areas, row_area, short_side);

        if worst > best_worst_ratio && row.len() > 1 {
            row.pop();
            row_area -= areas[i];
            break;
        }

        best_worst_ratio = worst;
    }

    let row_len = row.len();
    let row_total_area: f64 = row.iter().map(|&i| areas[i]).sum();

    if w >= h {
        let row_width = row_total_area / h;
        let mut cy = y;
        for &i in &row {
            let item_h = areas[i] / row_width;
            result.push(LayoutRect { x, y: cy, w: row_width, h: item_h, node_index: items[i].0 });
            cy += item_h;
        }
        squarify_recursive(&items[row_len..], &areas[row_len..], x + row_width, y, w - row_width, h, result);
    } else {
        let row_height = row_total_area / w;
        let mut cx = x;
        for &i in &row {
            let item_w = areas[i] / row_height;
            result.push(LayoutRect { x: cx, y, w: item_w, h: row_height, node_index: items[i].0 });
            cx += item_w;
        }
        squarify_recursive(&items[row_len..], &areas[row_len..], x, y + row_height, w, h - row_height, result);
    }
}

fn worst_aspect_ratio(row: &[usize], areas: &[f64], row_area: f64, short_side: f64) -> f64 {
    if row.is_empty() || row_area <= 0.0 || short_side <= 0.0 {
        return f64::MAX;
    }

    let s2 = short_side * short_side;
    let mut worst = 0.0f64;

    for &i in row {
        let a = areas[i];
        if a <= 0.0 { continue; }
        let ratio1 = (row_area * row_area) / (s2 * a);
        let ratio2 = (s2 * a) / (row_area * row_area);
        let ratio = ratio1.max(ratio2);
        worst = worst.max(ratio);
    }

    worst
}
