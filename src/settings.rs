//! Options: the same `name=value` words on the command line (`--color=pink`), in vrainrc
//! (`set color=pink`) and at the `:` prompt (`:set color=pink`).

use std::path::PathBuf;

use crate::charset::{self, Charset};
use crate::color::{self, ColorMode, Rgb, Scheme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bold {
    Off,
    Head,
    Random,
    All,
}

impl Bold {
    const ALL: [Bold; 4] = [Bold::Off, Bold::Head, Bold::Random, Bold::All];

    fn parse(s: &str) -> Option<Bold> {
        Bold::ALL.into_iter().find(|b| b.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Bold::Off => "off",
            Bold::Head => "head",
            Bold::Random => "random",
            Bold::All => "all",
        }
    }

    pub fn next(self) -> Bold {
        Bold::ALL[(Bold::ALL.iter().position(|&b| b == self).unwrap() + 1) % 4]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
}

pub struct Settings {
    /// 0 frozen, 1..9 slow to fast
    pub speed: u8,
    /// the speed to go back to when unfreezing with Space
    pub last_speed: u8,
    /// drops per column, on average
    pub density: f32,
    /// trail length in cells
    pub trail: f32,
    /// how often lit characters flicker to another one, per second
    pub glitch: f32,
    /// a bright head on each drop
    pub head: bool,
    /// the head's color; None: the rain's color, mostly white
    pub head_color: Option<Rgb>,
    pub bold: Bold,
    pub color_name: String,
    pub scheme: Scheme,
    pub color_mode: ColorMode,
    pub charset_name: String,
    pub charset: Charset,
    /// degrees per second, for rainbow and cycle
    pub hue_speed: f32,
    /// drops in a column move at different speeds (cmatrix's async)
    pub varied: bool,
    pub direction: Direction,
    pub fps: u32,
    /// shown in the middle of the screen
    pub message: String,
    /// flash what a key changed, in the corner
    pub status: bool,
    /// fill the background with this color instead of leaving it transparent
    pub background: Option<Rgb>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            speed: 5,
            last_speed: 5,
            density: 0.7,
            trail: 16.0,
            glitch: 0.4,
            head: true,
            head_color: None,
            bold: Bold::Head,
            color_name: "green".into(),
            scheme: Scheme::parse("green").unwrap(),
            color_mode: ColorMode::detect(),
            charset_name: "matrix".into(),
            charset: Charset::get("matrix").unwrap(),
            hue_speed: 40.0,
            varied: true,
            direction: Direction::Down,
            fps: 30,
            message: String::new(),
            status: true,
            background: None,
        }
    }
}

/// option names, for Tab at the prompt and the help
pub const OPTIONS: &[&str] = &[
    "speed", "density", "trail", "glitch", "head", "headcolor", "bold", "color", "colormode", "chars", "huespeed",
    "varied", "direction", "fps", "message", "status", "bg",
];

pub fn config_file() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("vrain").join("vrainrc")
}

fn num<T: std::str::FromStr>(v: &str, what: &str) -> Result<T, String> {
    v.trim().parse().map_err(|_| format!("{what}: not a number: {v}"))
}

impl Settings {
    /// One option: `name=value`, `name` (on), `noname` (off), `name!` (toggle).
    pub fn set(&mut self, word: &str) -> Result<(), String> {
        let (key, val) = match word.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v)),
            None => (word.trim(), None),
        };
        // booleans
        let flag = |k: &str| -> Option<(&'static str, Option<bool>)> {
            for name in ["head", "varied", "status"] {
                if k == name {
                    return Some((name, Some(true)));
                }
                if k.strip_prefix("no") == Some(name) {
                    return Some((name, Some(false)));
                }
                if k.strip_suffix('!') == Some(name) || k.strip_prefix("inv") == Some(name) {
                    return Some((name, None));
                }
            }
            None
        };
        if val.is_none() {
            if let Some((name, on)) = flag(key) {
                let slot = match name {
                    "head" => &mut self.head,
                    "varied" => &mut self.varied,
                    _ => &mut self.status,
                };
                *slot = on.unwrap_or(!*slot);
                return Ok(());
            }
            return match key {
                "" => Ok(()),
                _ if OPTIONS.contains(&key) => Err(format!("{key} needs a value: {key}=...")),
                _ => Err(format!("unknown option: {key}")),
            };
        }
        let v = val.unwrap().trim();
        match key {
            "speed" => {
                let s: u8 = num(v, key)?;
                if s > 9 {
                    return Err("speed: 0 (frozen) to 9".into());
                }
                self.set_speed(s);
            }
            "density" => self.density = num::<f32>(v, key)?.clamp(0.05, 5.0),
            "trail" => self.trail = num::<f32>(v, key)?.clamp(1.0, 200.0),
            "glitch" => self.glitch = num::<f32>(v, key)?.clamp(0.0, 20.0),
            "headcolor" => {
                self.head_color = match v {
                    "auto" | "" => None,
                    _ => Some(Rgb::parse(v).ok_or(format!("headcolor: #rrggbb or auto, not {v}"))?),
                }
            }
            "bold" => self.bold = Bold::parse(v).ok_or("bold: off, head, random or all")?,
            "color" | "colour" => {
                self.scheme = Scheme::parse(v).ok_or_else(|| {
                    format!("color: a name (green, pink, rainbow, vaporwave...), #rrggbb or #top:#bottom, not {v}")
                })?;
                self.color_name = v.to_ascii_lowercase();
            }
            "colormode" => self.color_mode = ColorMode::parse(v).ok_or("colormode: truecolor, 256 or term")?,
            "chars" | "charset" => {
                self.charset = Charset::get(v).ok_or_else(|| {
                    let names: Vec<&str> = charset::NAMES.iter().map(|(n, _)| *n).collect();
                    format!("chars: {} or custom:<characters>", names.join(", "))
                })?;
                self.charset_name = v.to_string();
            }
            "huespeed" => self.hue_speed = num(v, key)?,
            "direction" | "dir" => {
                self.direction = match v {
                    "down" => Direction::Down,
                    "up" => Direction::Up,
                    _ => return Err("direction: down or up".into()),
                }
            }
            "fps" => self.fps = num::<u32>(v, key)?.clamp(5, 240),
            "message" | "msg" => self.message = v.to_string(),
            "bg" | "background" => {
                self.background = match v {
                    "none" | "transparent" | "" => None,
                    _ => Some(Rgb::parse(v).ok_or(format!("bg: #rrggbb or none, not {v}"))?),
                }
            }
            _ if flag(key).is_some() => return Err(format!("{key} is on/off: {key} or no{key}")),
            _ => return Err(format!("unknown option: {key}")),
        }
        Ok(())
    }

    pub fn set_speed(&mut self, s: u8) {
        if s > 0 {
            self.last_speed = s;
        }
        self.speed = s;
    }

    /// cells per second a drop falls at this speed
    pub fn cells_per_sec(&self) -> f32 {
        [0.0, 2.0, 4.0, 7.0, 11.0, 16.0, 23.0, 32.0, 45.0, 65.0][self.speed as usize]
    }

    /// vrainrc with every option, commented, set to the current values: what `:w` and
    /// `vrain --write-config` write, and `vrain --print-config` prints.
    pub fn to_rc(&self) -> String {
        let onoff = |b: bool, name: &str| if b { name.to_string() } else { format!("no{name}") };
        let speed = if self.speed == 0 { self.last_speed } else { self.speed };
        let dir = if self.direction == Direction::Up { "up" } else { "down" };
        // a detected color mode stays detected, so the file works in other terminals too
        let colormode = if self.color_mode == ColorMode::detect() {
            format!("\" set colormode={}", self.color_mode.name())
        } else {
            format!("set colormode={}", self.color_mode.name())
        };
        let message = if self.message.is_empty() {
            "\" set message=wake up, neo".to_string()
        } else {
            format!("set message={}", self.message)
        };
        let colors: Vec<&str> = color::PRESETS.iter().map(|(n, _)| *n).collect();
        let sets: Vec<&str> = charset::NAMES.iter().map(|(n, _)| *n).collect();
        format!(
            r#"" vrainrc: options for vrain, run at startup. :w inside vrain writes this file with what you
" see on screen; vrain --print-config shows it. Lines starting with " or # are comments.
" On/off options: `set name` is on, `set noname` off. Command-line options override this file.

" --- motion ------------------------------------------------------------------------------------

" 1 (slow) to 9 (fast); 0 starts frozen
set speed={speed}
" drops per column, on average (0.05 to 5)
set density={density}
" trail length, in cells
set trail={trail}
" drops at varied speeds; novaried: all at one speed
set {varied}
" down or up
set direction={dir}
" frames per second (5 to 240): higher is smoother, and costs more CPU
set fps={fps}

" --- look --------------------------------------------------------------------------------------

" a name: {colors}
" or #rrggbb, or a top-to-bottom gradient #top:#bottom (set color=#ff00aa:#00ffee)
set color={color}
" how fast rainbow and cycle go round, in degrees per second
set huespeed={huespeed}
" the characters: {sets}
" or your own: set chars=custom:01
set chars={chars}
" truecolor (smooth fading), 256, or term: only your terminal's 16 colors, so the rain follows
" your theme (pywal, wallust...). Unset: detected from $COLORTERM
{colormode}
" a bright head on each drop
set {head}
" the head's color: #rrggbb, or auto (the rain's color, nearly white)
set headcolor={headcolor}
" bold characters: off, head, random or all
set bold={bold}
" how often a lit character flickers to another one, per second (0: never)
set glitch={glitch}
" fill the background with #rrggbb; none keeps your terminal's (transparent) background
set bg={bg}

" --- extras ------------------------------------------------------------------------------------

" text in the middle of the screen (\n for a new line); it takes the rest of the line
{message}
" show what a key changed, in the corner
set {status}
"#,
            density = self.density,
            trail = self.trail,
            varied = onoff(self.varied, "varied"),
            fps = self.fps,
            colors = colors.join(", "),
            color = self.color_name,
            huespeed = self.hue_speed,
            sets = sets.join(", "),
            chars = self.charset_name,
            head = onoff(self.head, "head"),
            headcolor = self.head_color.map(Rgb::hex).unwrap_or("auto".into()),
            bold = self.bold.name(),
            glitch = self.glitch,
            bg = self.background.map(Rgb::hex).unwrap_or("none".into()),
            status = onoff(self.status, "status"),
        )
    }

    /// `:set` with no arguments
    pub fn summary(&self) -> String {
        format!(
            "speed={} color={} chars={} colormode={} density={} trail={} glitch={} bold={}{}{}",
            self.speed,
            self.color_name,
            self.charset_name,
            self.color_mode.name(),
            self.density,
            self.trail,
            self.glitch,
            self.bold.name(),
            if self.head { "" } else { " nohead" },
            if self.direction == Direction::Up { " direction=up" } else { "" },
        )
    }

    /// `c` / `C`: the next or previous color preset
    pub fn step_color(&mut self, back: bool) {
        let n = color::PRESETS.len();
        let i = color::PRESETS.iter().position(|(name, _)| *name == self.color_name);
        let j = match (i, back) {
            (None, _) => 0,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        let _ = self.set(&format!("color={}", color::PRESETS[j].0));
    }

    /// `t` / `T`: the next or previous character set
    pub fn step_charset(&mut self, back: bool) {
        let n = charset::NAMES.len();
        let i = charset::NAMES.iter().position(|(name, _)| *name == self.charset_name);
        let j = match (i, back) {
            (None, _) => 0,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        let _ = self.set(&format!("chars={}", charset::NAMES[j].0));
    }

    /// vrainrc: `set a=1 b=2` lines, `"` or `#` comments. Returns the errors, with line numbers.
    pub fn load_rc(&mut self) -> Vec<String> {
        let Ok(rc) = std::fs::read_to_string(config_file()) else { return vec![] };
        let mut errs = vec![];
        for (i, line) in rc.lines().enumerate() {
            let line = line.trim().trim_start_matches(':');
            if line.is_empty() || line.starts_with('"') || line.starts_with('#') {
                continue;
            }
            if let Err(e) = self.command_set(line) {
                errs.push(format!("vrainrc line {}: {e}", i + 1));
            }
        }
        errs
    }

    /// `set a=1 b=2` (message= takes the rest of the line, spaces and all)
    pub fn command_set(&mut self, line: &str) -> Result<(), String> {
        let rest = line
            .strip_prefix("set ")
            .or_else(|| line.strip_prefix("se "))
            .ok_or_else(|| format!("not a set line: {line}"))?;
        for word in split_words(rest) {
            self.set(&word)?;
        }
        Ok(())
    }
}

/// Split on spaces, except inside a `message=` / `msg=` value, which runs to the end.
pub fn split_words(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s.trim();
    while !rest.is_empty() {
        if rest.starts_with("message=") || rest.starts_with("msg=") {
            out.push(rest.to_string());
            break;
        }
        match rest.split_once(char::is_whitespace) {
            Some((w, r)) => {
                out.push(w.to_string());
                rest = r.trim_start();
            }
            None => {
                out.push(rest.to_string());
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        let mut s = Settings::default();
        s.set("speed=0").unwrap();
        assert_eq!((s.speed, s.last_speed), (0, 5));
        assert!(s.set("speed=10").is_err());
        s.set("nohead").unwrap();
        assert!(!s.head);
        s.set("head!").unwrap();
        assert!(s.head);
        s.set("color=#ff0000:#0000ff").unwrap();
        assert!(matches!(s.scheme, Scheme::Gradient(..)));
        assert!(s.set("color=puce").is_err());
        s.set("chars=custom:01").unwrap();
        assert_eq!(s.charset.chars, ['0', '1']);
        assert!(s.set("bogus=1").is_err());
        assert!(s.set("head=3").is_err());
        assert!(s.set("trail").is_err());
        s.command_set("set density=2 message=wake up, neo").unwrap();
        assert_eq!(s.density, 2.0);
        assert_eq!(s.message, "wake up, neo");
    }

    #[test]
    fn rc_round_trip() {
        let mut a = Settings::default();
        a.command_set("set color=vaporwave chars=kanji trail=30 nohead direction=up bg=#101010 speed=0").unwrap();
        let mut b = Settings::default();
        for line in a.to_rc().lines().filter(|l| l.starts_with("set ")) {
            b.command_set(line).unwrap();
        }
        assert_eq!(b.color_name, "vaporwave");
        assert_eq!(b.charset_name, "kanji");
        assert_eq!(b.trail, 30.0);
        assert!(!b.head);
        assert_eq!(b.direction, Direction::Up);
        assert_eq!(b.background, Some(Rgb(16, 16, 16)));
        // frozen isn't saved: you'd start with a still screen
        assert_eq!(b.speed, 5);
    }

    #[test]
    fn template_has_everything() {
        let rc = Settings::default().to_rc();
        for opt in OPTIONS {
            let found = rc.contains(&format!("set {opt}=")) || rc.contains(&format!("set {opt}\n"));
            assert!(found, "{opt} is missing from the template");
        }
        // the commented-out lines work too
        let mut s = Settings::default();
        for line in rc.lines().filter_map(|l| l.strip_prefix("\" set ")) {
            s.command_set(&format!("set {line}")).unwrap();
        }
    }

    #[test]
    fn stepping() {
        let mut s = Settings::default();
        s.step_color(false);
        assert_eq!(s.color_name, "cyan");
        s.step_color(true);
        s.step_color(true);
        assert_eq!(s.color_name, color::PRESETS.last().unwrap().0);
        s.step_charset(false);
        assert_eq!(s.charset_name, "katakana");
    }
}
