pub mod command;
pub mod detail_pane;
pub mod dialog;
pub mod status_bar;
pub mod tree_panel;
pub mod treemap;

use crate::app::{App, AppMode};
use ratatui::prelude::*;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();

    let mut constraints = vec![
        Constraint::Length(1), // breadcrumbs
        Constraint::Min(3),   // treemap
    ];
    if app.show_detail_pane {
        constraints.push(Constraint::Length(3)); // detail pane (border + 2 rows)
    }
    constraints.push(Constraint::Length(1)); // status bar
    constraints.push(Constraint::Length(1)); // nav hints

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let breadcrumb_area = chunks[0];
    let treemap_area = chunks[1];
    let mut next = 2;

    let detail_area = if app.show_detail_pane {
        let a = chunks[next];
        next += 1;
        Some(a)
    } else {
        None
    };
    let status_area = chunks[next];
    let hints_area = chunks[next + 1];

    draw_breadcrumbs(frame, app, breadcrumb_area);

    if app.show_tree_panel {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(treemap_area);

        let tp = main_chunks[0];
        let tm = main_chunks[1];
        app.tree_panel_area = Some((tp.x, tp.y, tp.width, tp.height));
        app.treemap_area = Some((tm.x, tm.y, tm.width, tm.height));

        // Compute tree scroll offset for mouse hit-testing
        let visible_rows = (tp.height as usize).saturating_sub(1);
        app.tree_scroll_offset = if app.tree_cursor >= visible_rows {
            app.tree_cursor - visible_rows + 1
        } else {
            0
        };

        tree_panel::TreePanelWidget::new(app).render(main_chunks[0], frame.buffer_mut());
        treemap::TreemapWidget::new(app).render(main_chunks[1], frame.buffer_mut());
    } else {
        app.tree_panel_area = None;
        app.treemap_area = Some((treemap_area.x, treemap_area.y, treemap_area.width, treemap_area.height));
        treemap::TreemapWidget::new(app).render(treemap_area, frame.buffer_mut());
    }

    if let Some(detail_area) = detail_area {
        detail_pane::DetailPaneWidget::new(app).render(detail_area, frame.buffer_mut());
    }

    status_bar::StatusBarWidget::new(app).render(status_area, frame.buffer_mut());
    draw_nav_hints(frame, app, hints_area);

    match &app.mode {
        AppMode::Command(text) => draw_command_bar(frame, ":", text, area),
        AppMode::Search(text) => draw_command_bar(frame, "/", text, area),
        AppMode::Help => dialog::draw_help_overlay(frame, area),
        AppMode::Detail => {
            if let Some(idx) = app.active_selected_node() {
                dialog::draw_detail_overlay(frame, app, idx, area);
            }
        }
        AppMode::Confirm(action) => dialog::draw_confirm_dialog(frame, app, action, area),
        AppMode::Normal => {}
    }
}

fn draw_breadcrumbs(frame: &mut Frame, app: &App, area: Rect) {
    let crumbs = app.breadcrumbs();
    let style = Style::default().bg(Color::Rgb(40, 40, 40)).fg(Color::White);
    let sep_style = Style::default().bg(Color::Rgb(40, 40, 40)).fg(Color::DarkGray);

    for x in area.x..area.x + area.width {
        if let Some(cell) = frame.buffer_mut().cell_mut(Position { x, y: area.y }) {
            cell.set_char(' ').set_style(style);
        }
    }

    let mut x = area.x + 1;
    for (i, node_idx) in crumbs.iter().enumerate() {
        if i > 0 {
            if x < area.x + area.width {
                frame.buffer_mut().set_string(x, area.y, " > ", sep_style);
                x += 3;
            }
        }

        let name = app.tree.node(*node_idx).name.to_string_lossy().to_string();

        let num_style = Style::default().bg(Color::Rgb(40, 40, 40)).fg(Color::Yellow);
        if x < area.x + area.width {
            let num = format!("{}", i);
            frame.buffer_mut().set_string(x, area.y, &num, num_style);
            x += num.len() as u16;
        }
        if x < area.x + area.width {
            frame.buffer_mut().set_string(x, area.y, ":", sep_style);
            x += 1;
        }
        if x < area.x + area.width {
            let max_len = (area.x + area.width - x) as usize;
            let display = if name.len() > max_len {
                &name[..max_len]
            } else {
                &name
            };
            frame.buffer_mut().set_string(x, area.y, display, style);
            x += display.len() as u16;
        }
    }
}

fn draw_nav_hints(frame: &mut Frame, app: &App, area: Rect) {
    let bg = Style::default().bg(Color::Rgb(30, 30, 30));
    let key_style = Style::default().fg(Color::Yellow).bg(Color::Rgb(30, 30, 30)).add_modifier(Modifier::BOLD);
    let desc_style = Style::default().fg(Color::DarkGray).bg(Color::Rgb(30, 30, 30));

    // Fill background
    for x in area.x..area.x + area.width {
        if let Some(cell) = frame.buffer_mut().cell_mut(Position { x, y: area.y }) {
            cell.set_char(' ').set_style(bg);
        }
    }

    let can_go_back = app.zoom_root != app.tree.root();
    let sel_is_dir = app.active_selected_node()
        .map(|n| app.tree.node(n).kind == crate::tree::NodeKind::Directory)
        .unwrap_or(false);

    let mut hints: Vec<(&str, &str)> = Vec::new();

    let pane_label = match app.active_pane {
        crate::app::ActivePane::Treemap => "Map",
        crate::app::ActivePane::TreePanel => "Tree",
    };
    hints.push((pane_label, ""));

    hints.push(("↑↓", "navigate"));
    if sel_is_dir {
        hints.push(("Enter", "open"));
    }
    if can_go_back {
        hints.push(("Bksp", "back"));
    }
    hints.push(("Space", "open"));
    hints.push(("y", "yank"));
    hints.push(("d", "del"));
    hints.push(("x", "mark"));
    if app.show_tree_panel {
        hints.push(("t", "types"));
    }
    hints.push(("Tab", "switch"));
    if app.show_tree_panel {
        hints.push(("Esc", "close"));
    }
    hints.push(("?", "help"));
    hints.push(("q", "quit"));

    let mut x = area.x + 1;
    for (i, (key, desc)) in hints.iter().enumerate() {
        if i > 0 {
            if x < area.x + area.width {
                frame.buffer_mut().set_string(x, area.y, " ", desc_style);
                x += 1;
            }
        }
        let key_len = key.len() as u16;
        let desc_len = desc.len() as u16;
        if x + key_len + 1 + desc_len > area.x + area.width {
            break;
        }
        frame.buffer_mut().set_string(x, area.y, key, key_style);
        x += key_len;
        frame.buffer_mut().set_string(x, area.y, " ", desc_style);
        x += 1;
        frame.buffer_mut().set_string(x, area.y, desc, desc_style);
        x += desc_len;
    }
}

fn draw_command_bar(frame: &mut Frame, prefix: &str, text: &str, area: Rect) {
    let y = area.y + area.height - 1;
    let style = Style::default().bg(Color::Black).fg(Color::White);

    for x in area.x..area.x + area.width {
        if let Some(cell) = frame.buffer_mut().cell_mut(Position { x, y }) {
            cell.set_char(' ').set_style(style);
        }
    }

    let display = format!("{}{}", prefix, text);
    frame.buffer_mut().set_string(area.x, y, &display, style);
}
