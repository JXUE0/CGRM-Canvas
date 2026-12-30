<p align="left">
  <img src="assets/cgrm-canvas-logo.svg" alt="CGRM-Canvas Logo" width="56" height="56" align="left" style="margin-right: 14px;" />
</p>

# CGRM-Canvas — Deterministic `float64` Mathematical Image Synthesis

[![Release v0.1.0](https://img.shields.io/badge/Release-v0.1.0-0F5C5C?style=flat-square)](https://github.com/JXUE0/CGRM-Canvas/releases/tag/v0.1.0)
[![CGRM Core](https://img.shields.io/badge/Ecosystem-CGRM%20v1.2.0-B43E2F?style=flat-square)](https://github.com/JXUE0/CGRM)
[![Python 3.10+](https://img.shields.io/badge/Python-3.10%2B-3776AB?style=flat-square)](pyproject.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-12151C?style=flat-square)](LICENSE)

> **CGRM Ecosystem:** [CGRM Core (`v1.2.0`)](https://github.com/JXUE0/CGRM) · [CGRM-Sci-LoRA (`v1.0.0`)](https://github.com/JXUE0/CGRM-Sci-LoRA) · [Live Cloud Arena](https://cgrm.xuestudios.com/#arena)

**CGRM-Canvas** is a standalone, zero-`eval()` **IEEE-754 `float64` mathematical image synthesis engine** built as a visual coprocessor ("backpack") for LLMs.

Instead of generating noisy raster approximations through multi-gigabyte diffusion models, an LLM emits **~300–700 bytes of safe shader DSL**, and CGRM-Canvas renders it deterministically at **any resolution (`256×256`, `1920×1080`, `4096×4096`)** with **100% bit-identical `SHA-256` parity between CPU and GPU**.

---

## Gallery (100% Pure `float64` Formulas — Zero Diffusion, Zero Noise)

| Electric Dipole Field (`1920×1080` · `581 B` DSL · `119 ms` GPU) | 6-Petal Mandala (`1920×1080` · `467 B` DSL · `122 ms` GPU) |
| :---: | :---: |
| ![Electric Dipole 1920x1080](assets/hd_electric_dipole_1920x1080.png) | ![6-Petal Mandala 1920x1080](assets/hd_six_petal_mandala_1920x1080.png) |

| Crescent Moon over Ocean (`1920×1080` · `702 B` DSL) | Clifford `Cl(2,0)` Rosette (`256×256` · `260 B` DSL · `11.2 ms`) |
| :---: | :---: |
| ![Crescent Moon 1920x1080](assets/hd_crescent_ocean_1920x1080.png) | ![Clifford Rosette](assets/clifford_rosette.png) |

---

## Data Plots with Numbers from the Engine (`cgrm-figure`)

[`figure/`](figure/) is a Rust crate and command that draws data, fits and curves as SVG. The model names what to draw in one short command. Every number on the figure is calculated by the [CGRM](https://github.com/JXUE0/CGRM) engine, and a figure with mismatched units, missing data or an unknown name is refused.

| Physics: `g` from a pendulum | Biology: speed of an enzyme | Electronics: an RC filter |
| :---: | :---: | :---: |
| ![Period squared against length of a pendulum, with its fitted line and residuals](figure/examples/pendulum.svg) | ![Reaction rate against substrate, with its fitted curve](figure/examples/enzyme.svg) | ![Step response of an RC filter, with the time constant marked](figure/examples/rc.svg) |

```bash
cargo install --git https://github.com/JXUE0/CGRM-Canvas cgrm-figure
cgrm-figure figure/examples/pendulum.json -o pendulum.svg
```

It covers data plots and curves. Forces, circuits and fields are not in it yet. See [`figure/README.md`](figure/README.md).

---

## Level-2 Vector/SDF + Scientific Labels (`1920×1080` · Pure-Rust `rayon` Engine)

Each scene below was **compiled purely as mathematical `<cgrm>` DSL by a frontier LLM (Antigravity / AGY — zero diffusion model, zero image-generation weights)** and rendered deterministically on CPU by the pure-Rust Level-2 `CGRM-Canvas` kernel in [`CGRM-Lab`](https://github.com/JXUE0/CGRM-Lab) (`circle`, `ring`, `rect`, `ellipse`, `line`, `arrow`, `tri`, `grid`, `axes`, `noise`, `fbm` + deterministic 5×7 scientific bitmap `labels` supporting `± π ° µ Ω τ Δ λ → ² ³ √ ^ ·` + live scalar handoff from `CGRM-Sci`):

| RC Low-Pass Filter + Exact `τ = 0.47 s` Curve (`1,043 BPE tok` DSL · `677.6 ms`) | Solar System + Kepler 3rd Law (`730 BPE tok` DSL · `499.8 ms`) | Procedural `fbm` Mountain & Ocean Horizon (`810 BPE tok` DSL · `602.3 ms`) |
| :---: | :---: | :---: |
| ![RC Low-Pass Filter 1080p](assets/level2_rc_circuit_1080p.png) | ![Solar System Kepler 1080p](assets/level2_solar_kepler_1080p.png) | ![Procedural fbm Horizon 1080p](assets/level2_procedural_fbm_1080p.png) |

### Exact Frontier Compiler Token Cost & Compression (`Qwen2.5 BPE` · `1920×1080` CPU `rayon`)

Measured directly on the exact payloads emitted by the frontier LLM compiler (Antigravity / AGY) using the `Qwen2.5` BPE tokenizer (`XueStudios/CGRM-Sci-LoRA`):

| Scene (`1920×1080` · `2.07 MP`) | Compiler | Shader DSL (Bytes / **BPE**) | Full `<cgrm>` Payload (incl. `labels` + `Sci`) | CPU `1080p` Render | Compression vs `1080p` / `4K` RGB | Bit-Exact `SHA-256` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **1. RC Filter + `τ = 0.47 s` Curve** | AGY (Frontier LLM) | `1,519 B` (**`1,043 tok`**) | `2,538 B` (**`1,556 tok`**) | `677.6 ms` | `2,451×` / `9,804×` | `016e14ddf24bbd3a` |
| **2. Solar System + Kepler Law** | AGY (Frontier LLM) | `1,010 B` (**`730 tok`**) | `1,591 B` (**`1,029 tok`**) | `499.8 ms` | `3,910×` / `15,640×` | `d98d80412e32e01f` |
| **3. Procedural `fbm` Horizon** | AGY (Frontier LLM) | `1,190 B` (**`810 tok`**) | `1,426 B` (**`924 tok`**) | `602.3 ms` | `4,362×` / `17,450×` | `1f645fc0ac2fbf1e` |

- **Why this matters for small local models:** A frontier LLM (AGY) compiles a full multi-panel `1080p`/`4K` engineering diagram in **~924–1,556 output tokens** with zero visual diffusion weights. To bring this exact same compilation capability to fast local 7B models without burning thinking tokens, see **[`JXUE0/CGRM-Sci-LoRA`](https://github.com/JXUE0/CGRM-Sci-LoRA)** (`CGRM-Unified-LoRA v2` on `Qwen2.5-Coder-7B-Instruct`).

---

## Empirical Verification & 4K Performance (AMD Radeon RX 7800 XT)

### 1. Resolution Scaling (`float64`, 6-Source Wave Interference)

| Resolution | Pixels | CPU (`float64`) | **AMD RX 7800 XT (`float64`)** | Throughput | Speedup | **CPU == GPU Bit-Exact (`SHA-256`)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `256 × 256` | `0.07 MP` | `11.64 ms` | **`4.80 ms`** | `13.7 MP/s` | `2.4×` | **TRUE** |
| `512 × 512` | `0.26 MP` | `21.95 ms` | **`11.48 ms`** | `22.8 MP/s` | `1.9×` | **TRUE** |
| `1024 × 1024` | `1.05 MP` | `55.29 ms` | **`29.70 ms`** | `35.3 MP/s` | `1.9×` | **TRUE** |
| `2048 × 2048` | `4.19 MP` | `319.54 ms` | **`100.94 ms`** | `41.5 MP/s` | `3.2×` | **TRUE** |
| **`4096 × 4096`** | **`16.78 MP`** | `1,839.76 ms` | **`269.18 ms`** | **`62.3 MP/s`** | **`6.8×`** | **TRUE** *(50.3 MB RGB exact!)* |

### 2. Formal Accuracy & Integrity Suite (`pytest`)
- **Geometric IoU (`640×360` 16:9 circle `r=0.25`):** **`IoU = 1.0000`**, bounding box `[90, 90] px` (**`0 px`** aspect distortion).
- **Physical Dipole Localization:** sub-pixel centroid error **`0.155 px`** against analytical coordinates.
- **1-Bit Avalanche Integrity:** flipping 1 LSB in `1920×1080` (`6.22 MB` RGB) changes `raw_rgb_sha256` completely.
- **Built-in Visual Diagnostics (`diagnostics`):** returns `mean_luma`, `max_luma`, `quadrant_luma`, `center_rgb`, `clipped_white_pct`, and `near_black_pct` so even **text-only LLMs** detect dark/inverted renders and self-correct.

---

## Quickstart

```bash
pip install .

# Render a built-in preset to Full HD 16:9
cgrm-canvas render --preset electric_dipole -W 1920 -H 1080 -o dipole.png

# Render custom math DSL directly (aspect-preserving, zero eval)
cgrm-canvas render --code "rad=sqrt(x**2+y**2); ang=atan2(y,x); v=smoothstep(0.8,0.1,rad)*(0.5+0.5*cos(6*ang+14*rad)); r=0.05+0.9*v; g=0.07+0.75*v; b=0.10+0.68*sqrt(v)" -W 1024 -H 1024 -o mandala.png

# Run tests & 4K benchmark
pytest tests/ -v
python benchmarks/bench_4k.py
```

### Agent Skill
Install [`skills/cgrm-canvas/SKILL.md`](skills/cgrm-canvas/SKILL.md) so coding/chat agents can synthesize bit-exact scientific plots, fields, and procedural graphics in a single CLI call.

---

## Where CGRM-Canvas Fits vs. Diffusion Models

| Dimension | Diffusion (Flux, SDXL, Midjourney) | **CGRM-Canvas (`float64` DSL)** |
| :--- | :--- | :--- |
| **Bit-exact reproducibility** | No | **100% (`CPU == GPU SHA-256`)** |
| **Resolution** | Fixed (upscaler needed for 4K) | **Infinite** (`1920×1080`, `4096×4096`, 0 pixelation) |
| **Artifact size** | 2–15 MB raster | **~300–700 bytes** editable source |
| **Geometric / physical precision** | Approximate | **Exact IEEE-754 `float64`** (`IoU = 1.0000`) |
| **Photorealism (faces, photos)** | **Best-in-class** | Not applicable |

## License

[MIT License](LICENSE) — Xue Studios. The fonts inside `figure/` keep their own [SIL Open Font License](figure/fonts/).
