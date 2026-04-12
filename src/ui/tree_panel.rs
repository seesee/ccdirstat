// Tree panel widget — implemented in Task 8
use crate::app::App;
use crate::tree::NodeKind;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct TreePanelWidget<'a> {
    app: &'a App,
}

impl<'a> TreePanelWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        TreePanelWidget { app }
    }
}

impl<'a> Widget for TreePanelWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = Style::default().bg(Color::Rgb(30, 30, 30));

        // Fill background
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                let pos = Position { x, y };
                if let Some(cell) = buf.cell_mut(pos) {
                    cell.set_char(' ').set_style(bg);
                }
            }
        }

        // Title
        let title_style = Style::default()
            .fg(Color::White)
            .bg(Color::Rgb(30, 30, 30))
            .add_modifier(Modifier::BOLD);
        buf.set_string(area.x + 1, area.y, "Directory Tree", title_style);

        // Collect visible entries
        let mut entries: Vec<(usize, usize)> = Vec::new(); // (node_index, depth)
        let max_entries = (area.height as usize).saturating_sub(2);
        collect_entries(self.app, self.app.zoom_root, 0, &mut entries, max_entries);

        let parent_size = self.app.tree.node(self.app.zoom_root).size.max(1);

        for (i, &(node_idx, depth)) in entries.iter().enumerate() {
            let y = area.y + 1 + i as u16;
            if y >= area.y + area.height {
                break;
            }

            let node = self.app.tree.node(node_idx);
            let indent = "  ".repeat(depth);
            let icon = if node.kind == NodeKind::Directory {
                "\u{25b8} "
            } else {
                "  "
            };
            let name = node.name.to_string_lossy();
            let size_str = format_size(node.size);

            let is_selected = self.app.selected == Some(node_idx);
            let entry_style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::White)
            } else {
                Style::default().fg(Color::White).bg(Color::Rgb(30, 30, 30))
            };

            let label = format!("{}{}{}", indent, icon, name);
            let max_name_len = (area.width as usize).saturating_sub(size_str.len() + 3);
            let truncated = if label.len() > max_name_len {
                &label[..max_name_len]
            } else {
                &label
            };

            buf.set_string(area.x + 1, y, truncated, entry_style);

            // Size on the right
            let size_x = area.x + area.width - size_str.len() as u16 - 1;
            if size_x > area.x {
                buf.set_string(size_x, y, &size_str, entry_style);
            }

            // Percentage bar
            let bar_width = (area.width as usize).saturating_sub(20);
            if bar_width > 5 && node.size > 0 {
                let pct = node.size as f64 / parent_size as f64;
                let filled = ((pct * bar_width as f64) as usize).max(1).min(bar_width);
                let bar_x = area.x + max_name_len as u16 + 2;
                let bar_style = Style::default()
                    .fg(Color::Rgb(74, 158, 255))
                    .bg(Color::Rgb(30, 30, 30));
                for bx in 0..filled {
                    let x = bar_x + bx as u16;
                    if x < size_x.saturating_sub(1) {
                        let pos = Position { x, y };
                        if let Some(cell) = buf.cell_mut(pos) {
                            cell.set_char('\u{2588}').set_style(bar_style);
                        }
                    }
                }
            }
        }
    }
}

fn collect_entries(
    app: &App,
    node: usize,
    depth: usize,
    entries: &mut Vec<(usize, usize)>,
    max: usize,
) {
    if entries.len() >= max {
        return;
    }
    let children = app.tree.children_sorted_by_size(node);
    for &child in &children {
        if entries.len() >= max {
            break;
        }
        entries.push((child, depth));
        if app.tree.node(child).kind == NodeKind::Directory && depth < 3 {
            collect_entries(app, child, depth + 1, entries, max);
        }
    }
}
