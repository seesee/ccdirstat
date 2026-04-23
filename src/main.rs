use clap::Parser;
use crossterm::{
    event::{self, Event, KeyEventKind, MouseButton, MouseEventKind, EnableMouseCapture, DisableMouseCapture},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::prelude::*;
use std::io::stdout;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ccdirstat::app::{App, AppMode, ConfirmAction};
use ccdirstat::input::{key_to_action, Action};
use ccdirstat::operations;
use ccdirstat::platform;

#[derive(Parser)]
#[command(name = "ccdirstat", about = "TUI disk usage analyzer with treemap visualization")]
struct Cli {
    #[arg(default_value = ".")]
    path: PathBuf,

    #[arg(short = 'd', long)]
    max_depth: Option<usize>,

    #[arg(long)]
    no_trash: bool,

    #[arg(long, num_args = 1..)]
    exclude: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let path = cli.path.canonicalize().unwrap_or(cli.path);

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    stdout().execute(EnableMouseCapture)?;

    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    let mut app = App::new(path, cli.exclude, cli.max_depth, cli.no_trash);

    let result = run_loop(&mut terminal, &mut app);

    stdout().execute(DisableMouseCapture)?;
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut App,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut needs_redraw = true;
    let mut last_redraw = Instant::now();
    let scan_redraw_interval = Duration::from_millis(250);
    let mut last_click: Option<(Instant, u16, u16)> = None;
    let double_click_threshold = Duration::from_millis(400);

    loop {
        if app.should_quit {
            return Ok(());
        }

        let was_scanning = app.scanning;
        app.process_scan_messages();

        // Trigger redraw when scan completes
        if was_scanning && !app.scanning {
            needs_redraw = true;
        }

        // During scanning, redraw at most every 250ms when new data arrives
        if app.scanning && app.layout_dirty {
            if last_redraw.elapsed() >= scan_redraw_interval {
                needs_redraw = true;
            }
        }

        if needs_redraw {
            terminal.draw(|frame| {
                let area = frame.area();
                let chrome_rows = 3 + if app.show_detail_pane { 3 } else { 0 };
                let treemap_height = (area.height.saturating_sub(chrome_rows)) as f64 * 2.0;
                let treemap_width = if app.show_tree_panel {
                    (area.width as f64 * 0.7).floor()
                } else {
                    area.width as f64
                };

                app.update_layout(treemap_width, treemap_height);
                ccdirstat::ui::draw(frame, app);
            })?;
            needs_redraw = false;
            last_redraw = Instant::now();
        }

        // Poll with longer timeout when idle (not scanning, nothing pending)
        let poll_timeout = if app.scanning {
            Duration::from_millis(50)
        } else {
            Duration::from_millis(200)
        };

        if event::poll(poll_timeout)? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind != KeyEventKind::Press {
                        continue;
                    }

                    let in_command = matches!(
                        app.mode,
                        AppMode::Command(_) | AppMode::Search(_) | AppMode::Confirm(_)
                    );
                    let action = key_to_action(key, in_command);
                    handle_action(app, action);
                    needs_redraw = true;
                }
                Event::Mouse(mouse) => {
                    if !matches!(app.mode, AppMode::Normal) {
                        continue;
                    }
                    match mouse.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            let now = Instant::now();
                            let is_double = last_click.map(|(t, c, r)| {
                                now.duration_since(t) < double_click_threshold
                                    && c == mouse.column && r == mouse.row
                            }).unwrap_or(false);

                            if is_double {
                                // Double-click: select then zoom/open
                                app.handle_mouse_click(mouse.column, mouse.row);
                                if let Some(idx) = app.active_selected_node() {
                                    let kind = app.tree.node(idx).kind;
                                    if kind == ccdirstat::tree::NodeKind::Directory {
                                        app.selected = Some(idx);
                                        app.zoom_in();
                                    } else {
                                        let path = app.tree.full_path(idx);
                                        match platform::open_in_default(&path) {
                                            Ok(_) => app.status_message = Some(format!(
                                                "Opened {}", app.tree.node(idx).name.to_string_lossy()
                                            )),
                                            Err(e) => app.status_message = Some(format!("Cannot open: {}", e)),
                                        }
                                    }
                                }
                                last_click = None;
                            } else {
                                // Single click: select
                                app.handle_mouse_click(mouse.column, mouse.row);
                                last_click = Some((now, mouse.column, mouse.row));
                            }
                            needs_redraw = true;
                        }
                        MouseEventKind::ScrollUp => {
                            match app.active_pane {
                                ccdirstat::app::ActivePane::TreePanel => match app.tree_view_mode {
                                    ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(-3),
                                    ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(-3),
                                },
                                ccdirstat::app::ActivePane::Treemap => app.move_selection(0, -1),
                            }
                            needs_redraw = true;
                        }
                        MouseEventKind::ScrollDown => {
                            match app.active_pane {
                                ccdirstat::app::ActivePane::TreePanel => match app.tree_view_mode {
                                    ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(3),
                                    ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(3),
                                },
                                ccdirstat::app::ActivePane::Treemap => app.move_selection(0, 1),
                            }
                            needs_redraw = true;
                        }
                        _ => {}
                    }
                }
                Event::Resize(_, _) => {
                    needs_redraw = true;
                    app.force_layout_update();
                }
                _ => {}
            }
        }
    }
}

fn handle_action(app: &mut App, action: Action) {
    // Clear status message on any keypress
    if !matches!(action, Action::None) {
        app.status_message = None;
    }

    match &app.mode {
        AppMode::Normal => handle_normal_action(app, action),
        AppMode::Command(_) => handle_command_action(app, action),
        AppMode::Search(_) => handle_search_action(app, action),
        AppMode::Confirm(_) => handle_confirm_action(app, action),
        AppMode::Help => {
            if matches!(action, Action::Quit | Action::Cancel | Action::ShowHelp) {
                app.mode = AppMode::Normal;
            }
        }
        AppMode::Detail => {
            if matches!(action, Action::Cancel | Action::ShowDetail | Action::Quit) {
                app.mode = AppMode::Normal;
            }
        }
    }
}

fn handle_normal_action(app: &mut App, action: Action) {
    use ccdirstat::app::ActivePane;

    match action {
        Action::Quit => app.should_quit = true,
        Action::MoveUp => match app.active_pane {
            ActivePane::Treemap => app.move_selection(0, -1),
            ActivePane::TreePanel => match app.tree_view_mode {
                ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(-1),
                ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(-1),
            },
        },
        Action::MoveDown => match app.active_pane {
            ActivePane::Treemap => app.move_selection(0, 1),
            ActivePane::TreePanel => match app.tree_view_mode {
                ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(1),
                ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(1),
            },
        },
        Action::MoveLeft => match app.active_pane {
            ActivePane::Treemap => app.move_selection(-1, 0),
            ActivePane::TreePanel => match app.tree_view_mode {
                ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(-1),
                ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(-1),
            },
        },
        Action::MoveRight => match app.active_pane {
            ActivePane::Treemap => app.move_selection(1, 0),
            ActivePane::TreePanel => match app.tree_view_mode {
                ccdirstat::app::TreeViewMode::Directory => app.move_tree_cursor(1),
                ccdirstat::app::TreeViewMode::FileTypes => app.move_type_cursor(1),
            },
        },
        Action::ZoomIn => {
            if app.active_pane == ActivePane::TreePanel {
                match app.tree_view_mode {
                    ccdirstat::app::TreeViewMode::Directory => app.toggle_collapse(),
                    ccdirstat::app::TreeViewMode::FileTypes => app.toggle_type_category(),
                }
            } else {
                app.zoom_in();
            }
        }
        Action::ZoomOut => app.zoom_out(),
        Action::Cancel => {
            // Esc: close tree panel if open, otherwise do nothing in Normal mode
            if app.show_tree_panel {
                app.show_tree_panel = false;
                app.active_pane = ActivePane::Treemap;
                app.force_layout_update();
            }
        }
        Action::ToggleTreePanel => {
            if !app.show_tree_panel {
                app.show_tree_panel = true;
                app.active_pane = ActivePane::TreePanel;
            } else if app.active_pane == ActivePane::TreePanel {
                app.active_pane = ActivePane::Treemap;
            } else {
                app.active_pane = ActivePane::TreePanel;
            }
            app.force_layout_update();
        }
        Action::ToggleMark => app.toggle_mark(),
        Action::ToggleTypeView => app.toggle_tree_view_mode(),
        Action::ToggleCollapse => app.toggle_collapse(),
        Action::ToggleCollapseRecursive => app.toggle_collapse_recursive(),
        Action::Delete => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::TrashItems(targets));
            }
        }
        Action::PermanentDelete => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::PermanentDelete(targets, String::new()));
            }
        }
        Action::Move => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::MoveItems(targets, String::new()));
            }
        }
        Action::Open => {
            if let Some(idx) = app.active_selected_node() {
                let node = app.tree.node(idx);
                if node.kind == ccdirstat::tree::NodeKind::Directory {
                    // When in tree panel, zoom into the selected directory
                    app.selected = Some(idx);
                    app.zoom_in();
                } else {
                    let path = app.tree.full_path(idx);
                    match platform::open_in_default(&path) {
                        Ok(_) => app.status_message = Some(format!("Opened {}", node.name.to_string_lossy())),
                        Err(e) => app.status_message = Some(format!("Cannot open: {}", e)),
                    }
                }
            }
        }
        Action::YankPath => {
            if let Some(idx) = app.active_selected_node() {
                let path = app.tree.full_path(idx);
                operations::copy_path_to_clipboard(&path);
                app.status_message = Some("Path copied to clipboard".to_string());
            }
        }
        Action::OpenCommand => app.mode = AppMode::Command(String::new()),
        Action::OpenSearch => app.mode = AppMode::Search(String::new()),
        Action::ShowHelp => app.mode = AppMode::Help,
        Action::ShowDetail => {
            app.show_detail_pane = !app.show_detail_pane;
            app.force_layout_update();
        }
        Action::BreadcrumbJump(n) => app.zoom_to_breadcrumb(n),
        _ => {}
    }
}

fn handle_command_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Command(ref mut s) = app.mode {
                s.push(c);
            }
        }
        Action::Backspace => {
            if let AppMode::Command(ref mut s) = app.mode {
                s.pop();
            }
        }
        Action::Confirm => {
            let cmd = if let AppMode::Command(ref s) = app.mode {
                s.clone()
            } else {
                String::new()
            };
            app.mode = AppMode::Normal;
            execute_command(app, &cmd);
        }
        _ => {}
    }
}

fn handle_search_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Search(ref mut s) = app.mode {
                s.push(c);
            }
        }
        Action::Backspace => {
            if let AppMode::Search(ref mut s) = app.mode {
                s.pop();
            }
        }
        Action::Confirm => {
            app.mode = AppMode::Normal;
        }
        _ => {}
    }
}

fn handle_confirm_action(app: &mut App, action: Action) {
    match action {
        Action::Cancel => app.mode = AppMode::Normal,
        Action::TypeChar(c) => {
            if let AppMode::Confirm(ConfirmAction::PermanentDelete(_, ref mut text)) = app.mode {
                text.push(c);
            } else if let AppMode::Confirm(ConfirmAction::MoveItems(_, ref mut path)) = app.mode {
                path.push(c);
            }
        }
        Action::Backspace => {
            if let AppMode::Confirm(ConfirmAction::PermanentDelete(_, ref mut text)) = app.mode {
                text.pop();
            } else if let AppMode::Confirm(ConfirmAction::MoveItems(_, ref mut path)) = app.mode {
                path.pop();
            }
        }
        Action::Confirm => {
            let old_mode = std::mem::replace(&mut app.mode, AppMode::Normal);
            match old_mode {
                AppMode::Confirm(ConfirmAction::TrashItems(targets)) => {
                    let paths: Vec<_> = targets.iter().map(|&n| app.tree.full_path(n)).collect();
                    match operations::trash_items(&paths) {
                        Ok(_) => {
                            for &n in &targets {
                                app.tree.remove_node(n);
                            }
                            app.marked.clear();
                            app.tree.propagate_sizes();
                            app.force_layout_update();
                            app.status_message = Some("Moved to trash".to_string());
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Error: {}", e));
                        }
                    }
                }
                AppMode::Confirm(ConfirmAction::PermanentDelete(targets, ref text)) => {
                    if text == "yes" {
                        let paths: Vec<_> = targets.iter().map(|&n| app.tree.full_path(n)).collect();
                        match operations::permanent_delete(&paths) {
                            Ok(_) => {
                                for &n in &targets {
                                    app.tree.remove_node(n);
                                }
                                app.marked.clear();
                                app.tree.propagate_sizes();
                                app.force_layout_update();
                                app.status_message = Some("Permanently deleted".to_string());
                            }
                            Err(e) => {
                                app.status_message = Some(format!("Error: {}", e));
                            }
                        }
                    }
                }
                AppMode::Confirm(ConfirmAction::MoveItems(targets, ref dest)) => {
                    let paths: Vec<_> = targets.iter().map(|&n| app.tree.full_path(n)).collect();
                    let dest_path = PathBuf::from(dest.as_str());
                    match operations::move_items(&paths, &dest_path) {
                        Ok(_) => {
                            for &n in &targets {
                                app.tree.remove_node(n);
                            }
                            app.marked.clear();
                            app.tree.propagate_sizes();
                            app.force_layout_update();
                            app.status_message = Some(format!("Moved to {}", dest));
                        }
                        Err(e) => {
                            app.status_message = Some(format!("Error: {}", e));
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn execute_command(app: &mut App, cmd: &str) {
    let parts: Vec<&str> = cmd.trim().splitn(2, ' ').collect();
    match parts.first().copied() {
        Some("delete") => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::TrashItems(targets));
            }
        }
        Some("move") if parts.len() > 1 => {
            let targets = app.action_targets();
            if !targets.is_empty() {
                app.mode = AppMode::Confirm(ConfirmAction::MoveItems(targets, parts[1].to_string()));
            }
        }
        Some("open") => {
            if let Some(idx) = app.selected_node() {
                let path = app.tree.full_path(idx);
                let _ = platform::open_in_default(&path);
            }
        }
        Some("sort") if parts.len() > 1 => {
            app.status_message = Some(format!("Sort by: {}", parts[1]));
        }
        Some("rescan") => {
            app.status_message = Some("Rescan not yet implemented".to_string());
        }
        Some("filter") if parts.len() > 1 => {
            app.status_message = Some(format!("Filter: {}", parts[1]));
        }
        Some("exclude") if parts.len() > 1 => {
            app.exclude_patterns.push(parts[1].to_string());
            app.status_message = Some(format!("Excluding: {}", parts[1]));
        }
        _ => {
            app.status_message = Some(format!("Unknown command: {}", cmd));
        }
    }
}
