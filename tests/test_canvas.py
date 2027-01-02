"""Automated test suite for CGRM-Canvas: bit-exact parity, IoU 1.0, dipole physics, and DSL safety."""
from __future__ import annotations

import hashlib

import pytest
import torch

from cgrm_canvas import CanvasDSLError, PRESET_ANIMATIONS, PRESET_SCENES, render_animation, render_canvas


def test_dsl_rejects_unsafe_or_unknown_calls() -> None:
    with pytest.raises(CanvasDSLError):
        render_canvas("__import__('os').system('echo hi')", 16, 16, device="cpu")
    with pytest.raises(CanvasDSLError):
        render_canvas("r = unknown_fn(x)", 16, 16, device="cpu")
    with pytest.raises(CanvasDSLError):
        render_canvas("   ", 16, 16, device="cpu")


def test_shader_primitives_and_cpu_gpu_bit_exact_parity() -> None:
    code = (
        "ang = atan2(y, x); "
        "rad = sqrt(x**2 + y**2); "
        "ring = smoothstep(0.75, 0.15, rad); "
        "pet = clamp(0.5 + 0.5 * cos(6 * ang + 12 * rad), 0.0, 1.0); "
        "v = min(ring, pet); "
        "r = mix(0.05, 0.92, v); "
        "g = max(0.07, 0.74 * v); "
        "b = max(0.10, 0.68 * v)"
    )
    cpu1 = render_canvas(code, 256, 256, device="cpu")
    cpu2 = render_canvas(code, 256, 256, device="cpu")
    assert cpu1["raw_rgb_sha256"] == cpu2["raw_rgb_sha256"]
    assert cpu1["png_sha256"] == cpu2["png_sha256"]

    if torch.cuda.is_available():
        gpu = render_canvas(code, 256, 256, device="cuda")
        assert gpu["raw_rgb_sha256"] == cpu1["raw_rgb_sha256"]
        assert gpu["png_sha256"] == cpu1["png_sha256"]


def test_geometric_iou_exact_and_16_9_circularity() -> None:
    w, h = 640, 360
    code = "d = sqrt((x - 0.4)**2 + (y + 0.3)**2); m = d <= 0.25; r = m; g = m; b = m"
    res = render_canvas(code, w, h, device="auto", preserve_aspect=True)

    aspect = w / h
    xs = torch.linspace(-aspect, aspect, w, dtype=torch.float64)
    ys = torch.linspace(-1.0, 1.0, h, dtype=torch.float64)
    gy, gx = torch.meshgrid(ys, xs, indexing="ij")
    gt_mask = torch.sqrt((gx - 0.4) ** 2 + (gy + 0.3) ** 2) <= 0.25

    rgb = torch.frombuffer(bytearray(res["rgb_bytes"]), dtype=torch.uint8).reshape(h, w, 3)
    got_mask = rgb[..., 0] > 127
    iou = int((gt_mask & got_mask).sum().item()) / int((gt_mask | got_mask).sum().item())
    assert iou == 1.0

    ys_hit, xs_hit = torch.where(got_mask)
    px_w = int(xs_hit.max().item() - xs_hit.min().item() + 1)
    px_h = int(ys_hit.max().item() - ys_hit.min().item() + 1)
    assert abs(px_w - px_h) <= 1


def test_electric_dipole_subpixel_localization() -> None:
    w, h = 640, 360
    code = (
        "d1 = sqrt((x + 0.55)**2 + y**2 + 0.001); "
        "d2 = sqrt((x - 0.55)**2 + y**2 + 0.001); "
        "r = exp(-((d1 / 0.12)**2)); g = 0.0; b = exp(-((d2 / 0.12)**2))"
    )
    res = render_canvas(code, w, h, device="auto", preserve_aspect=True)
    rgb = torch.frombuffer(bytearray(res["rgb_bytes"]), dtype=torch.uint8).reshape(h, w, 3)
    ry_all, rx_all = torch.where(rgb[..., 0] == rgb[..., 0].max())
    by_all, bx_all = torch.where(rgb[..., 2] == rgb[..., 2].max())
    rx, ry = float(rx_all.float().mean().item()), float(ry_all.float().mean().item())
    bx, by = float(bx_all.float().mean().item()), float(by_all.float().mean().item())

    aspect = w / h
    exp_rx = ((-0.55 + aspect) / (2.0 * aspect)) * (w - 1)
    exp_bx = ((0.55 + aspect) / (2.0 * aspect)) * (w - 1)
    exp_y = 0.5 * (h - 1)
    assert abs(rx - exp_rx) + abs(ry - exp_y) <= 0.6
    assert abs(bx - exp_bx) + abs(by - exp_y) <= 0.6


def test_presets_and_one_bit_avalanche() -> None:
    for name, code in PRESET_SCENES.items():
        res = render_canvas(code, 128, 128, device="cpu")
        assert res["ok"] and res["png_sha256"] and res["diagnostics"]["max_luma"] > 0.2, name

    base = render_canvas(PRESET_SCENES["exact_point"], 128, 128, device="cpu")
    flipped = bytearray(base["rgb_bytes"])
    flipped[0] ^= 1
    assert hashlib.sha256(bytes(flipped)).hexdigest() != base["raw_rgb_sha256"]


def test_alpha_transparency_rgba_png_and_backward_compat() -> None:
    # 1. Without `alpha`, PNG IHDR color_type MUST stay 2 (RGB8 opaque)
    opaque = render_canvas("r = 0.2; g = 0.5; b = 0.8", 32, 32, device="cpu")
    assert opaque["has_alpha"] is False
    assert opaque["png_bytes"][25] == 2  # IHDR byte 9 = color type 2 (RGB)

    # 2. With `alpha` (SDF smoothstep circle), PNG IHDR color_type MUST be 6 (RGBA8)
    code = (
        "rad = sqrt(x**2 + y**2); "
        "alpha = smoothstep(0.60, 0.45, rad); "
        "r = 0.12; g = 0.86; b = 0.72"
    )
    res = render_canvas(code, 128, 128, device="cpu")
    assert res["has_alpha"] is True
    assert res["png_bytes"][25] == 6  # IHDR byte 9 = color type 6 (RGBA)
    rgba = torch.frombuffer(bytearray(res["rgba_bytes"]), dtype=torch.uint8).reshape(128, 128, 4)
    assert int(rgba[0, 0, 3].item()) == 0          # corner 100% transparent
    assert int(rgba[64, 64, 3].item()) == 255      # center 100% opaque
    assert res["diagnostics"]["transparent_pct"] > 50.0
    assert res["diagnostics"]["semitransparent_pct"] > 1.0  # smooth anti-aliased edge
    assert res["diagnostics"]["opaque_pct"] > 10.0


@pytest.mark.parametrize(
    ("with_a", "with_another_name"),
    [
        # An angle
        ("a = atan2(y, x); v = 0.5 + 0.5 * sin(6 * a); r = v; g = v; b = v",
         "ang = atan2(y, x); v = 0.5 + 0.5 * sin(6 * ang); r = v; g = v; b = v"),
        # An acceleration, in the path of a thrown ball
        ("a = 9.8; v = smoothstep(0.1, 0.0, abs(y - 0.05 * a * x * x)); r = v; g = v; b = v",
         "acc = 9.8; v = smoothstep(0.1, 0.0, abs(y - 0.05 * acc * x * x)); r = v; g = v; b = v"),
    ],
)
def test_a_is_an_ordinary_name(with_a: str, with_another_name: str) -> None:
    res = render_canvas(with_a, 96, 54, device="cpu")
    same = render_canvas(with_another_name, 96, 54, device="cpu")
    assert res["has_alpha"] is False
    assert res["png_bytes"][25] == 2
    assert res["png_sha256"] == same["png_sha256"]


def test_a_and_alpha_in_the_same_drawing() -> None:
    code = "a = atan2(y, x); v = 0.5 + 0.5 * sin(6 * a); r = v; g = v; b = v; alpha = sqrt(x**2 + y**2) < 0.5"
    res = render_canvas(code, 64, 64, device="cpu")
    rgba = torch.frombuffer(bytearray(res["rgba_bytes"]), dtype=torch.uint8).reshape(64, 64, 4)
    assert res["has_alpha"] is True
    assert int(rgba[0, 0, 3].item()) == 0
    assert int(rgba[32, 32, 3].item()) == 255
    assert res["diagnostics"]["semitransparent_pct"] == 0.0  # the angle does not reach the alpha channel


def test_transparent_preset_stays_transparent() -> None:
    res = render_canvas(PRESET_SCENES["transparent_atom"], 128, 128, device="cpu")
    assert res["png_bytes"][25] == 6
    assert res["diagnostics"]["transparent_pct"] > 10.0


def _same(code: str, meant: str) -> bool:
    return render_canvas(code, 65, 65, device="cpu")["raw_rgb_sha256"] == render_canvas(meant, 65, 65, device="cpu")["raw_rgb_sha256"]


def test_comparisons_read_as_in_python() -> None:
    rad, gray = "rad = sqrt(x**2 + y**2); v = ", "; r = v; g = v; b = v"
    assert _same(rad + "0.3 < rad < 0.5" + gray, rad + "(0.3 < rad) and (rad < 0.5)" + gray)
    assert _same(rad + "not rad < 0.5" + gray, rad + "rad >= 0.5" + gray)
    assert _same("v = -0.5 <= x < 0.2 < y + 1" + gray, "v = (-0.5 <= x) and (x < 0.2) and (0.2 < y + 1)" + gray)


def test_a_name_that_the_program_assigns_is_its_own() -> None:
    gray = "; r = v; g = v; b = v"
    assert _same("tau = 0.3; v = exp(-(x + 1) / tau)" + gray, "t0 = 0.3; v = exp(-(x + 1) / t0)" + gray)


@pytest.mark.parametrize(
    ("code", "word"),
    [
        ("v = x // 0.1; r = v; g = v; b = v", "integer division"),
        ("r = 0.8; g = 0.2; # warm; b = 0.1", "hides 'b = 0.1'"),
        ("r = x**2 + y**2 < 0.25", "does not assign g, b"),
        ("r = 0.1; g = 0.8; blue = 0.1", "does not assign b"),
        ("alpha = x < 0", "does not assign r, g, b"),
        ("R = 0.5; r = x < R; g = 0; b = 0", "same name"),
        ("v = depth * 2", "Unknown variable 'depth'"),
        ("v = " + "(" * 2000 + "x" + ")" * 2000, "nested too deep"),
        ("v = " + "+".join(["x"] * 3000), "name"),
    ],
)
def test_what_would_draw_something_else_is_refused(code: str, word: str) -> None:
    with pytest.raises(CanvasDSLError, match=word.replace("(", r"\(")):
        render_canvas(code, 32, 32, device="cpu")


def test_comments_on_their_own_line_or_after_a_statement() -> None:
    plain = "r = 0.8; g = x > 0; b = 0.1"
    assert _same("# a warm half; and a cold one\nr = 0.8; // warm\ng = x > 0 // right side\nb = 0.1", plain)


@pytest.mark.parametrize(
    ("code", "word"),
    [
        ("m = x < 0; r = 220 * m; g = 120 * m; b = 40 * m", "r up to 220"),
        ("v = y == 0; r = v; g = v; b = v", "almost no pixel"),
        ("v = clamp(0, 1, x)", "lower limit above"),
        ("v = (1e200 * x)**2 - (1e200 * y)**2", "not a number"),
        ("v = sqrt(x)", "sqrt of a negative"),
        ("v = -1 - x**2", "one color, #000000"),
        ("r = x; g = y; b = 1; alpha = 0", "nothing can be seen"),
        ("x * 2; r = x; g = y; b = 1", "Statement 1 has no name"),
    ],
)
def test_what_was_probably_not_meant_is_said(code: str, word: str) -> None:
    assert any(word in w for w in render_canvas(code, 64, 64, device="cpu")["warnings"])


def test_ordinary_pictures_have_no_warnings() -> None:
    for name, code in PRESET_SCENES.items():
        assert render_canvas(code, 160, 90, device="cpu")["warnings"] == [], name


def test_groups_of_rows_give_the_same_picture(monkeypatch: pytest.MonkeyPatch) -> None:
    import cgrm_canvas.renderer as renderer

    for name in ("crescent_ocean", "transparent_atom"):
        whole = render_canvas(PRESET_SCENES[name], 97, 64, device="cpu")
        with monkeypatch.context() as m:
            m.setattr(renderer, "BAND_PIXELS", 97 * 5)
            parts = render_canvas(PRESET_SCENES[name], 97, 64, device="cpu")
        assert parts["png_sha256"] == whole["png_sha256"]
        assert parts["diagnostics"] == whole["diagnostics"]


def test_work_has_a_limit() -> None:
    with pytest.raises(ValueError, match="can have up to"):
        render_canvas("v = " + "; v = ".join(["sin(x) * cos(y)"] * 300) + "; v = x", 8192, 8192, device="cpu")


def test_hidden_pixels_do_not_count_as_seen() -> None:
    code = "r = 1; g = 1; b = x < 5; alpha = sqrt(x**2 + y**2) < 0.5"
    seen = render_canvas(code, 64, 64, device="cpu")["diagnostics"]
    assert seen["mean_luma"] == 1.0
    dark = render_canvas("m = sqrt(x**2 + y**2) < 0.5; r = 1 - m; g = 1 - m; b = 1 - m; alpha = m", 64, 64, device="cpu")["diagnostics"]
    assert dark["max_luma"] == 0.0 and dark["near_black_pct"] == 100.0


def test_time_animation_apng_gif_determinism_and_wavefront_physics() -> None:
    import struct

    # 1. Exact physical wavefront propagation: r_front = 343 * t
    code = "r_front = 343.0 * t; d = sqrt(x**2 + y**2); ring = exp(-((d - r_front) / 0.04)**2); r = ring; g = ring; b = ring"
    a1 = render_animation(code, width=160, height=90, t0=0.0, t1=0.002, frames=6, fps=12, fmt="apng", device="cpu")
    a2 = render_animation(code, width=160, height=90, t0=0.0, t1=0.002, frames=6, fps=12, fmt="apng", device="cpu")
    assert a1["ok"] and a1["frames"] == 6 and a1["has_alpha"] is False
    assert a1["sha256"] == a2["sha256"]
    raw = a1["animation_bytes"]
    assert raw[:8] == b"\x89PNG\r\n\x1a\n"
    assert b"acTL" in raw and b"fcTL" in raw and b"fdAT" in raw
    actl_idx = raw.index(b"acTL")
    num_frames, num_plays = struct.unpack(">II", raw[actl_idx + 4 : actl_idx + 12])
    assert num_frames == 6 and num_plays == 0
    # Frame 0 (t=0) and Frame 5 (t=2 ms -> r_front = 0.686 m) must differ
    assert a1["frames_raw"][0] != a1["frames_raw"][-1]

    # 2. Transparent RGBA APNG (color_type == 6)
    alpha_code = "rad = sqrt((x - (u - 0.5))**2 + y**2); alpha = smoothstep(0.35, 0.20, rad); r = 0.2; g = 0.85; b = 0.95"
    apng_rgba = render_animation(alpha_code, width=64, height=64, frames=4, fps=12, fmt="apng", device="cpu")
    assert apng_rgba["has_alpha"] is True
    assert apng_rgba["animation_bytes"][25] == 6

    # 3. Animated GIF export
    gif = render_animation(code, width=128, height=72, t0=0.0, t1=0.002, frames=5, fps=12, fmt="gif", device="cpu")
    assert gif["ok"] and gif["animation_bytes"][:6] == b"GIF89a"

    # 4. Built-in physics animation presets (sound propagation & light dispersion)
    for name, spec in PRESET_ANIMATIONS.items():
        out = render_animation(
            spec["code"],
            width=160,
            height=90,
            t0=spec["t0"],
            t1=spec["t1"],
            frames=6,
            fps=12,
            fmt="apng",
            device="cpu",
        )
        assert out["ok"] and out["frames_raw"][0] != out["frames_raw"][-1], name
        assert max(out["frame_lumas"]) > 0.05, name
