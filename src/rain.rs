//! The simulation: drops fall down columns and light up cells, which fade behind them.

use crate::settings::{Direction, Settings};

#[derive(Clone, Copy, Default)]
pub struct Cell {
    pub ch: char,
    /// 1 when a drop just passed, fading to 0
    pub life: f32,
    /// a drop's head is on it
    pub head: bool,
    /// bold=random picks this when the character is written
    pub bold: bool,
}

struct Drop {
    x: u16,
    /// cells fallen from the start edge
    pos: f32,
    /// the last row lit, in fallen-cells
    last: i32,
    mul: f32,
}

/// xorshift64*: plenty random for rain, and no dependency
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Rng {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Rng(seed | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

pub struct Rain {
    pub w: u16,
    pub h: u16,
    pub cells: Vec<Cell>,
    drops: Vec<Drop>,
    pub rng: Rng,
}

impl Rain {
    pub fn new(w: u16, h: u16) -> Rain {
        Rain { w, h, cells: vec![Cell::default(); w as usize * h as usize], drops: vec![], rng: Rng::new() }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        if (w, h) == (self.w, self.h) {
            return;
        }
        let mut cells = vec![Cell::default(); w as usize * h as usize];
        // keep what still fits, so a resize doesn't wipe the screen
        for y in 0..h.min(self.h) {
            for x in 0..w.min(self.w) {
                cells[y as usize * w as usize + x as usize] = self.cells[y as usize * self.w as usize + x as usize];
            }
        }
        self.cells = cells;
        self.drops.retain(|d| d.x < w);
        self.w = w;
        self.h = h;
    }

    pub fn clear(&mut self) {
        self.cells.iter_mut().for_each(|c| *c = Cell::default());
        self.drops.clear();
    }

    pub fn cell(&self, x: u16, y: u16) -> &Cell {
        &self.cells[y as usize * self.w as usize + x as usize]
    }

    fn row(&self, fallen: i32, dir: Direction) -> Option<u16> {
        if fallen < 0 || fallen >= self.h as i32 {
            return None;
        }
        Some(match dir {
            Direction::Down => fallen as u16,
            Direction::Up => self.h - 1 - fallen as u16,
        })
    }

    /// Run the rain on until the screen is full, as if it had been raining all along.
    pub fn prewarm(&mut self, s: &Settings) {
        let v = s.cells_per_sec().max(1.0);
        let secs = (self.h as f32 + s.trail) / v;
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        while t < secs {
            self.step(dt, s, true);
            t += dt;
        }
    }

    pub fn step(&mut self, dt: f32, s: &Settings, force: bool) {
        let v = s.cells_per_sec();
        if v == 0.0 && !force {
            return;
        }
        let v = v.max(1.0);
        let chars = &s.charset.chars;

        // fade, and flicker
        let fade = v / s.trail.max(1.0) * dt;
        let glitch = s.glitch * dt;
        for c in &mut self.cells {
            if c.life > 0.0 {
                c.life -= fade;
                if c.life <= 0.0 {
                    *c = Cell::default();
                } else if glitch > 0.0 && self.rng.f() < glitch {
                    c.ch = chars[self.rng.below(chars.len())];
                }
            }
        }

        // fall
        let step_x = if s.charset.wide { 2 } else { 1 };
        let mut drops = std::mem::take(&mut self.drops);
        for d in &mut drops {
            d.pos += v * d.mul * dt;
            let now = d.pos as i32;
            if now == d.last {
                continue;
            }
            if let Some(y) = self.row(d.last, s.direction) {
                self.cells[y as usize * self.w as usize + d.x as usize].head = false;
            }
            for r in d.last + 1..=now {
                let Some(y) = self.row(r, s.direction) else { continue };
                let bold = self.rng.f() < 0.3;
                let ch = chars[self.rng.below(chars.len())];
                let c = &mut self.cells[y as usize * self.w as usize + d.x as usize];
                *c = Cell { ch, life: 1.0, head: r == now, bold };
            }
            d.last = now;
        }
        drops.retain(|d| d.last < self.h as i32);

        // new drops: about `density` of them in each column at a time
        let rate = s.density * v / (self.h as f32 + s.trail);
        let p = rate * dt;
        for x in (0..self.w.saturating_sub(step_x - 1)).step_by(step_x as usize) {
            if self.rng.f() >= p {
                continue;
            }
            // not on top of a drop that has only just started
            if drops.iter().any(|d| d.x == x && d.last < 3) {
                continue;
            }
            let mul = if s.varied { 0.55 + self.rng.f() * 0.9 } else { 1.0 };
            drops.push(Drop { x, pos: -self.rng.f(), last: -1, mul });
        }
        self.drops = drops;
    }

    /// after a switch to wide characters, odd columns can't hold them
    pub fn fix_columns(&mut self, wide: bool) {
        if !wide {
            return;
        }
        self.drops.retain(|d| d.x % 2 == 0);
        for y in 0..self.h {
            for x in (1..self.w).step_by(2) {
                self.cells[y as usize * self.w as usize + x as usize] = Cell::default();
            }
        }
        // a wide char in the last column would be cut in half
        if self.w % 2 == 1 {
            let x = self.w - 1;
            self.drops.retain(|d| d.x != x);
            for y in 0..self.h {
                self.cells[y as usize * self.w as usize + x as usize] = Cell::default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_and_freezes() {
        let s = Settings::default();
        let mut r = Rain::new(80, 24);
        r.prewarm(&s);
        let lit = r.cells.iter().filter(|c| c.life > 0.0).count();
        assert!(lit > 80 * 24 / 10, "only {lit} lit");

        let mut frozen = Settings::default();
        frozen.set_speed(0);
        let before: Vec<(char, f32)> = r.cells.iter().map(|c| (c.ch, c.life)).collect();
        for _ in 0..30 {
            r.step(1.0 / 60.0, &frozen, false);
        }
        let after: Vec<(char, f32)> = r.cells.iter().map(|c| (c.ch, c.life)).collect();
        assert!(before == after, "speed 0 must freeze everything");
    }

    #[test]
    fn wide_uses_even_columns() {
        let mut s = Settings::default();
        s.set("chars=kanji").unwrap();
        let mut r = Rain::new(41, 20);
        r.prewarm(&s);
        for y in 0..20 {
            for x in (1..41).step_by(2) {
                assert_eq!(r.cell(x, y).life, 0.0, "odd column {x} lit");
            }
        }
    }

    #[test]
    fn up() {
        let mut s = Settings::default();
        s.set("direction=up").unwrap();
        let mut r = Rain::new(10, 30);
        for _ in 0..20 {
            r.step(1.0 / 60.0, &s, false);
        }
        // only the bottom has rain yet
        let top = (0..10).filter(|&x| r.cell(x, 0).life > 0.0).count();
        assert_eq!(top, 0);
    }

    #[test]
    fn resize_keeps_cells() {
        let s = Settings::default();
        let mut r = Rain::new(30, 10);
        r.prewarm(&s);
        r.resize(10, 5);
        r.step(1.0 / 60.0, &s, false);
        r.resize(100, 50);
        r.step(1.0 / 60.0, &s, false);
        assert_eq!(r.cells.len(), 5000);
    }
}
