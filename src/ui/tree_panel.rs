use crate::app::{ActivePane, App};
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
        let is_active = self.app.active_pane == ActivePane::TreePanel;
        let bg = Style::default().bg(Color::Rgb(30, 30, 30));

        // Fill background
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut(Position { x, y }) {
                    cell.set_char(' ').set_style(bg);
                }
            }
        }

        // Title — highlight if active
        let title_style = if is_active {
            Style::default()
                .fg(Color::Yellow)
                .bg(Color::Rgb(30, 30, 30))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(Color::DarkGray)
                .bg(Color::Rgb(30, 30, 30))
                .add_modifier(Modifier::BOLD)
        };
        let title = if is_active { "▶ Directory Tree" } else { "  Directory Tree" };
        buf.set_string(area.x + 1, area.y, title, title_style);

        if self.app.tree_entries.is_empty() {
            return;
        }

        let visible_rows = (area.height as usize).saturating_sub(1); // minus title
        if visible_rows == 0 {
            return;
        }

        // Scroll so cursor is visible
        let cursor = self.app.tree_cursor;
        let scroll_offset = if cursor >= visible_rows {
            cursor - visible_rows + 1
        } else {
            0
        };

        let parent_size = self.app.tree.node(self.app.zoom_root).size.max(1);

        for (i, &(node_idx, depth)) in self.app.tree_entries.iter()
            .skip(scroll_offset)
            .take(visible_rows)
            .enumerate()
        {
            let y = area.y + 1 + i as u16;
            if y >= area.y + area.height {
                break;
            }

            let node = self.app.tree.node(node_idx);
            let indent = "  ".repeat(depth);
            let icon = if node.kind == NodeKind::Directory {
                if self.app.collapsed.contains(&node_idx) {
                    "▸ "
                } else {
                    "▾ "
                }
            } else if node.kind == NodeKind::Symlink {
                "⇢ "
            } else {
                "  "
            };
            let name = node.name.to_string_lossy();
            let size_str = format_size(node.size);

            let is_cursor = is_active && (scroll_offset + i) == cursor;
            let is_treemap_sel = self.app.selected == Some(node_idx) && !is_active;
            let is_marked = self.app.marked.contains(&node_idx);

            let entry_style = if is_cursor {
                Style::default().fg(Color::Black).bg(Color::Yellow)
            } else if is_treemap_sel {
                Style::default().fg(Color::Black).bg(Color::White)
            } else if is_marked {
                Style::default().fg(Color::Yellow).bg(Color::Rgb(40, 40, 40))
            } else {
                Style::default().fg(Color::White).bg(Color::Rgb(30, 30, 30))
            };

            // Fill the entire row with the style
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut(Position { x, y }) {
                    cell.set_char(' ').set_style(entry_style);
                }
            }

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

            // Percentage bar (only when row is not highlighted — too noisy otherwise)
            if !is_cursor && !is_treemap_sel {
                let bar_width = (area.width as usize).saturating_sub(20);
                if bar_width > 5 && node.size > 0 {
                    let pct = node.size as f64 / parent_size as f64;
                    let filled = ((pct * bar_width as f64) as usize).max(1).min(bar_width);
                    let bar_x = area.x + max_name_len as u16 + 2;
                    let bar_style = Style::default()
                        .fg(Color::Rgb(50, 80, 120))
                        .bg(Color::Rgb(30, 30, 30));
                    for bx in 0..filled {
                        let x = bar_x + bx as u16;
                        if x < size_x.saturating_sub(1) {
                            if let Some(cell) = buf.cell_mut(Position { x, y }) {
                                cell.set_char('█').set_style(bar_style);
                            }
                        }
                    }
                }
            }
        }
    }
}
