use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    ZoomIn,
    ZoomOut,
    ToggleTreePanel,
    ToggleMark,
    Delete,
    PermanentDelete,
    Move,
    Open,
    YankPath,
    OpenCommand,
    OpenSearch,
    ShowHelp,
    ShowDetail,
    BreadcrumbJump(usize),
    ToggleCollapse,
    ToggleCollapseRecursive,
    ToggleTypeView,
    Rescan,
    Confirm,
    Cancel,
    Backspace,
    TypeChar(char),
    None,
}

pub fn key_to_action(key: KeyEvent, in_command_mode: bool) -> Action {
    if in_command_mode {
        return match key.code {
            KeyCode::Esc => Action::Cancel,
            KeyCode::Enter => Action::Confirm,
            KeyCode::Backspace => Action::Backspace,
            KeyCode::Char(c) => Action::TypeChar(c),
            _ => Action::None,
        };
    }

    match key.code {
        KeyCode::Char('q') => Action::Quit,
        KeyCode::Char('k') | KeyCode::Up => Action::MoveUp,
        KeyCode::Char('j') | KeyCode::Down => Action::MoveDown,
        KeyCode::Char('h') | KeyCode::Left => Action::MoveLeft,
        KeyCode::Char('l') | KeyCode::Right => Action::MoveRight,
        KeyCode::Enter => Action::ZoomIn,
        KeyCode::Backspace | KeyCode::Char('u') => Action::ZoomOut,
        KeyCode::Tab => Action::ToggleTreePanel,
        KeyCode::Char(' ') => Action::Open,
        KeyCode::Char('x') => Action::ToggleMark,
        KeyCode::Char('d') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Action::PermanentDelete
            } else {
                Action::Delete
            }
        }
        KeyCode::Char('D') => Action::PermanentDelete,
        KeyCode::Char('m') => Action::Move,
        KeyCode::Char('o') => Action::Open,
        KeyCode::Char('c') => {
            if key.modifiers.contains(KeyModifiers::SHIFT) {
                Action::ToggleCollapseRecursive
            } else {
                Action::ToggleCollapse
            }
        }
        KeyCode::Char('C') => Action::ToggleCollapseRecursive,
        KeyCode::Char('t') => Action::ToggleTypeView,
        KeyCode::Char('y') => Action::YankPath,
        KeyCode::Char(':') => Action::OpenCommand,
        KeyCode::Char('/') => Action::OpenSearch,
        KeyCode::Char('?') => Action::ShowHelp,
        KeyCode::Char('i') => Action::ShowDetail,
        KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
            Action::BreadcrumbJump(c.to_digit(10).unwrap() as usize)
        }
        KeyCode::Esc => Action::Cancel,
        _ => Action::None,
    }
}
