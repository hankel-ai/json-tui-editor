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

mod json_tree;
mod ui;

use json_tree::JsonTree;
use ui::{draw_edit_dialog, draw_main_ui, draw_save_dialog};

#[derive(Debug, Clone, PartialEq)]
pub enum AppMode {
    Normal,
    Editing,
    SaveDialog,
    ErrorDialog(String),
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
                        AppMode::SaveDialog => {
                            if self.handle_save_key(key).unwrap_or(false) {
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
            KeyCode::Char('d') | KeyCode::Delete | KeyCode::Backspace => {
                if key.code == KeyCode::Char('d') || key.code == KeyCode::Delete {
                    self.tree.delete_current();
                }
            }
            KeyCode::Char('s') => {
                if key.modifiers.contains(event::KeyModifiers::CONTROL) {
                    self.save_file()?;
                }
            }
            KeyCode::Char('n') => self.tree.expand_all(),
            KeyCode::Char('m') => self.tree.collapse_all(),
            _ => {}
        }
        Ok(false)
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
        
        // Validate JSON before saving
        let json_value = self.tree.to_json();
        let json_string = serde_json::to_string_pretty(&json_value)?;
        
        // Double-check it's valid
        serde_json::from_str::<Value>(&json_string)
            .map_err(|e| anyhow::anyhow!("JSON validation failed: {}", e))?;
        
        std::fs::write(&path, json_string)?;
        self.tree.mark_saved();
        
        Ok(())
    }

    fn draw(&self, f: &mut Frame) {
        draw_main_ui(f, self);
        
        match &self.mode {
            AppMode::Editing => draw_edit_dialog(f, self),
            AppMode::SaveDialog => draw_save_dialog(f),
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

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    
    let (json_value, file_path) = if args.len() > 1 {
        let path = PathBuf::from(&args[1]);
        let content = std::fs::read_to_string(&path)?;
        let value: Value = serde_json::from_str(&content)?;
        (value, Some(path))
    } else {
        (Value::Object(serde_json::Map::new()), None)
    };

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut app = App::new(json_value, file_path);
    
    let result = app.run(&mut terminal);
    
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    
    result
}
