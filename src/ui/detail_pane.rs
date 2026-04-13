use crate::app::App;
use crate::tree::NodeKind;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct DetailPaneWidget<'a> {
    app: &'a App,
}

impl<'a> DetailPaneWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        DetailPaneWidget { app }
    }
}

impl<'a> Widget for DetailPaneWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = Style::default().bg(Color::Rgb(25, 25, 25));
        let label_style = Style::default().fg(Color::Cyan).bg(Color::Rgb(25, 25, 25));
        let value_style = Style::default().fg(Color::White).bg(Color::Rgb(25, 25, 25));
        let dim_style = Style::default().fg(Color::DarkGray).bg(Color::Rgb(25, 25, 25));

        // Fill background
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut(Position { x, y }) {
                    cell.set_char(' ').set_style(bg);
                }
            }
        }

        // Top border
        let border_style = Style::default().fg(Color::Rgb(60, 60, 60)).bg(Color::Rgb(25, 25, 25));
        for x in area.x..area.x + area.width {
            if let Some(cell) = buf.cell_mut(Position { x, y: area.y }) {
                cell.set_char('─').set_style(border_style);
            }
        }

        let Some(node_idx) = self.app.active_selected_node() else {
            let msg = "No selection";
            let x = area.x + 2;
            let y = area.y + 1;
            if y < area.y + area.height {
                buf.set_string(x, y, msg, dim_style);
            }
            return;
        };

        let node = self.app.tree.node(node_idx);
        let full_path = self.app.tree.full_path(node_idx);
        let path_str = full_path.to_string_lossy();

        let kind_str = match node.kind {
            NodeKind::File => "File",
            NodeKind::Directory => "Directory",
            NodeKind::Symlink => "Symlink",
        };

        let size_str = if node.kind == NodeKind::Directory {
            let file_count = count_files_recursive(&self.app.tree, node_idx);
            format!("{} ({} bytes, {} files)", format_size(node.size), node.size, file_count)
        } else {
            format!("{} ({} bytes)", format_size(node.size), node.size)
        };

        let modified_str = match node.modified {
            Some(epoch) => format_epoch(epoch),
            None => "Unknown".to_string(),
        };

        let perms_str = if node.readonly { "Read-only" } else { "Read-write" };

        // Percentage of parent
        let parent_size = self.app.tree.node(self.app.zoom_root).size;
        let pct = if parent_size > 0 {
            format!("{:.1}%", (node.size as f64 / parent_size as f64) * 100.0)
        } else {
            "—".to_string()
        };

        // Render as a horizontal layout to fit in a few rows
        // Row 1: path
        let y1 = area.y + 1;
        if y1 < area.y + area.height {
            buf.set_string(area.x + 2, y1, "Path: ", label_style);
            let max_path = (area.width as usize).saturating_sub(10);
            let display_path = if path_str.len() > max_path {
                &path_str[path_str.len() - max_path..]
            } else {
                &path_str
            };
            buf.set_string(area.x + 8, y1, display_path, value_style);
        }

        // Row 2: type, size, modified, permissions — all on one line
        let y2 = area.y + 2;
        if y2 < area.y + area.height {
            let mut x = area.x + 2;
            let fields: Vec<(&str, &str)> = vec![
                ("Type: ", kind_str),
                ("  Size: ", &size_str),
                ("  Pct: ", &pct),
                ("  Modified: ", &modified_str),
                ("  Perms: ", perms_str),
            ];

            for (label, value) in &fields {
                if x + (label.len() + value.len()) as u16 > area.x + area.width {
                    break;
                }
                buf.set_string(x, y2, label, label_style);
                x += label.len() as u16;
                buf.set_string(x, y2, value, value_style);
                x += value.len() as u16;
            }
        }
    }
}

fn count_files_recursive(tree: &crate::tree::FileTree, node: usize) -> usize {
    let n = tree.node(node);
    if n.kind != NodeKind::Directory {
        return 1;
    }
    let mut count = 0;
    for &child in &n.children {
        count += count_files_recursive(tree, child);
    }
    count
}

fn format_epoch(epoch: u64) -> String {
    // Simple date formatting without pulling in chrono
    // Calculate from unix epoch
    let secs_per_min = 60u64;
    let secs_per_hour = 3600u64;
    let secs_per_day = 86400u64;

    let days = epoch / secs_per_day;
    let time_of_day = epoch % secs_per_day;
    let hours = time_of_day / secs_per_hour;
    let minutes = (time_of_day % secs_per_hour) / secs_per_min;

    // Convert days since epoch to Y/M/D
    // Simple algorithm for dates after 1970
    let (year, month, day) = days_to_ymd(days);

    format!("{:04}-{:02}-{:02} {:02}:{:02}", year, month, day, hours, minutes)
}

fn days_to_ymd(mut days: u64) -> (u64, u64, u64) {
    let mut year = 1970u64;
    loop {
        let days_in_year = if is_leap(year) { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }

    let leap = is_leap(year);
    let month_days: [u64; 12] = [
        31,
        if leap { 29 } else { 28 },
        31, 30, 31, 30, 31, 31, 30, 31, 30, 31,
    ];

    let mut month = 1u64;
    for &md in &month_days {
        if days < md {
            break;
        }
        days -= md;
        month += 1;
    }

    (year, month, days + 1)
}

fn is_leap(year: u64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}
