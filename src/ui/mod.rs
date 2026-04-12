pub mod command;
pub mod dialog;
pub mod status_bar;
pub mod tree_panel;
pub mod treemap;

use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders};

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let block = Block::default()
        .title("tuidiskstat")
        .borders(Borders::ALL);
    frame.render_widget(block, area);
    let _ = app;
}
