# vrain

Digital rain for your terminal, made to sit in a rice: the background stays transparent, the colors
can follow your terminal theme, and everything can be changed live with a vim-style `:` command line.
A sibling of [vfm](https://github.com/beamyyl/vfm) and vtorrent.

## Install

```sh
make install                  # ~/.local/bin
sudo make install             # /usr/bin
```

Building needs a Rust toolchain (edition 2024).

## Usage

```sh
vrain                         # green rain, katakana
vrain -c vaporwave -t kanji   # pink-to-cyan gradient, kanji
vrain -c rainbow -s 3         # every column its own color, slowly
vrain -c '#ff79c6' --nohead   # your own color, without the bright heads
vrain -m 'wake up, neo'       # a message in the middle (\n for a new line)
vrain -S                      # screensaver: any key quits
vrain --list                  # every color and character set, with samples
```

Any option below also works on the command line as `--name=value` (`--trail=30`, `--bg=#1e1e2e`),
and `--noname` turns one off (`--nostatus`).

### Keys

| Keys | Action |
| --- | --- |
| `1` … `9` | speed, slow to fast |
| `0` / `Space` | freeze. `Space` again picks up where you were, at the same speed |
| `c` `C` | next / previous color |
| `r` / `R` | rainbow (a hue per column) / cycle (the whole screen through every hue). Press again to go back |
| `t` `T` | next / previous character set |
| `+` `-` | more / fewer drops |
| `]` `[` | longer / shorter trails |
| `g` `G` | more / less flicker (characters changing as they fade); `G` down to 0 turns it off |
| `h` | bright heads on / off |
| `b` | bold: off, head, random, all |
| `u` | rain goes up instead of down |
| `v` | all drops at one speed / varied speeds |
| `m` | color mode: truecolor, 256, term |
| `x` | clear the screen |
| `:` | command line (below) |
| `?` `F1` | help |
| `q` `Esc` `Ctrl-c` | quit |

### Commands

| Command | Action |
| --- | --- |
| `:set color=#ff79c6 trail=30` | change options, several at once (`:set` alone shows the current ones) |
| `:color=pink`, `:nohead` | the same, without the `set` |
| `:w` | save everything as it is now to `~/.config/vrain/vrainrc` |
| `:reset` | back to the defaults |
| `:q` `:wq` | quit (`:wq` saves first) |

`Tab` completes option names and their values (`:set color=va` → `vaporwave`), and `↑` / `↓` go
through earlier commands.

## Options

| Option | Default | Meaning |
| --- | --- | --- |
| `speed=0-9` | `5` | 0 is frozen |
| `color=...` | `green` | a name, `#rrggbb`, a top-to-bottom gradient `#top:#bottom`, `rainbow` or `cycle` |
| `chars=...` | `matrix` | a character set, or `custom:<characters>` (`chars=custom:01` or `chars=custom:ﾈｵ`) |
| `colormode=...` | detected | `truecolor`: smooth fading. `256`: for terminals without 24-bit color. `term`: only your terminal's own 16 colors, so the rain follows your theme (pywal, wallust, base16...) |
| `density=0.7` | `0.7` | drops per column, on average |
| `trail=16` | `16` | trail length in cells |
| `glitch=0.4` | `0.4` | how often a lit character changes, per second; 0 is off |
| `head` / `nohead` | on | a bright head on each drop |
| `headcolor=auto` | `auto` | the head's color; auto is the rain's color, nearly white |
| `bold=head` | `head` | `off`, `head`, `random` or `all` |
| `huespeed=40` | `40` | degrees per second, for `rainbow` and `cycle` |
| `varied` / `novaried` | on | drops at different speeds |
| `direction=down` | `down` | or `up` |
| `fps=30` | `30` | frames per second (5-240). Higher is smoother fading but costs more CPU |
| `bg=none` | `none` | fill the background with `#rrggbb` instead of leaving it transparent |
| `message=...` | | text in the middle of the screen (`\n` for a new line); takes the rest of the line |
| `status` / `nostatus` | on | show what a key changed, in the corner |

**Colors:** green, cyan, blue, purple, magenta, pink, red, orange, yellow, white, rainbow, cycle,
and the gradients vaporwave, sunset, ocean, toxic, fire and ice. `vrain --list` shows them all.

**Character sets:** matrix (half-width katakana, digits and symbols), katakana, hiragana, kanji,
ascii, letters, digits, binary, hex, braille, blocks, greek, cyrillic, runes and math. hiragana and
kanji are double width, so they use every other column. Japanese sets need a font with those
characters (Noto Sans CJK, for one).

## vrainrc

`~/.config/vrain/vrainrc` holds `set` lines, run at startup. Lines starting with `"` or `#` are
comments. Three ways to get one with every option in it, each explained:

- `:w` inside vrain saves what's on screen (and overwrites the file, like vim).
- `vrain --write-config` writes one, but won't overwrite yours. Other options on the line go in too:
  `vrain -c vaporwave -t kanji --write-config`.
- `vrain --print-config` only prints it.

You can also write it by hand:

```vim
" pastel rain that follows the terminal theme
set color=pink colormode=term
set chars=kanji trail=24 density=0.5
set nostatus
```

Command-line options override vrainrc.
