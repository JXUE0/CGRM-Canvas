"""Automated test suite for CGRM-Canvas: bit-exact parity, IoU 1.0, dipole physics, and DSL safety."""
from __future__ import annotations

import hashlib

import pytest
import torch

from cgrm_canvas import CanvasDSLError, PRESET_SCENES, render_canvas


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
