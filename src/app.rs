use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::charset;
use crate::color::{ColorMode, PRESETS};
use crate::rain::Rain;
use crate::settings::{self, Direction, OPTIONS, Settings};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Command,
    Help,
}

pub struct App {
    pub settings: Settings,
    pub rain: Rain,
    pub mode: Mode,
    pub cmd: String,
    history: Vec<String>,
    history_idx: Option<usize>,
    /// seconds of rain so far (stops while frozen), for rainbow / cycle
    pub t: f32,
    message: Option<(String, bool, Instant)>,
    pub quit: bool,
    /// any key quits
    pub screensaver: bool,
    /// the color before r / R, to go back to
    color_before_rgb: Option<String>,
}

impl App {
    pub fn new(settings: Settings, w: u16, h: u16) -> App {
        let mut rain = Rain::new(w, h);
        rain.prewarm(&settings);
        App {
            settings,
            rain,
            mode: Mode::Normal,
            cmd: String::new(),
            history: vec![],
            history_idx: None,
            t: 0.0,
            message: None,
            quit: false,
            screensaver: false,
            color_before_rgb: None,
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if self.settings.speed > 0 {
            self.t += dt;
        }
        self.rain.step(dt, &self.settings, false);
    }

    pub fn info(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), false, Instant::now()));
    }

    pub fn err(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), true, Instant::now()));
    }

    /// the message to show in the corner, while it is fresh
    pub fn flash(&self) -> Option<(String, bool)> {
        let (msg, err, at) = self.message.as_ref()?;
        let keep = if *err { 4.0 } else { 1.5 };
        if !self.settings.status && !err {
            return None;
        }
        (at.elapsed() < Duration::from_secs_f32(keep)).then(|| (msg.clone(), *err))
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if self.screensaver {
            self.quit = true;
            return;
        }
        match self.mode {
            Mode::Help => self.mode = Mode::Normal,
            Mode::Command => self.key_command(k),
            Mode::Normal => self.key_normal(k),
        }
    }

    fn key_normal(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let s = &mut self.settings;
        match k.code {
            KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char(d @ '0'..='9') => {
                s.set_speed(d as u8 - b'0');
                let msg = if s.speed == 0 { "frozen (1-9 or Space to go on)".to_string() } else { format!("speed {}", s.speed) };
                self.info(msg);
            }
            KeyCode::Char(' ') => {
                if s.speed == 0 {
                    let to = s.last_speed.max(1);
                    s.set_speed(to);
                    self.info(format!("speed {to}"));
                } else {
                    s.set_speed(0);
                    self.info("frozen");
                }
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                s.step_color(k.code == KeyCode::Char('C'));
                self.color_before_rgb = None;
                let name = s.color_name.clone();
                self.info(format!("color {name}"));
            }
            KeyCode::Char(c @ ('r' | 'R')) => {
                let want = if c == 'r' { "rainbow" } else { "cycle" };
                if s.color_name == want {
                    // pressed again: back to the color before
                    let back = self.color_before_rgb.take().unwrap_or("green".into());
                    let _ = s.set(&format!("color={back}"));
                } else {
                    if s.color_name != "rainbow" && s.color_name != "cycle" {
                        self.color_before_rgb = Some(s.color_name.clone());
                    }
                    let _ = s.set(&format!("color={want}"));
                }
                let name = s.color_name.clone();
                self.info(format!("color {name}"));
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                s.step_charset(k.code == KeyCode::Char('T'));
                self.after_charset_change();
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                s.density = (s.density * 1.25).min(5.0);
                let d = s.density;
                self.info(format!("density {d:.2}"));
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                s.density = (s.density / 1.25).max(0.05);
                let d = s.density;
                self.info(format!("density {d:.2}"));
            }
            KeyCode::Char(']') => {
                s.trail = (s.trail * 1.25).min(200.0).round();
                let t = s.trail;
                self.info(format!("trail {t}"));
            }
            KeyCode::Char('[') => {
                s.trail = (s.trail / 1.25).max(2.0).round();
                let t = s.trail;
                self.info(format!("trail {t}"));
            }
            KeyCode::Char('g') => {
                s.glitch = if s.glitch == 0.0 { 0.4 } else { (s.glitch * 1.6).min(20.0) };
                let g = s.glitch;
                self.info(format!("flicker {g:.2}"));
            }
            KeyCode::Char('G') => {
                s.glitch = if s.glitch < 0.1 { 0.0 } else { s.glitch / 1.6 };
                let g = s.glitch;
                self.info(if g == 0.0 { "flicker off".into() } else { format!("flicker {g:.2}") });
            }
            KeyCode::Char('h') => {
                s.head = !s.head;
                let on = s.head;
                self.info(if on { "heads on" } else { "heads off" });
            }
            KeyCode::Char('b') => {
                s.bold = s.bold.next();
                let b = s.bold.name();
                self.info(format!("bold {b}"));
            }
            KeyCode::Char('u') => {
                s.direction = if s.direction == Direction::Down { Direction::Up } else { Direction::Down };
                let up = s.direction == Direction::Up;
                self.rain.clear();
                self.rain.prewarm(&self.settings);
                self.info(if up { "rain goes up" } else { "rain goes down" });
            }
            KeyCode::Char('v') => {
                s.varied = !s.varied;
                let on = s.varied;
                self.info(if on { "drops at varied speeds" } else { "drops all one speed" });
            }
            KeyCode::Char('m') => {
                s.color_mode = match s.color_mode {
                    ColorMode::Truecolor => ColorMode::Palette256,
                    ColorMode::Palette256 => ColorMode::Term,
                    ColorMode::Term => ColorMode::Truecolor,
                };
                let m = s.color_mode.name();
                self.info(format!("colormode {m}"));
            }
            KeyCode::Char('x') => {
                self.rain.clear();
                self.info("cleared");
            }
            KeyCode::Char('?') | KeyCode::F(1) => self.mode = Mode::Help,
            KeyCode::Char(':') => {
                self.mode = Mode::Command;
                self.cmd.clear();
                self.history_idx = None;
            }
            _ => {}
        }
    }

    fn after_charset_change(&mut self) {
        self.rain.fix_columns(self.settings.charset.wide);
        let name = self.settings.charset_name.clone();
        self.info(format!("chars {name}"));
    }

    fn key_command(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Char('c') if ctrl => self.mode = Mode::Normal,
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                let line = std::mem::take(&mut self.cmd);
                if !line.trim().is_empty() {
                    self.history.retain(|h| h != &line);
                    self.history.push(line.clone());
                }
                self.execute(&line);
            }
            KeyCode::Backspace => {
                if self.cmd.pop().is_none() {
                    self.mode = Mode::Normal;
                }
            }
            KeyCode::Char('u') if ctrl => self.cmd.clear(),
            KeyCode::Char('w') if ctrl => {
                let t = self.cmd.trim_end().len();
                let cut = self.cmd[..t].rfind([' ', '=']).map(|i| i + 1).unwrap_or(0);
                self.cmd.truncate(cut);
            }
            KeyCode::Up | KeyCode::Down => {
                if self.history.is_empty() {
                    return;
                }
                let n = self.history.len();
                let i = match (self.history_idx, k.code == KeyCode::Up) {
                    (None, true) => n - 1,
                    (None, false) => return,
                    (Some(i), true) => i.saturating_sub(1),
                    (Some(i), false) if i + 1 >= n => {
                        self.history_idx = None;
                        self.cmd.clear();
                        return;
                    }
                    (Some(i), false) => i + 1,
                };
                self.history_idx = Some(i);
                self.cmd = self.history[i].clone();
            }
            KeyCode::Tab => self.complete(),
            KeyCode::Char(c) => self.cmd.push(c),
            _ => {}
        }
    }

    /// Tab: option names after `set `, color / charset names after `color=` / `chars=`
    fn complete(&mut self) {
        let start = self.cmd.rfind(' ').map(|i| i + 1).unwrap_or(0);
        let word = self.cmd[start..].to_string();
        let cands: Vec<String> = if let Some((key, val)) = word.split_once('=') {
            let names: Vec<&str> = match key {
                "color" => PRESETS.iter().map(|(n, _)| *n).collect(),
                "chars" | "charset" => charset::NAMES.iter().map(|(n, _)| *n).collect(),
                "colormode" => vec!["truecolor", "256", "term"],
                "bold" => vec!["off", "head", "random", "all"],
                "direction" => vec!["down", "up"],
                _ => vec![],
            };
            names.into_iter().filter(|n| n.starts_with(val)).map(|n| format!("{key}={n}")).collect()
        } else if start == 0 {
            ["set", "w", "q", "reset", "help"].iter().filter(|c| c.starts_with(&word)).map(|c| c.to_string()).collect()
        } else {
            OPTIONS.iter().filter(|o| o.starts_with(&word)).map(|o| format!("{o}=")).collect()
        };
        match cands.len() {
            0 => {}
            1 => {
                self.cmd.truncate(start);
                self.cmd.push_str(&cands[0]);
                if start == 0 {
                    self.cmd.push(' ');
                }
            }
            _ => {
                // as far as they agree, then list them
                let common = cands.iter().skip(1).fold(cands[0].clone(), |acc, c| {
                    acc.chars().zip(c.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a).collect()
                });
                if common.len() > word.len() {
                    self.cmd.truncate(start);
                    self.cmd.push_str(&common);
                }
                let shown: Vec<&str> = cands.iter().map(|c| c.rsplit('=').next().unwrap_or(c)).collect();
                self.info(shown.join(" "));
            }
        }
    }

    pub fn execute(&mut self, line: &str) {
        let line = line.trim();
        let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match cmd {
            "" => {}
            "q" | "q!" | "quit" | "qa" | "x" => self.quit = true,
            "wq" => {
                self.write();
                self.quit = true;
            }
            "w" | "write" => self.write(),
            "help" | "h" => self.mode = Mode::Help,
            "reset" => {
                self.settings = Settings::default();
                self.rain.clear();
                self.rain.prewarm(&self.settings);
                self.info("back to the defaults (:w saves them)");
            }
            "set" | "se" if rest.trim().is_empty() => {
                let s = self.settings.summary();
                self.info(s);
            }
            "set" | "se" => {
                let wide_before = self.settings.charset.wide;
                match self.settings.command_set(line) {
                    Ok(()) => {
                        if self.settings.charset.wide != wide_before {
                            self.rain.fix_columns(self.settings.charset.wide);
                        }
                        self.info(rest.trim().to_string());
                    }
                    Err(e) => self.err(e),
                }
            }
            // `:color=pink`, `:nohead`: a set without the set
            _ => {
                let as_set = format!("set {line}");
                let first = settings::split_words(line).into_iter().next().unwrap_or_default();
                let key = first.split('=').next().unwrap_or("").trim_start_matches("no").trim_end_matches('!');
                if OPTIONS.contains(&key) || OPTIONS.contains(&first.split('=').next().unwrap_or("")) {
                    self.execute(&as_set);
                } else {
                    self.err(format!("not a command: {cmd} (try :set, :w, :q, :reset)"));
                }
            }
        }
    }

    fn write(&mut self) {
        let path = settings::config_file();
        let res = path
            .parent()
            .map(std::fs::create_dir_all)
            .transpose()
            .and_then(|_| std::fs::write(&path, self.settings.to_rc()));
        match res {
            Ok(_) => self.info(format!("saved {}", tilde(&path))),
            Err(e) => self.err(format!("{}: {e}", path.display())),
        }
    }
}

fn tilde(p: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(h).ok().map(|r| r.to_path_buf())) {
        Some(r) => format!("~/{}", r.display()),
        None => p.display().to_string(),
    }
}
