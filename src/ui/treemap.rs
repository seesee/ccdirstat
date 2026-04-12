use crate::app::App;
use crate::tree::{NodeKind, ScanState};
use ratatui::prelude::*;
use ratatui::widgets::Widget;

const DEPTH_COLORS: [Color; 8] = [
    Color::Rgb(74, 158, 255),
    Color::Rgb(255, 107, 107),
    Color::Rgb(107, 203, 119),
    Color::Rgb(255, 217, 61),
    Color::Rgb(155, 89, 182),
    Color::Rgb(255, 159, 67),
    Color::Rgb(0, 206, 209),
    Color::Rgb(255, 105, 180),
];

pub struct TreemapWidget<'a> {
    app: &'a App,
}

impl<'a> TreemapWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        TreemapWidget { app }
    }

    /// Assign color based on the rectangle's position in the layout.
    /// Uses the sibling index among the zoom root's children so each
    /// top-level block gets a distinct color. Rects are laid out in
    /// size-sorted order, so cycling through 8 visually distinct colors
    /// ensures no two adjacent rectangles share the same hue.
    fn color_for_rect(&self, rect_index: usize, node_index: usize) -> Color {
        let node = self.app.tree.node(node_index);

        // Use rect_index to pick from the palette — this directly
        // corresponds to layout order, so neighbors get different colors.
        let base = DEPTH_COLORS[rect_index % DEPTH_COLORS.len()];

        // Files get a lighter shade of the assigned color
        if node.kind == NodeKind::File {
            if let Color::Rgb(r, g, b) = base {
                return Color::Rgb(
                    r.saturating_add(40).min(255),
                    g.saturating_add(40).min(255),
                    b.saturating_add(40).min(255),
                );
            }
        }

        base
    }
}

impl<'a> Widget for TreemapWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.app.layout.is_empty() {
            let msg = if self.app.scanning {
                "Scanning..."
            } else {
                "Empty directory"
            };
            let x = area.x + area.width / 2 - msg.len() as u16 / 2;
            let y = area.y + area.height / 2;
            if y < area.y + area.height && x < area.x + area.width {
                buf.set_string(x, y, msg, Style::default().fg(Color::DarkGray));
            }
            return;
        }

        let term_w = area.width as usize;
        let term_h = area.height as usize;
        let pixel_h = term_h * 2;

        // Build pixel grid: each entry is (node_index, color)
        let mut pixels: Vec<Vec<Option<(usize, Color)>>> = vec![vec![None; term_w]; pixel_h];

        for (rect_idx, rect) in self.app.layout.iter().enumerate() {
            let color = self.color_for_rect(rect_idx, rect.node_index);
            let is_selected = self.app.selected == Some(rect.node_index);
            let is_marked = self.app.marked.contains(&rect.node_index);

            let node = self.app.tree.node(rect.node_index);
            let draw_color = if is_selected {
                Color::White
            } else if is_marked {
                Color::Rgb(255, 255, 100)
            } else if node.scan_state != ScanState::Complete {
                if let Color::Rgb(r, g, b) = color {
                    Color::Rgb(r / 2, g / 2, b / 2)
                } else {
                    Color::DarkGray
                }
            } else {
                color
            };

            let px_left = (rect.x + 0.5).floor() as usize;
            let px_top = (rect.y + 0.5).floor() as usize;
            let px_right = ((rect.x + rect.w - 0.5).floor() as usize)
                .min(term_w.saturating_sub(1));
            let px_bottom = ((rect.y + rect.h - 0.5).floor() as usize)
                .min(pixel_h.saturating_sub(1));

            for py in px_top..=px_bottom {
                if py >= pixel_h {
                    break;
                }
                for px in px_left..=px_right {
                    if px >= term_w {
                        break;
                    }
                    pixels[py][px] = Some((rect.node_index, draw_color));
                }
            }
        }

        // Render half-block characters
        for cell_y in 0..term_h {
            let top_py = cell_y * 2;
            let bot_py = cell_y * 2 + 1;

            for cell_x in 0..term_w {
                let top = if top_py < pixel_h {
                    pixels[top_py][cell_x]
                } else {
                    None
                };
                let bot = if bot_py < pixel_h {
                    pixels[bot_py][cell_x]
                } else {
                    None
                };

                let sx = area.x + cell_x as u16;
                let sy = area.y + cell_y as u16;

                if sx >= area.x + area.width || sy >= area.y + area.height {
                    continue;
                }

                let pos = Position { x: sx, y: sy };
                match (top, bot) {
                    (Some((_, tc)), Some((_, bc))) => {
                        if let Some(cell) = buf.cell_mut(pos) {
                            cell.set_char('▀').set_fg(tc).set_bg(bc);
                        }
                    }
                    (Some((_, tc)), None) => {
                        if let Some(cell) = buf.cell_mut(pos) {
                            cell.set_char('▀').set_fg(tc).set_bg(Color::Black);
                        }
                    }
                    (None, Some((_, bc))) => {
                        if let Some(cell) = buf.cell_mut(pos) {
                            cell.set_char('▄').set_fg(bc).set_bg(Color::Black);
                        }
                    }
                    (None, None) => {
                        if let Some(cell) = buf.cell_mut(pos) {
                            cell.set_char(' ').set_bg(Color::Black);
                        }
                    }
                }
            }
        }

        // Render labels on large-enough rectangles
        for (rect_idx, rect) in self.app.layout.iter().enumerate() {
            let node = self.app.tree.node(rect.node_index);
            let label = node.name.to_string_lossy();
            let size_label = format_size(node.size);
            let full_label = format!("{} {}", label, size_label);

            let cell_x = (rect.x).floor() as u16 + area.x + 1;
            let cell_y = (rect.y / 2.0).floor() as u16 + area.y;
            let cell_w = rect.w.floor() as usize;
            let cell_h = (rect.h / 2.0).floor() as usize;

            if cell_w >= 4 && cell_h >= 1 {
                let display_label = if full_label.len() <= cell_w.saturating_sub(2) {
                    full_label
                } else if label.len() <= cell_w.saturating_sub(2) {
                    label.to_string()
                } else if cell_w > 3 {
                    format!("{}…", &label[..cell_w.saturating_sub(3)])
                } else {
                    continue;
                };

                let is_selected = self.app.selected == Some(rect.node_index);
                let style = if is_selected {
                    Style::default().fg(Color::Black).bg(Color::White)
                } else {
                    let bg = self.color_for_rect(rect_idx, rect.node_index);
                    Style::default().fg(Color::Black).bg(bg)
                };

                if cell_y < area.y + area.height && cell_x < area.x + area.width {
                    let max_len = (area.x + area.width - cell_x) as usize;
                    let truncated = if display_label.len() > max_len {
                        &display_label[..max_len]
                    } else {
                        &display_label
                    };
                    buf.set_string(cell_x, cell_y, truncated, style);
                }
            }
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    const TB: u64 = 1024 * GB;

    if bytes >= TB {
        format!("{:.1}T", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.1}G", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1}M", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1}K", bytes as f64 / KB as f64)
    } else {
        format!("{}B", bytes)
    }
}
