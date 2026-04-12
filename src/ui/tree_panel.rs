// Tree panel widget — implemented in Task 8
use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

pub struct TreePanelWidget<'a> {
    _app: &'a App,
}

impl<'a> TreePanelWidget<'a> {
    pub fn new(app: &'a App) -> Self {
        TreePanelWidget { _app: app }
    }
}

impl<'a> Widget for TreePanelWidget<'a> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {}
}
