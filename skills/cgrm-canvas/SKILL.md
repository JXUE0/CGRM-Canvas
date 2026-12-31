---
name: cgrm-canvas
description: Deterministic IEEE-754 float64 mathematical image synthesis engine for LLMs. Use whenever you need bit-exact procedural graphics, scientific field plots (dipoles, wave interference, fractals, geometric SDFs), resolution-independent 16:9 / 4K renders, verifiable PNG SHA-256 digests without diffusion noise, or a plot of measured data, a fit or a formula as SVG.
---

# CGRM-Canvas Skill

Render deterministic, resolution-independent `float64` images directly from compact mathematical DSL formulas using `cgrm-canvas`.

## 1. Install

```bash
pip install git+https://github.com/Xue-Studios/CGRM-Canvas.git
```

## 2. One-Shot Render Pattern

```bash
cgrm-canvas render --code 'rad=sqrt(x**2+y**2); ang=atan2(y,x); v=smoothstep(0.8,0.1,rad)*(0.5+0.5*cos(6*ang+14*rad)); r=0.05+0.9*v; g=0.07+0.75*v; b=0.10+0.68*sqrt(v)' -W 1920 -H 1080 -o out.png
```

### Coordinate System & Primitives
- `x, y`: continuous `float64` coordinates (`y ∈ [-1, 1]`, `x ∈ [-W/H, +W/H]` so circles stay circular at any aspect ratio). **`y` grows downward:** `y < 0` is the top half, so a sky is `y < 0` and a function `f(x)` is drawn at `-f(x)`.
- Constants: `pi`, `tau`.
- Operators: `+`, `-`, `*`, `/`, `**`, `<`, `>`, `<=`, `>=`, `==`, `and`, `or`, `not`.
- Functions: `sqrt`, `sin`, `cos`, `tan`, `exp`, `log`, `log10`, `abs`, `inv`, `min`, `max`, `atan2(y, x)`, `clamp(v, lo, hi)`, `smoothstep(e0, e1, x)`, `mix(a, b, t)`.
- Comparisons give 1 or 0 and read as in Python: `0.3 < rad < 0.5` is a ring, and `not rad < 0.5` is everything outside.
- Assign all three channels `r`, `g`, `b` in `[0.0, 1.0]`, never 0 to 255. With none of them, the last value is drawn as gray. Never use `r` for a radius: call it `rad`.
- Capitals make no difference in a name, so `R` and `r` can't both be used.
- There is no `//`, `%`, `floor` or `^`. `#` starts a comment that takes the rest of the line: put comments on a line of their own.
- `x` and `y` move in steps, so `y == 0` may meet no pixel. Draw a line with a width: `abs(y) < 0.01`.
- For a transparent background, assign `alpha` too (`0` invisible, `1` opaque). Without it, the PNG is opaque. `a` is an ordinary name.

## 3. Visual Diagnostics Feedback Loop

Every `cgrm-canvas render` call prints a compact JSON audit including `warnings`, `png_sha256` and `diagnostics` (`mean_luma`, `max_luma`, `quadrant_luma`, `center_rgb`, `near_black_pct`). If `max_luma < 0.25` or `near_black_pct > 95`, adjust brightness/signs and re-render before presenting the final image. Read `warnings` first: each one says what to change. In a transparent picture, a pixel counts in `diagnostics` as much as it can be seen.

## 4. Data Plots, Fits and Curves (`cgrm-figure`)

Don't draw a data plot with the formulas above. Use the `cgrm-figure` command, which takes the numbers from the CGRM engine:

```bash
cargo install --git https://github.com/Xue-Studios/CGRM-Canvas cgrm-figure
cgrm-figure guide                        # the commands of a figure
cgrm-figure payload.json -o figure.svg   # add -w 960 for a wide page
```

`payload.json` is an array of CGRM commands that ends in one `figure`:

```json
[
  {"op":"assert","s":"L","r":"x","o":[0.4,0.6,0.8,1.0],"unit":"m"},
  {"op":"assert","s":"T","r":"y","o":[1.2,1.47,1.74,1.97],"unit":"s","err":0.01},
  {"op":"eval","code":"f=fit_line(L,T**2); g=4*pi**2/f_slope"},
  {"op":"figure","code":"title(\"Gravity from a pendulum\"); plot(L,T**2,f); residuals(f); show(g)"}
]
```

It prints a summary with the results and the `notes` that they depend on: report those too. If it answers `"ok":false`, read `error` and `hint`, correct the commands and run it again. Never edit the numbers in the SVG.
