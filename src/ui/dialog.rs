use crate::app::{App, ConfirmAction};
use crate::tree::NodeKind;
use crate::ui::treemap::format_size;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

pub fn draw_help_overlay(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(60, 70, area);
    frame.render_widget(Clear, popup);

    let help_text = vec![
        Line::from(Span::styled(
            "Keyboard Shortcuts",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Navigation",
            Style::default().fg(Color::Cyan),
        )),
        Line::from("  \u{2191}/k \u{2193}/j \u{2190}/h \u{2192}/l   Move highlight"),
        Line::from("  Enter               Zoom into directory"),
        Line::from("  Backspace / u       Zoom out"),
        Line::from("  1-9                 Jump to breadcrumb"),
        Line::from("  Tab                 Toggle tree panel"),
        Line::from(""),
        Line::from(Span::styled("Actions", Style::default().fg(Color::Cyan))),
        Line::from("  Space / o           Open file / enter directory"),
        Line::from("  d                   Delete (trash)"),
        Line::from("  D                   Permanent delete"),
        Line::from("  m                   Move"),
        Line::from("  y                   Copy path to clipboard"),
        Line::from("  x                   Mark/unmark for batch"),
        Line::from(""),
        Line::from(Span::styled("Other", Style::default().fg(Color::Cyan))),
        Line::from("  :                   Command palette"),
        Line::from("  /                   Search"),
        Line::from("  i                   Toggle detail pane"),
        Line::from("  ?                   This help"),
        Line::from("  q                   Quit"),
        Line::from(""),
        Line::from(Span::styled(
            "Press q/Esc/? to close",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let paragraph = Paragraph::new(help_text)
        .block(
            Block::default()
                .title(" Help ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

pub fn draw_detail_overlay(frame: &mut Frame, app: &App, node_idx: usize, area: Rect) {
    let popup = centered_rect(50, 40, area);
    frame.render_widget(Clear, popup);

    let node = app.tree.node(node_idx);
    let full_path = app.tree.full_path(node_idx);

    let kind_str = match node.kind {
        NodeKind::File => "File",
        NodeKind::Directory => "Directory",
        NodeKind::Symlink => "Symlink",
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Path: ", Style::default().fg(Color::Cyan)),
            Span::raw(full_path.to_string_lossy().to_string()),
        ]),
        Line::from(vec![
            Span::styled("Type: ", Style::default().fg(Color::Cyan)),
            Span::raw(kind_str),
        ]),
        Line::from(vec![
            Span::styled("Size: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!(
                "{} ({} bytes)",
                format_size(node.size),
                node.size
            )),
        ]),
    ];

    if node.kind == NodeKind::Directory {
        lines.push(Line::from(vec![
            Span::styled("Children: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{}", node.children.len())),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press Esc/i to close",
        Style::default().fg(Color::DarkGray),
    )));

    let paragraph = Paragraph::new(lines)
        .block(
            Block::default()
                .title(" Detail ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

pub fn draw_confirm_dialog(frame: &mut Frame, app: &App, action: &ConfirmAction, area: Rect) {
    let popup = centered_rect(50, 30, area);
    frame.render_widget(Clear, popup);

    let (title, lines, border_color) = match action {
        ConfirmAction::TrashItems(targets) => {
            let total_size: u64 = targets.iter().map(|&n| app.tree.node(n).size).sum();
            (
                " Confirm Delete ",
                vec![
                    Line::from(format!("Move {} item(s) to trash?", targets.len())),
                    Line::from(format!("Total size: {}", format_size(total_size))),
                    Line::from(""),
                    Line::from(Span::styled(
                        "Press Enter to confirm, Esc to cancel",
                        Style::default().fg(Color::DarkGray),
                    )),
                ],
                Color::Yellow,
            )
        }
        ConfirmAction::PermanentDelete(targets, text) => {
            let total_size: u64 = targets.iter().map(|&n| app.tree.node(n).size).sum();
            (
                " PERMANENT DELETE ",
                vec![
                    Line::from(Span::styled(
                        "\u{26a0} This cannot be undone!",
                        Style::default()
                            .fg(Color::Red)
                            .add_modifier(Modifier::BOLD),
                    )),
                    Line::from(format!(
                        "Permanently delete {} item(s)?",
                        targets.len()
                    )),
                    Line::from(format!("Total size: {}", format_size(total_size))),
                    Line::from(""),
                    Line::from("Type \"yes\" to confirm:"),
                    Line::from(Span::styled(
                        format!("> {}", text),
                        Style::default().fg(Color::Yellow),
                    )),
                ],
                Color::Red,
            )
        }
        ConfirmAction::MoveItems(targets, path) => (
            " Move Items ",
            vec![
                Line::from(format!("Move {} item(s) to:", targets.len())),
                Line::from(""),
                Line::from(Span::styled(
                    format!("> {}", path),
                    Style::default().fg(Color::Yellow),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Press Enter to confirm, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )),
            ],
            Color::Yellow,
        ),
    };

    let paragraph = Paragraph::new(lines)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color)),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
