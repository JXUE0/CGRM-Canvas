---
name: cgrm-canvas
description: Deterministic IEEE-754 float64 mathematical image synthesis engine for LLMs. Use whenever you need bit-exact procedural graphics, scientific field plots (dipoles, wave interference, fractals, geometric SDFs), resolution-independent 16:9 / 4K renders, or verifiable PNG SHA-256 digests without diffusion noise.
---

# CGRM-Canvas Skill

Render deterministic, resolution-independent `float64` images directly from compact mathematical DSL formulas using `cgrm-canvas`.

## 1. Install

```bash
pip install git+https://github.com/JXUE0/CGRM-Canvas.git
```

## 2. One-Shot Render Pattern

```bash
cgrm-canvas render --code 'rad=sqrt(x**2+y**2); ang=atan2(y,x); v=smoothstep(0.8,0.1,rad)*(0.5+0.5*cos(6*ang+14*rad)); r=0.05+0.9*v; g=0.07+0.75*v; b=0.10+0.68*sqrt(v)' -W 1920 -H 1080 -o out.png
```

### Coordinate System & Primitives
- `x, y`: continuous `float64` coordinates (`y ∈ [-1, 1]`, `x ∈ [-W/H, +W/H]` so circles stay circular at any aspect ratio).
- Constants: `pi`, `tau`.
- Operators: `+`, `-`, `*`, `/`, `**`, `<`, `>`, `<=`, `>=`, `==`, `and`, `or`, `not`.
- Functions: `sqrt`, `sin`, `cos`, `tan`, `exp`, `log`, `log10`, `abs`, `inv`, `min`, `max`, `atan2(y, x)`, `clamp(v, lo, hi)`, `smoothstep(e0, e1, x)`, `mix(a, b, t)`.
- Assign RGB channels `r`, `g`, `b` in `[0.0, 1.0]`.

## 3. Visual Diagnostics Feedback Loop

Every `cgrm-canvas render` call prints a compact JSON audit including `png_sha256` and `diagnostics` (`mean_luma`, `max_luma`, `quadrant_luma`, `center_rgb`, `near_black_pct`). If `max_luma < 0.25` or `near_black_pct > 95`, adjust brightness/signs and re-render before presenting the final image.
