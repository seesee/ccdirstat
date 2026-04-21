# ccdirstat

A fast, cross-platform TUI disk usage analyzer with treemap visualization, inspired by WinDirStat.

## Features

- **Treemap visualization** using Unicode half-block characters for double vertical resolution
- **Progressive scanning** with parallel filesystem traversal (all CPU cores)
- **Interactive navigation** between treemap blocks and a collapsible directory tree
- **File operations** - delete (trash or permanent), move, open in default app, copy path
- **Hard link deduplication** - files with multiple links counted once
- **Actual disk usage** - reports allocated blocks, not logical file size
- **Mouse support** - click to select, double-click to zoom, scroll to navigate
- **Cross-platform** - macOS, Linux, Windows

## Install

```sh
cargo install ccdirstat
```

## Usage

```sh
ccdirstat [OPTIONS] [PATH]
```

### Arguments

- `PATH` - Directory to scan (defaults to current directory)

### Options

- `-d, --max-depth <N>` - Limit scan depth
- `--no-trash` - Always permanently delete (skip trash)
- `--exclude <PATTERN>` - Glob patterns to exclude from scan

## Keyboard Shortcuts

| Key | Action |
|-----|--------|
| Arrow keys / `hjkl` | Navigate between blocks |
| `Enter` | Zoom into directory / expand in tree |
| `Backspace` / `u` | Zoom out |
| `Space` / `o` | Open file or enter directory |
| `Tab` | Switch between treemap and tree panel |
| `Esc` | Close tree panel |
| `c` | Collapse/expand directory in tree |
| `C` | Recursively collapse/expand |
| `d` | Delete (move to trash) |
| `D` | Permanent delete |
| `m` | Move to another location |
| `y` | Copy path to clipboard |
| `x` | Mark/unmark for batch operations |
| `i` | Toggle detail pane |
| `?` | Help |
| `q` | Quit |

## Mouse

- **Click** - Select item
- **Double-click** - Zoom into directory / open file
- **Scroll** - Navigate tree panel or treemap

## License

MIT
