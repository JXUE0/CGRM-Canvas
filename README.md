<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/cgrm-canvas-logo-dark.svg" />
    <img src="assets/cgrm-canvas-logo.svg" alt="CGRM-Canvas" width="72" height="72" />
  </picture>
</p>

# CGRM-Canvas: plots and pictures from formulas

Your model writes a short command. CGRM-Canvas draws it, and the same command gives the same picture every time.

<picture>
  <source media="(max-width: 700px)" srcset="figure/examples/pendulum.svg" />
  <img src="figure/examples/pendulum-wide.svg" alt="Period squared against length of a pendulum, with its fitted line, its residuals and the value of g" width="760" />
</picture>

*Seven measurements of a pendulum. The model named what to draw. CGRM calculated the line, g and its uncertainty.*

**[Plots](#plots-of-data)** | **[Pictures](#pictures-from-formulas)** | **[CGRM](https://github.com/Xue-Studios/CGRM)** | [Apache License 2.0](LICENSE)

There are two programs here:

- **`cgrm-figure`** draws data, fits and curves as SVG. Every number on the figure comes from the CGRM engine.
- **`cgrm-canvas`** draws a picture as PNG from a formula for the color of each point.

---

## Plots of data

| An enzyme | An RC filter |
| :---: | :---: |
| <img src="figure/examples/enzyme.svg" alt="Reaction rate against substrate, with its fitted curve" width="340" /> | <img src="figure/examples/rc.svg" alt="Step response of an RC filter, with the time constant marked" width="340" /> |

You need [Rust](https://rustup.rs/):

```bash
git clone https://github.com/Xue-Studios/CGRM-Canvas && cd CGRM-Canvas
cargo install --path figure
cgrm-figure figure/examples/pendulum.json -o pendulum.svg -w 960
```

A figure is drawn whole or not at all. With lists of different lengths, units that don't match or an unknown name, it answers with what is wrong, so the model can correct it.

It can't tell whether the data are true, or whether the model chose the right formula. It draws data plots and curves. Forces, circuits and fields are not in it yet.

The commands, the sources of the data and the use from Rust or WebAssembly are in [`figure/README.md`](figure/README.md).

---

## Pictures from formulas

| Two electric charges | A moon over the sea |
| :---: | :---: |
| <img src="assets/hd_electric_dipole_1920x1080.png" alt="Rings around two charges, one orange and one blue" width="400" /> | <img src="assets/hd_crescent_ocean_1920x1080.png" alt="A crescent moon and its reflection on dark water" width="400" /> |
| A formula of 581 bytes | A formula of 702 bytes |

You need Python 3.10 or later. It installs PyTorch, which is a large download:

```bash
pip install git+https://github.com/Xue-Studios/CGRM-Canvas.git
cgrm-canvas render --preset electric_dipole -W 1920 -H 1080 -o dipole.png
```

Or write your own. `x` and `y` are the position, and `r`, `g` and `b` the color, from 0 to 1. The middle is `(0, 0)`, and `y` grows downward:

```bash
cgrm-canvas render --code "rad=sqrt(x**2+y**2); ang=atan2(y,x); v=smoothstep(0.8,0.1,rad)*(0.5+0.5*cos(6*ang+14*rad)); r=0.05+0.9*v; g=0.07+0.75*v; b=0.10+0.68*sqrt(v)" -W 1024 -H 1024 -o mandala.png
```

- **Safe:** it reads the formula with its own parser and never runs it as code.
- **Any size** up to 8192 × 8192, drawn from the formula and not enlarged. It is calculated in groups of rows, so a large picture doesn't need more memory for each name of the formula.
- **It describes what it drew:** each run prints the brightness of each quarter, the center color and a SHA-256 of the picture, so a model that can't see images notices a black or empty one. Its `warnings` say what a formula did that was probably not meant, such as colors far above 1.

It isn't for photos or faces, and it has no text or ready-made shapes. For a plot with axes, use `cgrm-figure`.

---

## With an agent

[`skills/cgrm-canvas/SKILL.md`](skills/cgrm-canvas/SKILL.md) teaches a coding or chat agent to use both programs.

## More detail

<details>
<summary><strong>Is it really the same picture every time?</strong></summary>

- **Plots:** the tests compare each example with its saved file, byte by byte, on Linux, Windows and macOS.
- **Pictures:** the tests draw the same formula twice and compare the SHA-256. On a computer with a supported GPU they also compare it with the CPU. The automatic tests have no GPU, so that comparison was made on one card, the one below. Another card could differ in some pixels.

</details>

<details>
<summary><strong>How long a picture takes</strong></summary>

Version 0.1.0 on one computer with an AMD Radeon RX 7800 XT, drawing six waves that cross. The picture was the same on the CPU and the GPU at every size.

| Size | CPU | GPU |
| :--- | ---: | ---: |
| 256 × 256 | 11.64 ms | 4.80 ms |
| 512 × 512 | 21.95 ms | 11.48 ms |
| 1024 × 1024 | 55.29 ms | 29.70 ms |
| 2048 × 2048 | 319.54 ms | 100.94 ms |
| 4096 × 4096 | 1,839.76 ms | 269.18 ms |

These times leave out saving the PNG. `python benchmarks/bench_4k.py` measures yours. It draws the two charges instead of the waves, so the times are not comparable one to one.

</details>

<details>
<summary><strong>Run the tests</strong></summary>

```bash
pip install -e ".[dev]" && pytest tests/ -v
cd figure && cargo test
```

</details>

---

[Apache License 2.0](LICENSE), with a [notice](NOTICE). The fonts inside `figure/` keep their own [SIL Open Font License](figure/fonts/). Version 0.1.0 was published under the MIT License, and stays under it.

By [Xue Studios](https://xuestudios.com/). Related projects: [CGRM](https://github.com/Xue-Studios/CGRM) (the calculator), [CGRM-Lab](https://github.com/Xue-Studios/CGRM-Lab) (desktop app, with its own drawing engine for scenes with labels) and [CGRM-Sci-LoRA](https://github.com/Xue-Studios/CGRM-Sci-LoRA) (a small model trained to write CGRM commands).
