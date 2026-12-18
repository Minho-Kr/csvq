//! Interactive table viewer (ratatui): frozen header and row numbers,
//! scrolling in both directions, sort by any column.

use crate::load::Table;
use crate::output::truncate;
use crate::stats::cell_cmp;
use anyhow::Result;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Cell, Paragraph, Row, Table as TableWidget};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

pub struct ViewState {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Display order (indices into `rows`).
    pub order: Vec<usize>,
    pub row: usize,
    pub top: usize,
    pub col: usize,
    pub left: usize,
    /// Sorted column and whether descending.
    pub sort: Option<(usize, bool)>,
    pub widths: Vec<u16>,
    pub page: usize,
}

impl ViewState {
    pub fn new(table: Table, title: impl Into<String>) -> Self {
        let widths = (0..table.headers.len())
            .map(|j| {
                let w = table.rows.iter().take(2000).map(|r| r[j].width()).max().unwrap_or(0).max(table.headers[j].width() + 2);
                w.clamp(3, 30) as u16
            })
            .collect();
        let order = (0..table.rows.len()).collect();
        ViewState {
            title: title.into(),
            headers: table.headers,
            rows: table.rows,
            order,
            row: 0,
            top: 0,
            col: 0,
            left: 0,
            sort: None,
            widths,
            page: 20,
        }
    }

    pub fn down(&mut self, n: usize) {
        self.row = (self.row + n).min(self.order.len().saturating_sub(1));
    }
    pub fn up(&mut self, n: usize) {
        self.row = self.row.saturating_sub(n);
    }
    pub fn right(&mut self) {
        self.col = (self.col + 1).min(self.headers.len().saturating_sub(1));
    }
    pub fn left_col(&mut self) {
        self.col = self.col.saturating_sub(1);
    }

    /// Cycle the current column: ascending → descending → original order.
    pub fn toggle_sort(&mut self) {
        self.sort = match self.sort {
            Some((c, false)) if c == self.col => Some((c, true)),
            Some((c, true)) if c == self.col => None,
            _ => Some((self.col, false)),
        };
        self.order = (0..self.rows.len()).collect();
        if let Some((c, desc)) = self.sort {
            let rows = &self.rows;
            self.order.sort_by(|&a, &b| {
                let o = cell_cmp(&rows[a][c], &rows[b][c]);
                if desc { o.reverse() } else { o }
            });
        }
        self.row = 0;
        self.top = 0;
    }

    /// Value of the selected cell.
    pub fn current(&self) -> Option<&str> {
        self.order.get(self.row).map(|&r| self.rows[r][self.col].as_str())
    }

    /// Handle one key; returns false to quit.
    pub fn key(&mut self, code: KeyCode, mods: KeyModifiers) -> bool {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Down | KeyCode::Char('j') => self.down(1),
            KeyCode::Up | KeyCode::Char('k') => self.up(1),
            KeyCode::PageDown | KeyCode::Char(' ') => self.down(self.page),
            KeyCode::PageUp | KeyCode::Char('b') => self.up(self.page),
            KeyCode::Home | KeyCode::Char('g') => self.row = 0,
            KeyCode::End | KeyCode::Char('G') => self.down(usize::MAX / 2),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => self.right(),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => self.left_col(),
            KeyCode::Char('0') => self.col = 0,
            KeyCode::Char('$') => self.col = self.headers.len().saturating_sub(1),
            KeyCode::Char('s') => self.toggle_sort(),
            _ => {}
        }
        true
    }
}

/// Draw the viewer into a frame.
pub fn draw(f: &mut Frame, st: &mut ViewState) {
    let [main, status] = Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(f.area());
    let visible_rows = (main.height as usize).saturating_sub(3).max(1);
    st.page = visible_rows;
    if st.row < st.top {
        st.top = st.row;
    }
    if st.row >= st.top + visible_rows {
        st.top = st.row + 1 - visible_rows;
    }
    let num_w = st.order.len().max(1).to_string().len() as u16;
    let avail = main.width.saturating_sub(2 + num_w + 1);
    let fits = |left: usize, upto: usize, w: &[u16]| -> bool {
        let used: u32 = w[left..=upto].iter().map(|x| *x as u32 + 1).sum();
        used <= avail as u32 || left == upto
    };
    if st.col < st.left {
        st.left = st.col;
    }
    while !st.headers.is_empty() && !fits(st.left, st.col, &st.widths) {
        st.left += 1;
    }
    let mut cols = Vec::new();
    let mut used = 0u32;
    for j in st.left..st.headers.len() {
        let w = st.widths[j] as u32 + 1;
        if used + w > avail as u32 && !cols.is_empty() {
            break;
        }
        used += w;
        cols.push(j);
    }
    let mut header_cells = vec![Cell::from("#").style(Style::new().dim())];
    for &j in &cols {
        let arrow = match st.sort {
            Some((c, false)) if c == j => " ▲",
            Some((c, true)) if c == j => " ▼",
            _ => "",
        };
        let label = truncate(&format!("{}{arrow}", st.headers[j]), st.widths[j] as usize);
        let mut style = Style::new().bold();
        if j == st.col {
            style = style.reversed();
        }
        header_cells.push(Cell::from(label).style(style));
    }
    let end = (st.top + visible_rows).min(st.order.len());
    let rows: Vec<Row> = (st.top..end)
        .map(|i| {
            let r = &st.rows[st.order[i]];
            let mut cells = vec![Cell::from(format!("{}", st.order[i] + 1)).style(Style::new().dim())];
            for &j in &cols {
                let text = truncate(&r[j].replace(['\n', '\r', '\t'], " "), st.widths[j] as usize);
                let mut c = Cell::from(text);
                if i == st.row && j == st.col {
                    c = c.style(Style::new().add_modifier(Modifier::REVERSED));
                }
                cells.push(c);
            }
            let row = Row::new(cells);
            if i == st.row { row.style(Style::new().on_dark_gray()) } else { row }
        })
        .collect();
    let mut widths = vec![Constraint::Length(num_w)];
    widths.extend(cols.iter().map(|&j| Constraint::Length(st.widths[j])));
    let table = TableWidget::new(rows, widths)
        .header(Row::new(header_cells).style(Style::new().underlined()))
        .column_spacing(1)
        .block(Block::bordered().title(format!(" {} ", st.title)));
    f.render_widget(table, main);
    let sort = match st.sort {
        Some((c, d)) => format!("  sort: {} {}", st.headers[c], if d { "desc" } else { "asc" }),
        None => String::new(),
    };
    let msg = format!(
        " row {}/{}  col {}/{}: {}{sort}  │ arrows/hjkl move  PgUp/PgDn  g/G  s sort  q quit",
        if st.order.is_empty() { 0 } else { st.row + 1 },
        st.order.len(),
        st.col + 1,
        st.headers.len(),
        st.headers.get(st.col).map(String::as_str).unwrap_or("")
    );
    f.render_widget(Paragraph::new(Line::from(msg)).style(Style::new().reversed()), status);
}

/// Run the interactive viewer until the user quits.
pub fn run(table: Table, title: &str) -> Result<()> {
    let mut st = ViewState::new(table, title);
    let mut term = ratatui::init();
    let res = (|| -> Result<()> {
        loop {
            term.draw(|f| draw(f, &mut st))?;
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press && !st.key(k.code, k.modifiers) {
                    return Ok(());
                }
            }
        }
    })();
    ratatui::restore();
    res
}
