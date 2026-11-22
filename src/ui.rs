use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use crate::app::{App, Mode};
use crate::color::{self, ColorMode, WHITE};
use crate::settings::Bold;

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    let buf = f.buffer_mut();
    let s = &app.settings;
    let bg = s.background.map(|c| color::to_term(c, s.color_mode, 1.0).0).unwrap_or(Color::Reset);
    if s.background.is_some() {
        buf.set_style(area, Style::new().bg(bg));
    }
    draw_rain(buf, app, area, bg);
    if !s.message.is_empty() {
        draw_message(buf, app, area, bg);
    }

    let bottom = Rect { y: area.bottom().saturating_sub(1), height: 1.min(area.height), ..area };
    match app.mode {
        Mode::Command => {
            let text = format!(":{}", app.cmd);
            let line = Line::from(Span::styled(text.clone(), Style::new().fg(Color::White).bg(Color::Black)));
            f.render_widget(Clear, bottom);
            f.render_widget(Paragraph::new(line), bottom);
            let x = bottom.x + (text.chars().count() as u16).min(bottom.width.saturating_sub(1));
            f.set_cursor_position((x, bottom.y));
        }
        Mode::Help => draw_help(f, app, area),
        Mode::Normal => {
            if let Some((msg, err)) = app.flash() {
                let w = (msg.chars().count() as u16 + 2).min(area.width);
                let r = Rect { x: area.right().saturating_sub(w), width: w, ..bottom };
                let st = if err { Style::new().fg(Color::White).bg(Color::Red) } else { Style::new().fg(Color::Black).bg(Color::Gray) };
                f.render_widget(Clear, r);
                f.render_widget(Paragraph::new(Span::styled(format!(" {msg} "), st)), r);
            }
        }
    }
}

fn draw_rain(buf: &mut Buffer, app: &App, area: Rect, bg: Color) {
    let s = &app.settings;
    let rain = &app.rain;
    let (w, h) = (rain.w.min(area.width), rain.h.min(area.height));
    let fw = (rain.w.max(2) - 1) as f32;
    let fh = (rain.h.max(2) - 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let c = rain.cell(x, y);
            if c.life <= 0.02 {
                continue;
            }
            let base = s.scheme.at(x as f32 / fw, y as f32 / fh, app.t, s.hue_speed);
            let is_head = c.head && s.head;
            let (rgb, level) = if is_head {
                (s.head_color.unwrap_or_else(|| base.lerp(WHITE, 0.8)), 1.0)
            } else {
                // a quick drop from the head, then a long fade
                // in 24 steps: a cell is only sent to the terminal again when it visibly changes
                let l = (c.life.powf(1.4) * 24.0).ceil() / 24.0;
                (base.scale(0.15 + 0.85 * l), l)
            };
            // term mode picks normal / bright / dim from the full color: dimmed first, it'd be grey
            let rgb = if s.color_mode == ColorMode::Term && !is_head { base } else { rgb };
            let (fg, dim) = color::to_term(rgb, s.color_mode, level);
            let fg = if is_head && s.color_mode == ColorMode::Term && s.head_color.is_none() { Color::White } else { fg };
            let bold = match s.bold {
                Bold::Off => false,
                Bold::Head => is_head,
                Bold::Random => is_head || c.bold,
                Bold::All => true,
            };
            let mut st = Style::new().fg(fg).bg(bg);
            if bold {
                st = st.add_modifier(Modifier::BOLD);
            }
            if dim {
                st = st.add_modifier(Modifier::DIM);
            }
            let cell = &mut buf[(area.x + x, area.y + y)];
            cell.set_char(c.ch).set_style(st);
        }
    }
}

fn draw_message(buf: &mut Buffer, app: &App, area: Rect, bg: Color) {
    let s = &app.settings;
    let lines: Vec<&str> = s.message.split("\\n").collect();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as u16 + 4;
    let height = lines.len() as u16 + 2;
    if width > area.width || height > area.height {
        return;
    }
    let x0 = area.x + (area.width - width) / 2;
    let y0 = area.y + (area.height - height) / 2;
    // a clear box around the text, so the rain doesn't run through it
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            buf[(x, y)].set_char(' ').set_style(Style::new().bg(bg));
        }
    }
    let base = s.scheme.at(0.5, 0.5, app.t, s.hue_speed);
    let fg = color::to_term(base.lerp(WHITE, 0.3), s.color_mode, 1.0).0;
    for (i, l) in lines.iter().enumerate() {
        let lw = l.chars().count() as u16;
        let x = x0 + (width - lw) / 2;
        buf.set_string(x, y0 + 1 + i as u16, l, Style::new().fg(fg).bg(bg).add_modifier(Modifier::BOLD));
    }
}

const HELP: &[(&str, &str)] = &[
    ("1 … 9", "speed, slow to fast"),
    ("0  Space", "freeze (Space again: unfreeze)"),
    ("c  C", "next / previous color"),
    ("r  R", "rainbow / cycling RGB"),
    ("t  T", "next / previous characters"),
    ("+  -", "more / fewer drops"),
    ("]  [", "longer / shorter trails"),
    ("g  G", "more / less flicker (g at 0: back on)"),
    ("h", "heads on / off"),
    ("b", "bold: off, head, random, all"),
    ("u", "rain up / down"),
    ("v", "all drops one speed / varied"),
    ("m", "color mode: truecolor, 256, term (your theme's colors)"),
    ("x", "clear the screen"),
    (":", "command line: :set color=#ff79c6  :w saves  :q quits"),
    ("?", "this help"),
    ("q  Esc", "quit"),
];

fn draw_help(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = HELP
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(format!(" {k:<10}"), Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(*d),
            ])
        })
        .collect();
    lines.push(Line::raw(""));
    // the current settings, wrapped to the width of the key list
    let mut row = String::new();
    for word in app.settings.summary().split(' ') {
        if !row.is_empty() && row.len() + word.len() > 64 {
            lines.push(Line::styled(format!(" {row}"), Style::new().fg(Color::DarkGray)));
            row.clear();
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(word);
    }
    if !row.is_empty() {
        lines.push(Line::styled(format!(" {row}"), Style::new().fg(Color::DarkGray)));
    }
    lines.push(Line::styled(" any key closes this", Style::new().fg(Color::DarkGray)));
    let w = lines.iter().map(|l| l.width() as u16).max().unwrap_or(0).saturating_add(4).min(area.width);
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" vrain ")
        .style(Style::new().fg(Color::White).bg(Color::Black));
    f.render_widget(Paragraph::new(lines).block(block), r);
}
