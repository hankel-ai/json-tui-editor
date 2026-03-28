# JSON TUI Editor

A terminal-based JSON editor built with Rust that provides an interactive tree view for editing JSON files.

## Features

- **Tree Navigation**: Navigate through JSON structure with arrow keys
- **Expand/Collapse**: Show/hide nested objects and arrays
- **Edit Values**: Press Enter to edit any primitive value (string, number, boolean, null)
- **Delete Nodes**: Remove individual nodes from the tree
- **JSON Validation**: Validates JSON before saving to prevent corruption
- **Visual Feedback**: Clear hierarchy with indentation and expand/collapse indicators

## Installation

### Prerequisites

You need to have Rust installed on your system. If you don't have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Also ensure you have a C compiler installed:

**Ubuntu/Debian:**
```bash
sudo apt-get install build-essential
```

**macOS:**
```bash
xcode-select --install
```

**Windows:**
Install Visual Studio Build Tools or use WSL2

### Build

```bash
cd json-tui-editor
cargo build --release
```

The binary will be at: `target/release/json-tui-editor`

## Usage

### Open a JSON file:
```bash
./json-tui-editor path/to/file.json
```

### Create a new empty JSON file:
```bash
./json-tui-editor
```

## Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `↑/↓` | Navigate up/down |
| `←/→` | Collapse/Expand current node |
| `Enter` | Edit current value |
| `Space` | Toggle expand/collapse |
| `d` or `Delete` | Delete current node |
| `Ctrl+S` | Save file |
| `n` | Expand all nodes |
| `m` | Collapse all nodes |
| `q` or `Esc` | Quit (prompts to save if modified) |

## Editing Values

When editing a value:
- **String**: Enter the text (without quotes)
- **Number**: Enter digits (e.g., `42` or `3.14`)
- **Boolean**: Enter `true` or `false`
- **Null**: Enter `null`
- **Object/Array**: Enter valid JSON (e.g., `{"key": "value"}` or `[1, 2, 3]`)

Press `Enter` to confirm or `Esc` to cancel.

## JSON Validation

The editor validates JSON at multiple stages:
1. Before applying edits to individual values
2. Before saving to file
3. Displays errors if validation fails

This ensures your JSON file will never be corrupted.

## Architecture

- **main.rs**: Application entry point, event handling, main loop
- **json_tree.rs**: JSON tree data structure, node operations
- **ui.rs**: Terminal UI rendering with ratatui

## Dependencies

- `ratatui`: Terminal UI framework
- `crossterm`: Cross-platform terminal control
- `serde_json`: JSON serialization/deserialization
- `anyhow`: Error handling

## License

MIT
