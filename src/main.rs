use anyhow::Result;
use chrono::{DateTime, Local};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
    Frame, Terminal,
};
use reqwest::header::HeaderMap;
use std::io;
use tokio::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct CacheStats {
    timestamp: DateTime<Local>,
    age: Option<String>,
    cache_control: Option<String>,
    cache_hits: Option<String>,
    cache_status: Option<String>,
    server: Option<String>,
    via: Option<String>,
    x_cache: Option<String>,
    x_served_by: Option<String>,
    x_timer: Option<String>,
    surrogate_key: Option<String>,
    surrogate_control: Option<String>,
    response_time: Duration,
    status_code: u16,
}

#[derive(Debug, Clone)]
struct AppState {
    url: String,
    debug_headers: bool,
    continuous_mode: bool,
    cache_stats_history: Vec<CacheStats>,
    loading: bool,
    input_mode: bool,
    error_message: Option<String>,
    last_fetch: Option<Instant>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            url: String::new(),
            debug_headers: false,
            continuous_mode: false,
            cache_stats_history: Vec::new(),
            loading: false,
            input_mode: false,
            error_message: None,
            last_fetch: None,
        }
    }
}

impl AppState {
    fn toggle_debug_headers(&mut self) {
        self.debug_headers = !self.debug_headers;
    }

    fn toggle_continuous_mode(&mut self) {
        self.continuous_mode = !self.continuous_mode;
        if !self.continuous_mode {
            self.last_fetch = None;
        }
    }

    fn clear_error(&mut self) {
        self.error_message = None;
    }

    fn clear_history(&mut self) {
        self.cache_stats_history.clear();
    }

    async fn fetch_url(&mut self) -> Result<()> {
        if self.url.is_empty() {
            self.error_message = Some("URL cannot be empty".to_string());
            return Ok(());
        }

        self.loading = true;
        self.error_message = None;
        
        let start = Instant::now();
        let client = reqwest::Client::new();
        let mut request = client.get(&self.url);
        
        if self.debug_headers {
            request = request.header("Fastly-Debug", "1");
        }
        
        match request.send().await {
            Ok(response) => {
                let response_time = start.elapsed();
                let status_code = response.status().as_u16();
                let headers = response.headers().clone();
                
                let stats = CacheStats {
                    timestamp: Local::now(),
                    age: get_header_value(&headers, "age"),
                    cache_control: get_header_value(&headers, "cache-control"),
                    cache_hits: get_header_value(&headers, "x-cache-hits"),
                    cache_status: get_header_value(&headers, "x-cache"),
                    server: get_header_value(&headers, "server"),
                    via: get_header_value(&headers, "via"),
                    x_cache: get_header_value(&headers, "x-cache"),
                    x_served_by: get_header_value(&headers, "x-served-by"),
                    x_timer: get_header_value(&headers, "x-timer"),
                    surrogate_key: get_header_value(&headers, "surrogate-key"),
                    surrogate_control: get_header_value(&headers, "surrogate-control"),
                    response_time,
                    status_code,
                };
                self.cache_stats_history.push(stats);
                
                // Keep only the last 50 entries to prevent unbounded growth
                if self.cache_stats_history.len() > 50 {
                    self.cache_stats_history.remove(0);
                }
            }
            Err(e) => {
                self.error_message = Some(format!("Request failed: {}", e));
            }
        }
        
        self.loading = false;
        self.last_fetch = Some(Instant::now());
        Ok(())
    }

    fn should_fetch(&self) -> bool {
        if !self.continuous_mode || self.url.is_empty() {
            return false;
        }
        
        match self.last_fetch {
            Some(last) => last.elapsed() >= Duration::from_secs(5),
            None => true,
        }
    }
}

fn get_header_value(headers: &HeaderMap, key: &str) -> Option<String> {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn main() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = AppState::default();
    let result = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = result {
        println!("{:?}", err);
    }

    Ok(())
}

#[tokio::main]
async fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut AppState) -> Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;

        // Check if we should auto-fetch in continuous mode
        if app.should_fetch() && !app.loading {
            app.fetch_url().await?;
        }

        if let Ok(true) = event::poll(Duration::from_millis(100)) {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('q') if !app.input_mode => return Ok(()),
                    KeyCode::Char('i') if !app.input_mode => {
                        app.input_mode = true;
                        app.clear_error();
                    }
                    KeyCode::Esc => {
                        app.input_mode = false;
                    }
                    KeyCode::Enter => {
                        if app.input_mode {
                            app.input_mode = false;
                            app.fetch_url().await?;
                        } else if !app.loading {
                            app.fetch_url().await?;
                        }
                    }
                    KeyCode::Char('d') if !app.input_mode => {
                        app.toggle_debug_headers();
                    }
                    KeyCode::Char('c') if !app.input_mode => {
                        app.toggle_continuous_mode();
                    }
                    KeyCode::Char('r') if !app.input_mode => {
                        app.clear_history();
                    }
                    KeyCode::Char(c) if app.input_mode => {
                        app.url.push(c);
                    }
                    KeyCode::Backspace if app.input_mode => {
                        app.url.pop();
                    }
                    _ => {}
                }
            }
        }
    }
}

fn ui(f: &mut Frame, app: &AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // URL input
            Constraint::Length(3), // Debug checkbox
            Constraint::Length(3), // Continuous mode checkbox
            Constraint::Length(3), // Controls
            Constraint::Min(10),   // Results
        ])
        .split(f.area());

    // URL Input
    let url_input = Paragraph::new(app.url.as_str())
        .style(if app.input_mode {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(if app.input_mode { "URL (editing)" } else { "URL (press 'i' to edit)" }),
        );
    f.render_widget(url_input, chunks[0]);

    // Debug Headers Checkbox
    let debug_text = if app.debug_headers {
        "[x] Fastly Debug Headers (press 'd' to toggle)"
    } else {
        "[ ] Fastly Debug Headers (press 'd' to toggle)"
    };
    let debug_checkbox = Paragraph::new(debug_text)
        .block(Block::default().borders(Borders::ALL).title("Debug Options"));
    f.render_widget(debug_checkbox, chunks[1]);

    // Continuous Mode Checkbox
    let continuous_text = if app.continuous_mode {
        "[x] Continuous Mode (every 5s) - press 'c' to toggle"
    } else {
        "[ ] Continuous Mode (every 5s) - press 'c' to toggle"
    };
    let continuous_checkbox = Paragraph::new(continuous_text)
        .block(Block::default().borders(Borders::ALL).title("Query Options"));
    f.render_widget(continuous_checkbox, chunks[2]);

    // Controls
    let controls = if app.loading {
        "Loading... Please wait"
    } else {
        "Enter: fetch | 'i': edit URL | 'd': debug headers | 'c': continuous | 'r': clear | 'q': quit"
    };
    let controls_paragraph = Paragraph::new(controls)
        .block(Block::default().borders(Borders::ALL).title("Controls"));
    f.render_widget(controls_paragraph, chunks[3]);

    // Results Table
    let results_title = if app.cache_stats_history.is_empty() {
        "Results - Enter a URL and press Enter to fetch cache information".to_string()
    } else {
        format!("Results - {} requests (most recent first)", app.cache_stats_history.len())
    };
    let results_block = Block::default().borders(Borders::ALL).title(results_title);
    
    if let Some(ref error) = app.error_message {
        let error_paragraph = Paragraph::new(error.clone())
            .style(Style::default().fg(Color::Red))
            .block(results_block)
            .wrap(Wrap { trim: true });
        f.render_widget(error_paragraph, chunks[4]);
    } else if !app.cache_stats_history.is_empty() {
        if app.debug_headers {
            // Debug mode table with additional headers
            let header = Row::new(vec![
                Cell::from("Time"),
                Cell::from("Status"),
                Cell::from("Time (ms)"),
                Cell::from("Age"),
                Cell::from("X-Cache"),
                Cell::from("Hits"),
                Cell::from("X-Served-By"),
                Cell::from("Surrogate-Key"),
                Cell::from("Surrogate-Control"),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD))
            .bottom_margin(1);

            let rows: Vec<Row> = app.cache_stats_history
                .iter()
                .rev() // Show most recent first
                .take(15) // Show fewer entries to fit debug columns
                .map(|stats| {
                    let time_str = stats.timestamp.format("%H:%M:%S").to_string();
                    let response_time_ms = format!("{:.0}", stats.response_time.as_millis());
                    let age_str = stats.age.as_deref().unwrap_or("-").to_string();
                    let x_cache_str = stats.x_cache.as_deref().unwrap_or("-").to_string();
                    let hits_str = stats.cache_hits.as_deref().unwrap_or("-").to_string();
                    let served_by_str = stats.x_served_by.as_deref().unwrap_or("-")
                        .split(',').next().unwrap_or("-").to_string(); // Take first server if multiple
                    let surrogate_key_str = stats.surrogate_key.as_deref().unwrap_or("-")
                        .split(' ').collect::<Vec<_>>().join("\n"); // Show each key on separate line
                    let surrogate_control_str = stats.surrogate_control.as_deref().unwrap_or("-").to_string();
                    
                    let status_style = match stats.status_code {
                        200..=299 => Style::default().fg(Color::Green),
                        300..=399 => Style::default().fg(Color::Yellow),
                        400..=599 => Style::default().fg(Color::Red),
                        _ => Style::default(),
                    };
                    
                    let cache_style = if x_cache_str.contains("HIT") {
                        Style::default().fg(Color::Green)
                    } else if x_cache_str.contains("MISS") {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default()
                    };
                    
                    Row::new(vec![
                        Cell::from(time_str),
                        Cell::from(stats.status_code.to_string()).style(status_style),
                        Cell::from(response_time_ms),
                        Cell::from(age_str),
                        Cell::from(x_cache_str).style(cache_style),
                        Cell::from(hits_str),
                        Cell::from(served_by_str),
                        Cell::from(surrogate_key_str).style(Style::default().fg(Color::Cyan)),
                        Cell::from(surrogate_control_str).style(Style::default().fg(Color::Magenta)),
                    ])
                })
                .collect();

            let table = Table::new(rows, [
                Constraint::Percentage(10), // Time
                Constraint::Percentage(8),  // Status
                Constraint::Percentage(10), // Response time
                Constraint::Percentage(8),  // Age
                Constraint::Percentage(12), // X-Cache
                Constraint::Percentage(8),  // Hits
                Constraint::Percentage(15), // X-Served-By
                Constraint::Percentage(15), // Surrogate-Key
                Constraint::Percentage(14), // Surrogate-Control
            ])
            .header(header)
            .block(results_block)
            .column_spacing(1);

            f.render_widget(table, chunks[4]);
        } else {
            // Normal mode table
            let header = Row::new(vec![
                Cell::from("Time"),
                Cell::from("Status"),
                Cell::from("Time (ms)"),
                Cell::from("Age"),
                Cell::from("X-Cache"),
                Cell::from("Hits"),
                Cell::from("Server"),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD))
            .bottom_margin(1);

            let rows: Vec<Row> = app.cache_stats_history
                .iter()
                .rev() // Show most recent first
                .take(20) // Show more entries when not in debug mode
                .map(|stats| {
                    let time_str = stats.timestamp.format("%H:%M:%S").to_string();
                    let response_time_ms = format!("{:.0}", stats.response_time.as_millis());
                    let age_str = stats.age.as_deref().unwrap_or("-").to_string();
                    let x_cache_str = stats.x_cache.as_deref().unwrap_or("-").to_string();
                    let hits_str = stats.cache_hits.as_deref().unwrap_or("-").to_string();
                    let server_str = stats.server.as_deref().unwrap_or("-").to_string();
                    
                    let status_style = match stats.status_code {
                        200..=299 => Style::default().fg(Color::Green),
                        300..=399 => Style::default().fg(Color::Yellow),
                        400..=599 => Style::default().fg(Color::Red),
                        _ => Style::default(),
                    };
                    
                    let cache_style = if x_cache_str.contains("HIT") {
                        Style::default().fg(Color::Green)
                    } else if x_cache_str.contains("MISS") {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default()
                    };
                    
                    Row::new(vec![
                        Cell::from(time_str),
                        Cell::from(stats.status_code.to_string()).style(status_style),
                        Cell::from(response_time_ms),
                        Cell::from(age_str),
                        Cell::from(x_cache_str).style(cache_style),
                        Cell::from(hits_str),
                        Cell::from(server_str),
                    ])
                })
                .collect();

            let table = Table::new(rows, [
                Constraint::Percentage(12), // Time
                Constraint::Percentage(10), // Status
                Constraint::Percentage(12), // Response time
                Constraint::Percentage(10), // Age
                Constraint::Percentage(18), // X-Cache
                Constraint::Percentage(10), // Hits
                Constraint::Percentage(28), // Server
            ])
            .header(header)
            .block(results_block)
            .column_spacing(1);

            f.render_widget(table, chunks[4]);
        }
    } else {
        let placeholder = Paragraph::new("Enter a URL and press Enter to fetch cache information")
            .style(Style::default().fg(Color::Gray))
            .block(results_block)
            .alignment(Alignment::Center);
        f.render_widget(placeholder, chunks[4]);
    }
}
