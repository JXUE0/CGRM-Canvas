# cgrm-figure

Scientific figures whose numbers come from the [CGRM](https://github.com/Xue-Studios/CGRM) engine. A model writes the data and one short command, the engine calculates, and this crate draws the plot as SVG.

![Period squared against length of a pendulum, with its fitted line and residuals](examples/pendulum-wide.svg)

```json
[
  {"op":"assert","s":"L","r":"x","o":[0.4,0.5,0.6,0.7,0.8,0.9,1],"unit":"m"},
  {"op":"assert","s":"T","r":"y","o":[1.2,1.35,1.47,1.63,1.74,1.86,1.97],"unit":"s","err":0.01},
  {"op":"eval","code":"f=fit_line(L,T**2); g=4*pi**2/f_slope"},
  {"op":"figure","code":"title(\"Gravity from a pendulum\"); plot(L,T**2,f); residuals(f); show(g,f_slope,f_intercept)"}
]
```

The payload is what CGRM already takes (`assert`, `eval`) plus one `figure` at the end. That whole example is 160 tokens (`o200k_base`), and the instructions for the model, [`src/guide.md`](src/guide.md), are 204.

## Commands

| Command | What it does |
| :--- | :--- |
| `title("words")` | Names the figure. |
| `label(x, "words")` | Names an axis. |
| `plot(x, y)` or `plot(x, y, f)` | Draws two lists, and `f`, a `fit_line`, `fit_poly` or `fit_curve` of the same lists. Error bars come from `err`. |
| `residuals(f)` | Adds what is left after the fit, on its own axis. |
| `curve(expression, variable, from, to)` | Draws a formula. A fifth argument names what it calculates, as in `V_out/V_in`. |
| `mark(value)` | Points at the curve and writes its value there. |
| `show(a, b)` | Writes results with their unit and uncertainty. |

Any value can end in a unit: `plot(t in ms, V)`, `show(k in 1/min)`. The engine converts it.

`support`, `line`, `body`, `angle`, `vector`, `part`, `field` and `point` are kept for the next figures: forces, circuits and fields. This version refuses them.

## What it refuses

A figure is drawn whole or not at all. The answer says what is wrong, in JSON, so a model can correct it:

| Payload | Answer |
| :--- | :--- |
| Lists of different lengths | `x has 3 values and y has 2.` |
| Metres on an axis of seconds | `x is in s, which can't be shown in m.` |
| A name that nobody declared | `Variable 'z' is not defined.` |
| A number typed in a title | `A figure's text can't hold a typed number, got '9' in "g = 9.8 m/s²".` |
| A formula that divides by zero | `Division by zero. (value 0 of the list)` |

It also refuses a curve that is faster than the drawing can follow, a result calculated from data that were given again later, an empty list, a value that is not finite, a fit of other data, data that changed after the fit, a mark outside the curve, and a letter that the fonts don't have. A fit that misses its points is drawn with a visible warning.

The renderer can't tell whether the data are true, or whether the model chose the right formula.

## Use

```bash
cargo install --git https://github.com/Xue-Studios/CGRM-Canvas cgrm-figure
cgrm-figure examples/pendulum.json -o pendulum.svg          # 380 px, for a phone
cgrm-figure examples/pendulum.json -o pendulum.svg -w 960   # wide
cgrm-figure guide                                           # instructions for a model
```

From Rust, `cgrm_figure::render(&payload, 380.0)` returns the SVG, a description for `alt`, the results and the engine's notes.

A program that already has a CGRM engine passes its own, and links no second copy. This also builds for WebAssembly:

```toml
cgrm-figure = { git = "https://github.com/Xue-Studios/CGRM-Canvas", default-features = false }
```

```rust
let figure = cgrm_figure::render_with(&mut |command| my_engine.run(command), &payload, width)?;
```

The engine must start empty. The crate lives in this repository and not inside CGRM because CGRM's own program could not depend on a crate that depends on CGRM. The engine version is pinned in `Cargo.toml`, since a new engine can change a number.

## The same figure everywhere

The SVG is the same, byte by byte, in the Linux, Windows and macOS runs of this repository's tests, which compare the examples with the files in [`examples/`](examples/). That is a test and not a proof: a platform with another math library could differ in the last digit of a coordinate.

Type is drawn as outlines from fonts inside the crate, so a figure doesn't depend on the fonts of a device. The SVG has only `rect`, `path` and `circle`, with a `title` and a `desc` for screen readers.

After a change that is meant to be seen, run `UPDATE_GOLDEN=1 cargo test` and look at the new figures.

## Data of the examples

- **Pendulum:** periods measured with a stopwatch by Manop et al. (2025), [Research Square preprint rs-5981143](https://doi.org/10.21203/rs.3.rs-5981143/v1), table 3, CC BY 4.0. The ±0.01 s is the resolution of their table, and not an uncertainty that they give.
- **Enzyme:** treated cells of the `Puromycin` data in R's `datasets`, from Treloar (1974), in Bates and Watts (1988), *Nonlinear Regression Analysis and Its Applications*, appendix A1.3.
- **Dinitrogen pentoxide:** Daniels and Johnston (1921), *The Thermal Decomposition of Gaseous Nitrogen Pentoxide*, J. Am. Chem. Soc., tables VI and VII. They give 24,700 calories, which is 103.3 kJ/mol. The figure gives 103.1 ± 0.5.
- **RC filter:** a formula, with no measured data.

## Licences

The code is under the [Apache License 2.0](../LICENSE). The fonts are under the SIL Open Font License 1.1:

- **Host Grotesk**, reduced to the characters that a figure uses: [`fonts/OFL-HostGrotesk.txt`](fonts/OFL-HostGrotesk.txt).
- **CGRM Math**, a reduced copy of GFS Neohellenic, which keeps that name reserved for the original: [`fonts/OFL-GFSNeohellenic.txt`](fonts/OFL-GFSNeohellenic.txt).

[`scripts/build_figure_fonts.py`](../scripts/build_figure_fonts.py) rebuilds both from the originals.
