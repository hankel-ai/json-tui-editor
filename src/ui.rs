use crate::{App, AppMode};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Text},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn draw_main_ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(f.area());

    // Main content area
    let main_area = chunks[0];
    
    // Status bar
    let status_area = chunks[1];

    draw_json_tree(f, app, main_area);
    draw_status_bar(f, app, status_area);
}

fn draw_json_tree(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(format!(
            "JSON Tree {} {}",
            app.file_path.as_ref().map_or(String::new(), |p| {
                format!("- {}", p.display())
            }),
            if app.tree.is_modified() { "[Modified]" } else { "" }
        ))
        .borders(Borders::ALL);

    let visible_nodes = app.tree.get_visible_nodes();
    
    // Calculate scroll offset to keep selected item visible
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1));
    let visible_height = inner_area.height as usize;
    
    // Get the index of the selected node
    let selected_index = app.tree.get_selected_index();
    let scroll_offset = if selected_index >= visible_height {
        selected_index.saturating_sub(visible_height / 2)
    } else {
        0
    };
    
    // Slice the visible nodes based on scroll offset
    let start_idx = scroll_offset;
    let end_idx = (scroll_offset + visible_height).min(visible_nodes.len());
    let display_nodes = &visible_nodes[start_idx..end_idx];
    
    let items: Vec<ListItem> = display_nodes
        .iter()
        .enumerate()
        .map(|(idx, node)| {
            let actual_idx = start_idx + idx;
            let is_selected = actual_idx == selected_index;

            let indent = " ".repeat(node.depth);
            let expand_icon = if node.has_children() {
                if node.expanded { "▼ " } else { "▶ " }
            } else {
                "  "
            };

            let content = format!("{}{}{}", indent, expand_icon, node.get_display_name());

            let style = if is_selected {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            ListItem::new(content).style(style)
        })
        .collect();

    let list = List::new(items).block(block);
    f.render_widget(list, area);
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let status_text = if matches!(app.mode, AppMode::Normal) {
        "↑↓: Navigate | ←→: Expand/Collapse | Enter: Edit | Space: Toggle | N: Expand All | M: Collapse All | D: Delete | C: Clone | A: Add | K: Edit Key | Ctrl+S: Save | Alt+S: Save As | Ctrl+O: Open | Q: Quit"
    } else {
        ""
    };

    let status = Paragraph::new(status_text)
        .style(Style::default().fg(Color::Cyan))
        .alignment(Alignment::Center);

    f.render_widget(status, area);
}

pub fn draw_edit_dialog(f: &mut Frame, app: &App) {
    let area = centered_rect(70, 30, f.area());
    
    let block = Block::default()
        .title("Edit Value")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Yellow));

    let content = vec![
        Line::from("Current value:"),
        Line::from(""),
        Line::from(app.edit_buffer.clone()),
        Line::from(""),
        Line::from("Press Enter to save, Esc to cancel"),
    ];

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);

    // Calculate cursor position correctly
    // The edit buffer is on the 3rd line inside the dialog (after "Current value:" and empty line)
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1)); // Account for borders
    let cursor_x = inner_area.x + (app.edit_cursor as u16).min(inner_area.width - 1);
    let cursor_y = inner_area.y + 2; // Line 3 (0-indexed: 2)

    // Ensure cursor is within bounds
    if cursor_x < inner_area.x + inner_area.width && cursor_y < inner_area.y + inner_area.height {
        f.set_cursor_position((cursor_x, cursor_y));
    }
}

pub fn draw_edit_key_dialog(f: &mut Frame, app: &App) {
    let area = centered_rect(70, 30, f.area());

    let block = Block::default()
        .title("Edit Key Name")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Cyan));

    let content = vec![
        Line::from("Enter new key name:"),
        Line::from(""),
        Line::from(app.edit_buffer.clone()),
        Line::from(""),
        Line::from("Press Enter to save, Esc to cancel"),
    ];

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);

    // Calculate cursor position correctly
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1));
    let cursor_x = inner_area.x + (app.edit_cursor as u16).min(inner_area.width - 1);
    let cursor_y = inner_area.y + 2;

    // Ensure cursor is within bounds
    if cursor_x < inner_area.x + inner_area.width && cursor_y < inner_area.y + inner_area.height {
        f.set_cursor_position((cursor_x, cursor_y));
    }
}

pub fn draw_save_dialog(f: &mut Frame) {
    let area = centered_rect(60, 25, f.area());

    let block = Block::default()
        .title("Save Changes?")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Yellow));

    let text = Text::from(vec![
        Line::from("The file has been modified."),
        Line::from(""),
        Line::from("Press Y or Enter to save and quit"),
        Line::from("Press A for Save As (save to new file)"),
        Line::from("Press N or Escape to quit without saving"),
    ]);

    let paragraph = Paragraph::new(text).block(block);

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
}

pub fn draw_save_as_dialog(f: &mut Frame, app: &App) {
    let area = centered_rect(70, 30, f.area());
    
    let block = Block::default()
        .title("Save As")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Green));

    let content = vec![
        Line::from("Enter file path:"),
        Line::from(""),
        Line::from(app.save_as_buffer.clone()),
        Line::from(""),
        Line::from("Press Enter to save, Esc to cancel"),
    ];

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);

    // Calculate cursor position correctly
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1));
    let cursor_x = inner_area.x + (app.save_as_cursor as u16).min(inner_area.width - 1);
    let cursor_y = inner_area.y + 2;

    if cursor_x < inner_area.x + inner_area.width && cursor_y < inner_area.y + inner_area.height {
        f.set_cursor_position((cursor_x, cursor_y));
    }
}

pub fn draw_overwrite_dialog(f: &mut Frame, app: &crate::App) {
    let area = centered_rect(60, 25, f.area());

    let block = Block::default()
        .title("File Already Exists")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Red));

    let path_str = app.overwrite_path.as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    let text = Text::from(vec![
        Line::from(format!("The file '{}' already exists.", path_str)),
        Line::from(""),
        Line::from("Press Y or Enter to overwrite"),
        Line::from("Press N or Escape to cancel and return to Save As"),
    ]);

    let paragraph = Paragraph::new(text).block(block);

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
}

pub fn draw_browse_dialog(f: &mut Frame, app: &crate::App) {
    let area = centered_rect(70, 30, f.area());

    let block = Block::default()
        .title("Open File (Enter path)")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Blue));

    let content = vec![
        Line::from("Enter file path:"),
        Line::from(""),
        Line::from(app.browse_buffer.clone()),
        Line::from(""),
        Line::from("Press Enter to open, Esc to cancel"),
    ];

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);

    // Calculate cursor position correctly
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1));
    let cursor_x = inner_area.x + (app.browse_cursor as u16).min(inner_area.width - 1);
    let cursor_y = inner_area.y + 2;

    if cursor_x < inner_area.x + inner_area.width && cursor_y < inner_area.y + inner_area.height {
        f.set_cursor_position((cursor_x, cursor_y));
    }
}

pub fn draw_add_dialog(f: &mut Frame, app: &crate::App) {
    let area = centered_rect(70, 40, f.area());

    let block = Block::default()
        .title("Add New Item")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Magenta));

    let hint_text = match app.add_target {
        crate::AddTarget::NewKey => "Enter key-value as: \"key\": value (e.g., \"name\": \"John\")",
        crate::AddTarget::NewValue => "Enter value (e.g., \"text\", 42, true, null, {..}, [..])",
        crate::AddTarget::Clone => "Enter value to add (or leave empty to clone selected)",
    };

    let content = vec![
        Line::from("Enter value to add:"),
        Line::from(""),
        Line::from(app.add_buffer.clone()),
        Line::from(""),
        Line::from(hint_text),
        Line::from(""),
        Line::from("Examples: \"text\", 42, 3.14, true, false, null, {}, []"),
        Line::from(""),
        Line::from("Press Enter to add, Esc to cancel"),
    ];

    let paragraph = Paragraph::new(content)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);

    // Calculate cursor position correctly
    let inner_area = area.inner(ratatui::layout::Margin::new(1, 1));
    let cursor_x = inner_area.x + (app.add_cursor as u16).min(inner_area.width - 1);
    let cursor_y = inner_area.y + 2;

    if cursor_x < inner_area.x + inner_area.width && cursor_y < inner_area.y + inner_area.height {
        f.set_cursor_position((cursor_x, cursor_y));
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
