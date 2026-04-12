// Dialog overlays — implemented in Task 9
use crate::app::{App, ConfirmAction};
use ratatui::prelude::*;

pub fn draw_help_overlay(_frame: &mut Frame, _area: Rect) {}

pub fn draw_detail_overlay(_frame: &mut Frame, _app: &App, _node_idx: usize, _area: Rect) {}

pub fn draw_confirm_dialog(_frame: &mut Frame, _app: &App, _action: &ConfirmAction, _area: Rect) {}
