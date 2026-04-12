use crate::app::App;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct StatusBarWidget<'a> {
    app: &'a App,
}

impl<'a> StatusBarWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        StatusBarWidget { app }
    }
}

impl<'a> Widget for StatusBarWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let style = Style::default().bg(Color::DarkGray).fg(Color::White);

        for x in area.x..area.x + area.width {
            if let Some(cell) = buf.cell_mut(Position { x, y: area.y }) {
                cell.set_char(' ').set_style(style);
            }
        }

        let path = self.app.tree.full_path(self.app.zoom_root);
        let path_str = path.to_string_lossy().to_string();

        let stats = if self.app.scanning {
            format!(
                "Scanning... {} files | {}",
                self.app.tree.file_count(),
                format_size(self.app.tree.total_size())
            )
        } else {
            format!(
                "{} files | {}",
                self.app.tree.file_count(),
                format_size(self.app.tree.total_size())
            )
        };

        let left_text: &str = if let Some(ref msg) = self.app.status_message {
            msg.as_str()
        } else {
            &path_str
        };

        let max_left = (area.width as usize).saturating_sub(stats.len() + 2);
        let truncated_left = if left_text.len() > max_left {
            &left_text[..max_left]
        } else {
            left_text
        };

        buf.set_string(area.x + 1, area.y, truncated_left, style);

        if stats.len() < area.width as usize {
            let stats_x = area.x + area.width - stats.len() as u16 - 1;
            buf.set_string(stats_x, area.y, &stats, style);
        }
    }
}
