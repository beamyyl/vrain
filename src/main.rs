mod app;
mod charset;
mod color;
mod rain;
mod settings;
mod ui;

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::App;
use settings::Settings;

const USAGE: &str = "\
vrain - digital rain for your terminal, with a transparent background

usage: vrain [options]

  -s, --speed N        0 (frozen) to 9                                   [5]
  -c, --color C        a name (vrain --list), #rrggbb, a gradient #top:#bottom,
                       rainbow, or cycle (RGB through every hue)          [green]
  -t, --chars SET      a set (vrain --list), or custom:<characters>      [matrix]
  -m, --message TEXT   show TEXT in the middle (\\n for a new line)
  -S, --screensaver    quit on any key
  -l, --list           list the colors and character sets
  --print-config       print a vrainrc with every option, set as they are now
  --write-config       save that as ~/.config/vrain/vrainrc (if you don't have one yet);
                       other options on the line go in too: vrain -c pink --write-config
  --OPTION=VALUE       any option below, like in vrainrc; --noOPTION turns one off
  -h, --help           this help
  -V, --version        version

options (also :set at the : prompt, and `set` lines in ~/.config/vrain/vrainrc):
  speed=0-9  density=0.7  trail=16  glitch=0.4  head  headcolor=auto|#rrggbb
  bold=off|head|random|all  color=...  colormode=truecolor|256|term  chars=...
  huespeed=40  varied  direction=down|up  fps=30  message=...  status  bg=none|#rrggbb

keys: 1-9 speed, 0 / Space freeze, c color, r rainbow, R cycle, t chars, + - density,
      ] [ trail, g G flicker, h heads, b bold, u up/down, m color mode, : commands,
      :w saves your settings, ? help, q quit";

fn main() -> anyhow::Result<()> {
    let mut settings = Settings::default();
    let rc_errors = settings.load_rc();
    let mut screensaver = false;
    // after all the other options, so `vrain -c pink --write-config` saves pink
    let mut config_action: Option<&str> = None;

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| anyhow::anyhow!("{name} needs a value"));
        let res = match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("vrain {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-l" | "--list" => {
                list();
                return Ok(());
            }
            "--print-config" => {
                config_action = Some("print");
                Ok(())
            }
            "--write-config" => {
                config_action = Some("write");
                Ok(())
            }
            "-S" | "--screensaver" => {
                screensaver = true;
                Ok(())
            }
            "-s" | "--speed" => settings.set(&format!("speed={}", value(&a)?)),
            "-c" | "--color" | "--colour" => settings.set(&format!("color={}", value(&a)?)),
            "-t" | "--chars" => settings.set(&format!("chars={}", value(&a)?)),
            "-m" | "--message" => settings.set(&format!("message={}", value(&a)?)),
            _ => match a.strip_prefix("--") {
                Some(opt) if opt.contains('=') || !settings::OPTIONS.contains(&opt) => settings.set(opt),
                // --trail 30
                Some(opt) => settings.set(&format!("{opt}={}", value(&a)?)),
                None => Err(format!("unknown argument: {a} (vrain --help)")),
            },
        };
        res.map_err(anyhow::Error::msg)?;
    }

    match config_action {
        Some("print") => {
            print!("{}", settings.to_rc());
            return Ok(());
        }
        Some(_) => {
            let path = settings::config_file();
            if path.exists() {
                anyhow::bail!("{} already exists; :w inside vrain rewrites it, vrain --print-config shows it", path.display());
            }
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, settings.to_rc())?;
            println!("wrote {}", path.display());
            return Ok(());
        }
        None => {}
    }

    let mut terminal = ratatui::init();
    let size = terminal.size()?;
    let mut app = App::new(settings, size.width, size.height);
    app.screensaver = screensaver;
    if let Some(e) = rc_errors.first() {
        app.err(e.clone());
    }
    let res = run(&mut terminal, &mut app);
    ratatui::restore();
    res
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    let mut last = Instant::now();
    loop {
        let frame = Duration::from_secs_f32(1.0 / app.settings.fps as f32);
        let started = Instant::now();
        let size = terminal.size()?;
        app.rain.resize(size.width, size.height);
        terminal.draw(|f| ui::draw(f, app))?;

        // wait for the next frame, handling keys as they come
        loop {
            let left = frame.saturating_sub(started.elapsed());
            if !event::poll(left)? {
                break;
            }
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                Event::Resize(..) => break,
                _ => {}
            }
            if app.quit {
                return Ok(());
            }
        }
        let now = Instant::now();
        // after a stall (suspended, slow terminal), don't jump ahead
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        app.tick(dt);
    }
}

fn list() {
    println!("colors (c / C step through them; or #rrggbb, or a gradient #top:#bottom):");
    for (name, def) in color::PRESETS {
        let show = match color::Scheme::parse(def) {
            Some(color::Scheme::Solid(c)) => format!("\x1b[38;2;{};{};{}m██████\x1b[0m", c.0, c.1, c.2),
            Some(color::Scheme::Gradient(a, b)) => (0..6)
                .map(|i| {
                    let c = a.lerp(b, i as f32 / 5.0);
                    format!("\x1b[38;2;{};{};{}m█", c.0, c.1, c.2)
                })
                .collect::<String>()
                + "\x1b[0m",
            _ => (0..6)
                .map(|i| {
                    let c = color::hsv(i as f32 * 60.0, 0.85, 1.0);
                    format!("\x1b[38;2;{};{};{}m█", c.0, c.1, c.2)
                })
                .collect::<String>()
                + "\x1b[0m",
        };
        println!("  {show}  {name:<10} {def}");
    }
    println!("\ncharacter sets (t / T step through them; or custom:<characters>):");
    for (name, desc) in charset::NAMES {
        let sample: String = charset::Charset::get(name).map(|c| c.chars.iter().take(12).collect()).unwrap_or_default();
        println!("  {name:<10} {sample:<14} {desc}");
    }
}

#[cfg(test)]
mod bench {
    #[test]
    #[ignore]
    fn frame_cost() {
        use std::time::Instant;
        let s = crate::settings::Settings::default();
        let mut app = crate::app::App::new(s, 240, 65);
        let n = 600;
        let t0 = Instant::now();
        for _ in 0..n {
            app.tick(1.0 / 60.0);
        }
        let step = t0.elapsed() / n;
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(240, 65)).unwrap();
        let t1 = Instant::now();
        for _ in 0..n {
            app.tick(1.0 / 60.0);
            term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        }
        let both = t1.elapsed() / n;
        app.rain.clear();
        let mut frozen = crate::settings::Settings::default();
        frozen.set_speed(0);
        app.settings = frozen;
        let t2 = Instant::now();
        for _ in 0..n {
            term.draw(|f| crate::ui::draw(f, &app)).unwrap();
        }
        let empty = t2.elapsed() / n;
        eprintln!("step {step:?}  step+draw {both:?}  empty draw {empty:?} per frame");
    }
}
