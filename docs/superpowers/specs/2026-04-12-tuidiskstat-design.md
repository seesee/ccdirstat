# tuidiskstat — TUI Disk Usage Analyzer

A cross-platform (macOS, Linux, Windows) terminal-based disk usage analyzer inspired by WinDirStat. Single Rust binary, treemap visualization using Unicode half-block characters, progressive live scanning, and interactive file operations.

## Architecture

Monolithic single-binary. All logic in one Rust crate with clean module boundaries. No IPC, no workspace — just a well-structured binary crate.

Key crates: `ratatui` (TUI), `crossterm` (terminal backend), `jwalk` (parallel dir walking), `crossbeam-channel` (scanner-to-UI channel), `trash` (cross-platform trash), `arboard` (clipboard), `clap` (CLI args), `directories` (config paths).

## Data Model & Scanning

### File Tree

Arena-based tree: a flat `Vec<Node>` with index-based parent/child references. No `Rc`/`Arc` pointers.

Each node holds:

- **Name**: `OsString` (file name only — full path reconstructed by walking parent chain)
- **Size**: `u64` bytes
- **Node type**: File, Directory, or Symlink
- **Children**: `Vec<usize>` (indices into the arena)
- **Parent**: `Option<usize>`
- **Scan state**: Pending, Scanning, or Complete (for progressive display)

### Parallel Scanning

`jwalk` walks directories in parallel across a thread pool (typically 4–8 threads). Results stream through a `crossbeam-channel` to the main thread, which inserts nodes into the tree and propagates sizes upward.

```
[jwalk threads] ---> crossbeam-channel ---> [main thread: tree builder + UI]
```

The tree lives exclusively on the main thread — no locking needed. The main thread drains the channel in batches (up to 1000 nodes per tick) to avoid blocking the UI event loop.

Symlinks are not followed (avoids cycles) but are reported with their target path.

### Platform-Specific Behavior

- **Windows**: Skip reparse points, handle `\\?\` long paths
- **macOS**: Skip `.DS_Store` from size counts, handle firmlinks
- **Linux**: Skip `/proc`, `/sys` by default

## Treemap Layout Engine

### Algorithm

Squarified treemap (Bruls, Huizing, van Wijk) — the same algorithm WinDirStat uses. Produces rectangles with aspect ratios close to 1:1.

Steps:
1. Sort children of current directory by size (descending)
2. Recursively partition the available rectangle, choosing horizontal or vertical splits to minimize worst-case aspect ratio
3. Output: flat list of `LayoutRect { x, y, width, height, node_index, depth }`

### Layout Properties

- Recomputed on terminal resize or navigation (zoom in/out) — fast enough (~1ms for thousands of nodes) to run synchronously
- During progressive scan, layout recomputes on a throttled timer (every 200ms) so the treemap fills in as data arrives
- Minimum rectangle size threshold — nodes too small to render are aggregated into an "(other)" block
- Depth-based color assignment: directories at the same depth share a hue, files get a lighter shade of their parent's color

### Terminal Rendering

- Each terminal cell = 1 character wide, 2 "pixels" tall (using `▄▀█` half-block characters)
- `LayoutRect` coordinates mapped onto the terminal grid
- Borders between top-level rectangles drawn with single-pixel lines
- Labels rendered inside rectangles when large enough to fit text

## TUI Layout & Navigation

### Screen States

1. **Fullscreen treemap** (default) — treemap fills the terminal. Thin status bar at the bottom: current path, total size, scan progress %, item count.
2. **Split view** (`Tab` to toggle) — file tree panel on the left (~30% width) with directories showing size + percentage bar. Selecting a directory zooms the treemap on the right.
3. **Detail overlay** (`i`) — popup showing: full path, size, modified date, file count (if dir), permissions.

### Navigation Keys

| Key | Action |
|-----|--------|
| Arrow keys / `hjkl` | Move highlight between treemap rectangles |
| `Enter` | Zoom into directory |
| `Backspace` / `u` | Zoom out one level |
| `1`–`9` | Jump to breadcrumb segment |
| `Tab` | Toggle side tree panel |
| `/` | Search/filter by name |
| `?` | Help overlay |
| `q` | Quit |

Breadcrumb trail at the top of the treemap shows current zoom path.

### Scan Progress UX

- Status bar: `Scanning... 45,231 files | 12.4 GB` (file count and cumulative size shown; no percentage — total is unknown until scan completes)
- Directories still being scanned get a distinct border style (e.g., dashed) to indicate incomplete data
- User can navigate and explore immediately while scan continues in background

## File Operations

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `d` | Delete (move to OS trash) |
| `Shift+D` | Permanent delete (double-confirm) |
| `m` | Move (opens path input with tab-completion) |
| `o` | Open in system default application |
| `y` | Yank (copy) full path to clipboard |
| `Space` | Toggle mark for multi-select |

Marks accumulate across navigation. Actions apply to all marked items, or to the highlighted item if none are marked.

### Command Palette (`:`)

- `:delete`, `:move <path>`, `:open`
- `:sort size|name|date`
- `:filter <pattern>` — glob filter
- `:exclude <pattern>` — hide matching items from view
- `:rescan` — re-scan current directory
- Tab-completion supported

### Safety

- All destructive operations require confirmation: `Delete 3 items totaling 4.2 GB? [y/N]`
- Permanent delete requires typing "yes", not just `y`
- Operations run in a background thread with progress in the status bar
- Tree updates after operations complete (removes deleted nodes, updates sizes)

## Performance

### Scanning

- `jwalk` parallelizes directory traversal and `stat` calls across threads
- On Linux, uses `getdents64` directly for faster directory reads when available
- Symlinks not followed (avoids cycles)

### Memory

- Arena-based tree: one contiguous allocation, no pointer chasing
- ~100–150 bytes per node. 1 million files ≈ 150 MB.
- Store file name only, not full path

### Rendering

- Treemap layout: O(n log n) sort + O(n) partition
- Ratatui's terminal diffing: only changed cells written
- Half-block rendering: direct coordinate-to-character mapping

### Channel Design

Single consumer on the main thread. Drain channel in batches (up to 1000 per tick) to avoid blocking the UI event loop. Throttle treemap relayout to 200ms minimum interval during scanning.

## Module Structure

```
src/
  main.rs           — CLI entry, app setup
  app.rs            — App state, event loop, dispatching
  scanner.rs        — jwalk integration, channel producer
  tree.rs           — Arena-based file tree, node types, size propagation
  treemap.rs        — Squarified layout algorithm
  ui/
    mod.rs          — Top-level render dispatch
    treemap.rs      — Treemap widget (half-block rendering)
    tree_panel.rs   — Side panel file tree widget
    status_bar.rs   — Bottom bar (path, progress, size)
    command.rs      — Command palette widget
    dialog.rs       — Confirmation dialogs, help overlay
  input.rs          — Key event handling, action mapping
  operations.rs     — Delete, move, open, clipboard — background threads
  platform.rs       — Platform-specific path handling, skip rules
```

## CLI Interface

```
tuidiskstat [OPTIONS] [PATH]

Arguments:
  [PATH]  Directory to scan (defaults to current directory)

Options:
  -d, --max-depth <N>   Limit scan depth
  --no-trash             Always permanently delete (skip trash)
  --exclude <PATTERN>    Glob patterns to exclude from scan
```
