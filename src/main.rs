use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Text},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame, Terminal,
};
use serde_json::Value;
use std::io::{self, stdout};
use std::path::PathBuf;

pub mod json_tree;
mod ui;

use json_tree::JsonTree;
use ui::{draw_add_dialog, draw_browse_dialog, draw_edit_dialog, draw_edit_key_dialog, draw_main_ui, draw_overwrite_dialog, draw_save_as_dialog, draw_save_dialog};

#[derive(Debug, Clone, PartialEq)]
pub enum AppMode {
    Normal,
    Editing,      // Editing the value
    EditingKey,   // Editing the key name
    SaveDialog,
    SaveAsDialog,
    OverwriteDialog, // Confirm overwrite of existing file
    BrowseDialog,
    AddDialog,    // New dialog for adding items
    ErrorDialog(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AddTarget {
    NewKey,      // Adding a new key-value pair to an object
    NewValue,    // Adding a new value to an array
    Clone,       // Cloning the current node
}

#[derive(Debug)]
pub struct App {
    pub tree: JsonTree,
    pub mode: AppMode,
    pub edit_buffer: String,
    pub edit_cursor: usize,
    pub file_path: Option<PathBuf>,
    pub scroll_offset: usize,
    pub error_message: Option<String>,
    pub save_as_buffer: String,
    pub save_as_cursor: usize,
    pub browse_buffer: String,
    pub browse_cursor: usize,
    pub exit_after_save_as: bool,
    pub add_buffer: String,
    pub add_cursor: usize,
    pub add_target: AddTarget, // What we're adding (key or value)
    pub original_trailing: String, // Trailing content after JSON (preserved on save)
    pub overwrite_path: Option<PathBuf>, // Path waiting for overwrite confirmation
}

impl App {
    pub fn new(value: Value, file_path: Option<PathBuf>) -> Self {
        let tree = JsonTree::new(value);
        Self {
            tree,
            mode: AppMode::Normal,
            edit_buffer: String::new(),
            edit_cursor: 0,
            file_path,
            scroll_offset: 0,
            error_message: None,
            save_as_buffer: String::new(),
            save_as_cursor: 0,
            browse_buffer: String::new(),
            browse_cursor: 0,
            exit_after_save_as: false,
            add_buffer: String::new(),
            add_cursor: 0,
            add_target: AddTarget::NewKey,
            original_trailing: String::new(),
            overwrite_path: None,
        }
    }

    pub fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        loop {
            terminal.draw(|f| self.draw(f))?;

            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match self.mode {
                        AppMode::Normal => {
                            if self.handle_normal_key(key).unwrap_or(false) {
                                return Ok(());
                            }
                        }
                AppMode::Editing => {
                    self.handle_edit_key(key);
                }
                AppMode::EditingKey => {
                    self.handle_edit_key_key(key)?;
                }
                        AppMode::SaveDialog => {
                            if self.handle_save_key(key).unwrap_or(false) {
                                return Ok(());
                            }
                        }
                AppMode::SaveAsDialog => {
                    if self.handle_save_as_key(key).unwrap_or(false) {
                        return Ok(());
                    }
                }
                AppMode::BrowseDialog => {
                    self.handle_browse_key(key);
                }
                AppMode::AddDialog => {
                    self.handle_add_key(key)?;
                }
                AppMode::OverwriteDialog => {
                    if self.handle_overwrite_key(key)? {
                        return Ok(());
                    }
                }
                AppMode::ErrorDialog(_) => {
                    self.mode = AppMode::Normal;
                    self.error_message = None;
                }
                    }
                }
            }
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                if self.tree.is_modified() {
                    self.mode = AppMode::SaveDialog;
                    return Ok(false);
                }
                return Ok(true);
            }
            KeyCode::Up => self.tree.move_up(),
            KeyCode::Down => self.tree.move_down(),
            KeyCode::Left => self.tree.collapse_current(),
            KeyCode::Right => self.tree.expand_current(),
            KeyCode::Enter => self.start_editing(),
            KeyCode::Char(' ') => self.tree.toggle_current(),
            KeyCode::Char('d') | KeyCode::Delete => {
                self.tree.delete_current();
            }
            KeyCode::Char('c') => {
                // Clone current node
                self.tree.clone_current();
            }
            KeyCode::Char('a') => {
                // Add new item - only if current node is array or object
                if self.tree.can_add_child() {
                    self.start_add_dialog();
                }
            }
            KeyCode::Char('s') => {
                if key.modifiers.contains(event::KeyModifiers::CONTROL) {
                    self.save_file()?;
                } else if key.modifiers.contains(event::KeyModifiers::ALT) {
                    self.start_save_as();
                }
            }
            KeyCode::Char('o') => {
                if key.modifiers.contains(event::KeyModifiers::CONTROL) {
                    self.start_browse()?;
                }
            }
            KeyCode::Char('n') => self.tree.expand_all(),
            KeyCode::Char('m') => self.tree.collapse_all(),
            KeyCode::Char('k') => {
                // Edit key name (only if parent is an object)
                if self.tree.can_edit_key() {
                    self.start_editing_key();
                }
            }
            _ => {}
        }
        Ok(false)
    }

    fn start_editing_key(&mut self) {
        if let Some(key) = self.tree.get_selected_key() {
            self.edit_buffer = key;
            self.edit_cursor = self.edit_buffer.len();
            self.mode = AppMode::EditingKey;
        }
    }

    fn apply_key_edit(&mut self) -> Result<()> {
        let new_key = self.edit_buffer.trim().to_string();
        if new_key.is_empty() {
            return Err(anyhow::anyhow!("Key cannot be empty"));
        }
        self.tree.update_selected_key(new_key)?;
        self.mode = AppMode::Normal;
        self.edit_buffer.clear();
        Ok(())
    }

    fn handle_edit_key_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.edit_buffer.clear();
            }
            KeyCode::Enter => {
                if let Err(e) = self.apply_key_edit() {
                    self.mode = AppMode::ErrorDialog(format!("Invalid key: {}", e));
                }
            }
            KeyCode::Char(c) => {
                self.edit_buffer.insert(self.edit_cursor, c);
                self.edit_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.edit_cursor > 0 {
                    self.edit_cursor -= 1;
                    self.edit_buffer.remove(self.edit_cursor);
                }
            }
            KeyCode::Delete => {
                if self.edit_cursor < self.edit_buffer.len() {
                    self.edit_buffer.remove(self.edit_cursor);
                }
            }
            KeyCode::Left => {
                if self.edit_cursor > 0 {
                    self.edit_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.edit_cursor < self.edit_buffer.len() {
                    self.edit_cursor += 1;
                }
            }
            KeyCode::Home => self.edit_cursor = 0,
            KeyCode::End => self.edit_cursor = self.edit_buffer.len(),
            _ => {}
        }
        Ok(())
    }

    fn handle_edit_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.edit_buffer.clear();
            }
            KeyCode::Enter => {
                if let Err(e) = self.apply_edit() {
                    self.error_message = Some(format!("Invalid JSON: {}", e));
                    self.mode = AppMode::ErrorDialog(format!("Invalid JSON: {}", e));
                }
            }
            KeyCode::Char(c) => {
                self.edit_buffer.insert(self.edit_cursor, c);
                self.edit_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.edit_cursor > 0 {
                    self.edit_cursor -= 1;
                    self.edit_buffer.remove(self.edit_cursor);
                }
            }
            KeyCode::Delete => {
                if self.edit_cursor < self.edit_buffer.len() {
                    self.edit_buffer.remove(self.edit_cursor);
                }
            }
            KeyCode::Left => {
                if self.edit_cursor > 0 {
                    self.edit_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.edit_cursor < self.edit_buffer.len() {
                    self.edit_cursor += 1;
                }
            }
            KeyCode::Home => self.edit_cursor = 0,
            KeyCode::End => self.edit_cursor = self.edit_buffer.len(),
            _ => {}
        }
    }

    fn handle_save_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                if let Err(e) = self.save_file() {
                    self.mode = AppMode::ErrorDialog(format!("Save failed: {}", e));
                    return Ok(false);
                }
                return Ok(true);
            }
            KeyCode::Char('a') => {
                // Switch to Save As dialog, but set flag to exit after save
                self.start_save_as_with_exit();
                return Ok(false);
            }
            KeyCode::Char('n') | KeyCode::Esc => return Ok(true),
            _ => {}
        }
        Ok(false)
    }

    fn start_editing(&mut self) {
        if let Some(node) = self.tree.get_selected_node() {
            if node.can_edit_value() {
                self.edit_buffer = node.get_value_string();
                self.edit_cursor = self.edit_buffer.len();
                self.mode = AppMode::Editing;
            }
        }
    }

    fn apply_edit(&mut self) -> Result<()> {
        let new_value = self.parse_edit_value()?;
        self.tree.update_selected_value(new_value)?;
        self.mode = AppMode::Normal;
        self.edit_buffer.clear();
        Ok(())
    }

    fn parse_edit_value(&self) -> Result<Value> {
        let trimmed = self.edit_buffer.trim();
        
        // Try parsing as various types
        if trimmed == "null" {
            return Ok(Value::Null);
        }
        
        if trimmed == "true" {
            return Ok(Value::Bool(true));
        }
        
        if trimmed == "false" {
            return Ok(Value::Bool(false));
        }
        
        // Try integer first, then float
        if let Ok(n) = trimmed.parse::<i64>() {
            return Ok(Value::Number(serde_json::Number::from(n)));
        }
        
        if let Ok(n) = trimmed.parse::<f64>() {
            return Ok(Value::Number(
                serde_json::Number::from_f64(n).unwrap_or_else(|| serde_json::Number::from(0))
            ));
        }
        
        // Try JSON object/array
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return serde_json::from_str(trimmed)
                .map_err(|e| anyhow::anyhow!("Invalid JSON: {}", e));
        }
        
        // Default to string
        Ok(Value::String(trimmed.to_string()))
    }

    fn save_file(&mut self) -> Result<()> {
        let path = match &self.file_path {
            Some(p) => p.clone(),
            None => {
                return Err(anyhow::anyhow!("No file path specified"));
            }
        };

        // Validate and serialize JSON
        let json_value = self.tree.to_json();
        let json_string = serde_json::to_string_pretty(&json_value)?;

        // Validate the serialized output is valid JSON
        serde_json::from_str::<Value>(&json_string)
            .map_err(|e| anyhow::anyhow!("JSON validation failed: {}", e))?;

        // Append original trailing content if any (preserves file endings)
        let content_to_write = if self.original_trailing.is_empty() {
            json_string
        } else {
            format!("{}{}", json_string, self.original_trailing)
        };

        std::fs::write(&path, content_to_write)?;
        self.tree.mark_saved();

        Ok(())
    }

    fn save_as_file(&mut self) -> Result<bool> {
        let path = PathBuf::from(&self.save_as_buffer);

        // Check if file already exists
        if path.exists() {
            // Store the path and show overwrite dialog
            self.overwrite_path = Some(path);
            self.mode = AppMode::OverwriteDialog;
            return Ok(false); // Did not save yet, waiting for confirmation
        }

        // File doesn't exist, proceed with save
        self.perform_save_as(&path)?;

        Ok(true) // Successfully saved
    }

    fn perform_save_as(&mut self, path: &PathBuf) -> Result<()> {
        // Validate and serialize JSON
        let json_value = self.tree.to_json();
        let json_string = serde_json::to_string_pretty(&json_value)?;

        // Validate the serialized output is valid JSON
        serde_json::from_str::<Value>(&json_string)
            .map_err(|e| anyhow::anyhow!("JSON validation failed: {}", e))?;

        // Append original trailing content if any (preserves file endings)
        let content_to_write = if self.original_trailing.is_empty() {
            json_string
        } else {
            format!("{}{}", json_string, self.original_trailing)
        };

        std::fs::write(path, &content_to_write)?;
        self.file_path = Some(path.clone());
        self.tree.mark_saved();
        self.save_as_buffer.clear();
        self.save_as_cursor = 0;

        Ok(())
    }

    fn start_save_as(&mut self) {
        self.save_as_buffer = self.file_path.as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| String::from("new_file.json"));
        self.save_as_cursor = self.save_as_buffer.len();
        self.mode = AppMode::SaveAsDialog;
        self.exit_after_save_as = false;
    }

    fn start_save_as_with_exit(&mut self) {
        self.save_as_buffer = self.file_path.as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| String::from("new_file.json"));
        self.save_as_cursor = self.save_as_buffer.len();
        self.mode = AppMode::SaveAsDialog;
        self.exit_after_save_as = true;
    }
    
    fn start_browse(&mut self) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            use native_dialog::FileDialog;
            let path = FileDialog::new()
                .set_location("~/")
                .add_filter("JSON Files", &["json"])
                .show_open_single_file()?;

            if let Some(path) = path {
                self.load_file(&path)?;
            }
        }
        
    #[cfg(not(target_os = "windows"))]
    {
        // On Linux/WSL, use a text input dialog
        self.browse_buffer = String::from("");
        self.browse_cursor = 0;
        self.mode = AppMode::BrowseDialog;
    }
    Ok(())
    }

    fn load_file(&mut self, path: &std::path::Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let (json_str, trailing) = extract_trailing_content(&content);
        let value: Value = serde_json::from_str(json_str)?;

        self.file_path = Some(path.to_path_buf());
        self.tree = JsonTree::new(value);
        self.original_trailing = trailing;
        self.mode = AppMode::Normal;
        Ok(())
    }
    
    fn handle_browse_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.browse_buffer.clear();
                self.browse_cursor = 0;
            }
            KeyCode::Enter => {
                if !self.browse_buffer.is_empty() {
                    let path = PathBuf::from(&self.browse_buffer);
                    if let Err(e) = self.load_file(&path) {
                        self.mode = AppMode::ErrorDialog(format!("Failed to load file: {}", e));
                    }
                }
            }
            KeyCode::Char(c) => {
                self.browse_buffer.insert(self.browse_cursor, c);
                self.browse_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.browse_cursor > 0 {
                    self.browse_cursor -= 1;
                    self.browse_buffer.remove(self.browse_cursor);
                }
            }
            KeyCode::Delete => {
                if self.browse_cursor < self.browse_buffer.len() {
                    self.browse_buffer.remove(self.browse_cursor);
                }
            }
            KeyCode::Left => {
                if self.browse_cursor > 0 {
                    self.browse_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.browse_cursor < self.browse_buffer.len() {
                    self.browse_cursor += 1;
                }
            }
            KeyCode::Home => self.browse_cursor = 0,
            KeyCode::End => self.browse_cursor = self.browse_buffer.len(),
            _ => {}
        }
    }

    fn start_add_dialog(&mut self) {
        self.add_buffer = String::from("");
        self.add_cursor = 0;
        
        // Determine what we're adding based on current node
        if let Some(node) = self.tree.get_selected_node() {
            self.add_target = match &node.value {
                Value::Object(_) => AddTarget::NewKey,
                Value::Array(_) => AddTarget::NewValue,
                _ => AddTarget::Clone,
            };
        } else {
            self.add_target = AddTarget::NewKey;
        }
        
        self.mode = AppMode::AddDialog;
    }

    fn handle_add_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.add_buffer.clear();
                self.add_cursor = 0;
                return Ok(false);
            }
            KeyCode::Enter => {
                // Parse the input
                let trimmed = self.add_buffer.trim();
                if trimmed.is_empty() {
                    self.mode = AppMode::Normal;
                    return Ok(false);
                }

                if self.add_target == AddTarget::NewKey {
                    // For objects, we need a key and value
                    // Format: "key": value or just value (key will be auto-generated)
                    if let Some(colon_pos) = trimmed.find(':') {
                        let key = trimmed[..colon_pos].trim().to_string();
                        let val_str = trimmed[colon_pos + 1..].trim();
                        let val = self.parse_value(val_str)?;
                        self.tree.add_child(val, Some(key));
                    } else {
                        // Auto-generate a key
                        let val = self.parse_value(trimmed)?;
                        self.tree.add_child(val, None);
                    }
                } else {
                    // For arrays or clone, just parse the value
                    let val = self.parse_value(trimmed)?;
                    self.tree.add_child(val, None);
                }
                
                self.mode = AppMode::Normal;
                self.add_buffer.clear();
                self.add_cursor = 0;
                return Ok(false);
            }
            KeyCode::Char(c) => {
                self.add_buffer.insert(self.add_cursor, c);
                self.add_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.add_cursor > 0 {
                    self.add_cursor -= 1;
                    self.add_buffer.remove(self.add_cursor);
                }
            }
            KeyCode::Delete => {
                if self.add_cursor < self.add_buffer.len() {
                    self.add_buffer.remove(self.add_cursor);
                }
            }
            KeyCode::Left => {
                if self.add_cursor > 0 {
                    self.add_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.add_cursor < self.add_buffer.len() {
                    self.add_cursor += 1;
                }
            }
            KeyCode::Home => self.add_cursor = 0,
            KeyCode::End => self.add_cursor = self.add_buffer.len(),
            _ => {}
        }
        Ok(false)
    }

    fn parse_value(&self, s: &str) -> Result<Value> {
        let trimmed = s.trim();

        // Try parsing as various types
        if trimmed == "null" {
            return Ok(Value::Null);
        }

        if trimmed == "true" {
            return Ok(Value::Bool(true));
        }

        if trimmed == "false" {
            return Ok(Value::Bool(false));
        }

        // Try integer first, then float
        if let Ok(n) = trimmed.parse::<i64>() {
            return Ok(Value::Number(serde_json::Number::from(n)));
        }

        if let Ok(n) = trimmed.parse::<f64>() {
            return Ok(Value::Number(
                serde_json::Number::from_f64(n).unwrap_or_else(|| serde_json::Number::from(0))
            ));
        }

        // Try JSON object/array
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return serde_json::from_str(trimmed)
                .map_err(|e| anyhow::anyhow!("Invalid JSON: {}", e));
        }

        // Default to string (remove quotes if present)
        if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() > 1 {
            return Ok(Value::String(trimmed[1..trimmed.len()-1].to_string()));
        }

        // Default to string
        Ok(Value::String(trimmed.to_string()))
    }

    fn handle_save_as_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.save_as_buffer.clear();
                self.save_as_cursor = 0;
                self.exit_after_save_as = false;
                return Ok(false);
            }
            KeyCode::Enter => {
                match self.save_as_file() {
                    Ok(true) => {
                        // File was successfully saved
                        if self.exit_after_save_as {
                            self.exit_after_save_as = false;
                            return Ok(true); // Exit application
                        } else {
                            self.mode = AppMode::Normal;
                            return Ok(false);
                        }
                    }
                    Ok(false) => {
                        // Overwrite dialog shown, waiting for confirmation
                        // Do nothing here, mode was already changed to OverwriteDialog
                        return Ok(false);
                    }
                    Err(e) => {
                        self.mode = AppMode::ErrorDialog(format!("Save As failed: {}", e));
                        return Ok(false);
                    }
                }
            }
            KeyCode::Char(c) => {
                self.save_as_buffer.insert(self.save_as_cursor, c);
                self.save_as_cursor += 1;
            }
            KeyCode::Backspace => {
                if self.save_as_cursor > 0 {
                    self.save_as_cursor -= 1;
                    self.save_as_buffer.remove(self.save_as_cursor);
                }
            }
            KeyCode::Delete => {
                if self.save_as_cursor < self.save_as_buffer.len() {
                    self.save_as_buffer.remove(self.save_as_cursor);
                }
            }
            KeyCode::Left => {
                if self.save_as_cursor > 0 {
                    self.save_as_cursor -= 1;
                }
            }
            KeyCode::Right => {
                if self.save_as_cursor < self.save_as_buffer.len() {
                    self.save_as_cursor += 1;
                }
            }
            KeyCode::Home => self.save_as_cursor = 0,
            KeyCode::End => self.save_as_cursor = self.save_as_buffer.len(),
            _ => {}
        }
        Ok(false)
    }

    fn handle_overwrite_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                // User confirmed overwrite
                if let Some(path) = self.overwrite_path.take() {
                    if let Err(e) = self.perform_save_as(&path) {
                        self.mode = AppMode::ErrorDialog(format!("Save As failed: {}", e));
                        return Ok(false);
                    }
                    // Check if we should exit after Save As
                    if self.exit_after_save_as {
                        self.exit_after_save_as = false;
                        return Ok(true); // Signal to exit application
                    }
                }
                self.mode = AppMode::Normal;
                return Ok(false);
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                // User cancelled overwrite
                self.overwrite_path = None;
                // Clear the exit flag since we're not exiting
                self.exit_after_save_as = false;
                self.mode = AppMode::SaveAsDialog; // Return to Save As dialog
                return Ok(false);
            }
            _ => {}
        }
        Ok(false)
    }

    fn draw(&self, f: &mut Frame) {
        draw_main_ui(f, self);

        match &self.mode {
            AppMode::Editing => draw_edit_dialog(f, self),
            AppMode::EditingKey => draw_edit_key_dialog(f, self),
            AppMode::SaveDialog => draw_save_dialog(f),
            AppMode::SaveAsDialog => draw_save_as_dialog(f, self),
            AppMode::OverwriteDialog => draw_overwrite_dialog(f, self),
            AppMode::BrowseDialog => draw_browse_dialog(f, self),
            AppMode::AddDialog => draw_add_dialog(f, self),
            AppMode::ErrorDialog(msg) => draw_error_dialog(f, msg),
            _ => {}
        }
    }
}

fn draw_error_dialog(f: &mut Frame, message: &str) {
    let area = centered_rect(60, 20, f.area());
    
    let block = Block::default()
        .title("Error")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Red));
    
    let text = Text::from(vec![
        Line::from(message),
        Line::from(""),
        Line::from("Press any key to continue..."),
    ]);
    
    let paragraph = Paragraph::new(text)
        .block(block)
        .wrap(Wrap { trim: true });
    
    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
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

fn extract_trailing_content(content: &str) -> (&str, String) {
    // Find the end of valid JSON by parsing and tracking position
    // This finds where the JSON structure actually ends
    let trimmed = content.trim_start();
    
    if trimmed.is_empty() {
        return (content, String::new());
    }
    
    // Track braces to find where JSON ends
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape_next = false;
    let mut json_end = 0usize;
    
    for (i, c) in trimmed.char_indices() {
        if escape_next {
            escape_next = false;
            continue;
        }
        if c == '\\' {
            escape_next = true;
            continue;
        }
        if c == '"' && !escape_next {
            in_string = !in_string;
            continue;
        }
        if !in_string {
            match c {
                '{' | '[' => {
                    if depth == 0 {
                        json_end = i;
                    }
                    depth += 1;
                }
                '}' | ']' => {
                    depth -= 1;
                    if depth == 0 {
                        json_end = i + c.len_utf8();
                        break;
                    }
                }
                _ => {
                    if depth == 0 && !c.is_whitespace() {
                        // First non-whitespace, non-brace char
                        json_end = i;
                    }
                }
            }
        }
    }
    
    if json_end == 0 {
        // No proper JSON found, treat entire content as trailing
        return ("", content.to_string());
    }
    
    let json_part = &trimmed[..json_end];
    let trailing = &trimmed[json_end..];
    
    (json_part, trailing.to_string())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    let (json_value, file_path, trailing_content) = if args.len() > 1 {
        let path = PathBuf::from(&args[1]);
        let content = std::fs::read_to_string(&path)?;
        let (json_str, trailing) = extract_trailing_content(&content);
        let value: Value = serde_json::from_str(json_str)?;
        (value, Some(path), trailing)
    } else {
        (Value::Object(serde_json::Map::new()), None, String::new())
    };

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut app = App::new(json_value, file_path);
    app.original_trailing = trailing_content;

    let result = app.run(&mut terminal);
    
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    
    result
}
