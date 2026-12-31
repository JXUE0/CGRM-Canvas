"""Deterministic IEEE-754 float64 2D canvas renderer with canonical PNG & SHA-256 verification."""
from __future__ import annotations

import hashlib
import math
import struct
import time
import zlib
from typing import Any

import torch

from cgrm_canvas.dsl import BinaryNode, CanvasDSLError, NumNode, TernaryNode, UnaryNode, VarNode, parse_canvas_dsl

# The picture is calculated in groups of rows of this many pixels, so that its size does not set the memory it needs.
BAND_PIXELS = 4_194_304
# Pixels times operations. A program of ordinary length fits at 8192 x 8192.
MAX_WORK = 40_000_000_000

PRESET_SCENES: dict[str, str] = {
    "exact_point": (
        "rad = sqrt(x**2 + y**2); "
        "dot = rad < 0.08; "
        "ring = (rad > 0.48) and (rad < 0.50); "
        "r = 0.08 + 0.90 * dot + 0.05 * ring; "
        "g = 0.09 + 0.89 * dot + 0.55 * ring; "
        "b = 0.11 + 0.87 * dot + 0.52 * ring"
    ),
    "clifford_rosette": (
        "rad = sqrt(x**2 + y**2); "
        "p = (x**2 - y**2) / (rad**2 + 0.0001); "
        "q = (2 * x * y) / (rad**2 + 0.0001); "
        "harm = 0.5 + 0.5 * cos(18 * rad - 4 * p * q); "
        "mask = exp(-2.2 * rad**2); "
        "v = harm * mask; "
        "r = 0.07 + 0.82 * (v ** 2); "
        "g = 0.08 + 0.75 * v; "
        "b = 0.10 + 0.65 * sqrt(v)"
    ),
    "crescent_ocean": (
        "sky_g = exp(-1.8 * (y + 1.0)); "
        "d_moon = sqrt((x - 0.55)**2 + (y + 0.42)**2); "
        "d_cut = sqrt((x - 0.44)**2 + (y + 0.48)**2); "
        "moon = (d_moon < 0.22) and (d_cut > 0.20); "
        "glow = exp(-((d_moon / 0.38)**2)) * (y < 0.22); "
        "sea = y > 0.22; "
        "depth = (y - 0.22) * sea; "
        "rip = 0.5 + 0.5 * sin(85 * depth + 12 * sin(9 * x)); "
        "ref_col = exp(-((x - 0.55) / (0.14 + 0.55 * depth))**2) * exp(-2.2 * depth) * (0.35 + 0.65 * rip) * sea; "
        "r = (0.04 + 0.05 * sky_g) * (1 - sea) + 0.03 * sea + 0.96 * moon + 0.42 * glow + 0.88 * ref_col; "
        "g = (0.06 + 0.08 * sky_g) * (1 - sea) + 0.06 * sea + 0.86 * moon + 0.30 * glow + 0.68 * ref_col; "
        "b = (0.13 + 0.14 * sky_g) * (1 - sea) + 0.14 * sea + 0.55 * moon + 0.14 * glow + 0.32 * ref_col"
    ),
    "electric_dipole": (
        "d1 = sqrt((x + 0.55)**2 + y**2 + 0.001); "
        "d2 = sqrt((x - 0.55)**2 + y**2 + 0.001); "
        "phi = (1.0 / d1) - (1.0 / d2); "
        "bands = 0.5 + 0.5 * cos(14.0 * phi); "
        "iso = exp(-((1.0 - bands) / 0.14)**2); "
        "core1 = exp(-((d1 / 0.14)**2)); "
        "core2 = exp(-((d2 / 0.14)**2)); "
        "pos = (phi > 0); neg = (phi < 0); "
        "fade = exp(-0.28 * (x**2 + y**2)); "
        "r = 0.05 + 0.95 * core1 + 0.70 * iso * pos * fade + 0.08 * iso * neg * fade; "
        "g = 0.06 + 0.45 * core1 + 0.88 * core2 + 0.34 * iso * pos * fade + 0.72 * iso * neg * fade; "
        "b = 0.08 + 0.20 * core1 + 0.95 * core2 + 0.22 * iso * pos * fade + 0.76 * iso * neg * fade"
    ),
    "six_petal_mandala": (
        "rad = sqrt(x**2 + y**2); "
        "ang = atan2(y, x); "
        "c6 = cos(6.0 * ang); "
        "petals = 0.5 + 0.5 * cos(22 * rad - 2.6 * c6); "
        "fine = 0.5 + 0.5 * cos(44 * rad + 1.4 * c6); "
        "env = exp(-1.15 * (rad**2)); "
        "v = (0.7 * petals + 0.3 * fine) * env; "
        "amber = (0.5 + 0.5 * c6) * (v ** 1.6); "
        "teal = (0.5 - 0.5 * c6) * v; "
        "r = 0.05 + 0.92 * amber + 0.10 * teal; "
        "g = 0.06 + 0.64 * amber + 0.78 * teal; "
        "b = 0.08 + 0.18 * amber + 0.74 * teal"
    ),
    "transparent_atom": (
        "rad = sqrt(x**2 + y**2); "
        "core = smoothstep(0.20, 0.16, rad); "
        "spec = exp(-(((x + 0.055)**2 + (y + 0.055)**2) / 0.009)); "
        "o1 = exp(-((sqrt((x / 0.74)**2 + (y / 0.24)**2) - 1.0) / 0.036)**2); "
        "x2 = x * 0.5 - y * 0.8660254; y2 = x * 0.8660254 + y * 0.5; "
        "o2 = exp(-((sqrt((x2 / 0.74)**2 + (y2 / 0.24)**2) - 1.0) / 0.036)**2); "
        "x3 = x * 0.5 + y * 0.8660254; y3 = -x * 0.8660254 + y * 0.5; "
        "o3 = exp(-((sqrt((x3 / 0.74)**2 + (y3 / 0.24)**2) - 1.0) / 0.036)**2); "
        "orbits = clamp(max(o1, max(o2, o3)), 0.0, 1.0); "
        "e1 = smoothstep(0.068, 0.044, sqrt((x - 0.74)**2 + y**2)); "
        "e2 = smoothstep(0.068, 0.044, sqrt((x2 + 0.74)**2 + y2**2)); "
        "e3 = smoothstep(0.068, 0.044, sqrt((x3 - 0.74)**2 + y3**2)); "
        "elec = clamp(max(e1, max(e2, e3)), 0.0, 1.0); "
        "halo = smoothstep(0.55, 0.16, rad) * 0.32; "
        "alpha = clamp(max(core, max(orbits, max(elec, halo))), 0.0, 1.0); "
        "r_base = mix(0.08, 0.14 + 0.82 * spec, core); "
        "g_base = mix(0.76, 0.88 + 0.12 * spec, core); "
        "b_base = mix(0.96, 0.82 + 0.18 * spec, core); "
        "r = clamp(mix(r_base, 0.99, elec), 0.0, 1.0); "
        "g = clamp(mix(g_base, 0.82, elec), 0.0, 1.0); "
        "b = clamp(mix(b_base, 0.20, elec), 0.0, 1.0)"
    ),
}


def _operations(node: Any) -> int:
    return 1 + sum(_operations(getattr(node, k)) for k in ("a", "b", "c") if hasattr(node, k))


def _pct(share: float) -> str:
    return f"{share * 100:.2g}%" if share < 0.995 else "100%"


class _Seen:
    """What happened while drawing that the picture alone does not tell."""

    def __init__(self) -> None:
        self.met: dict[int, int] = {}
        self.crossed = False
        self.outside: dict[tuple[str, int], int] = {}
        self.not_a_number: dict[str, int] = {}
        self.highest: dict[str, float] = {}

    def beyond(self, op: str, node: Any, where: torch.Tensor) -> None:
        key = (op, id(node))
        self.outside[key] = self.outside.get(key, 0) + int(where.to(dtype=torch.float64).sum().item())

    def channel(self, name: str, t: torch.Tensor) -> None:
        bad = int((t != t).to(dtype=torch.float64).sum().item())
        self.not_a_number[name] = self.not_a_number.get(name, 0) + bad
        top = float(torch.nan_to_num(t, nan=0.0, posinf=math.inf, neginf=0.0).max().item())
        self.highest[name] = max(self.highest.get(name, -math.inf), top)

    def warnings(self, pixels: int) -> list[str]:
        out = []
        for name, n in self.not_a_number.items():
            if n:
                out.append(f"{name} is not a number in {_pct(n / pixels)} of the picture, drawn as 0: look for a value too large, as in exp or **.")
        high = {k: v for k, v in self.highest.items() if v > 3.0}
        if high:
            top = ", ".join(f"{k} up to {v:.3g}" for k, v in high.items())
            out.append(f"Colors go from 0 to 1, and this program gives {top}. All above 1 is drawn as 1.")
        if any(n < 0.002 * pixels for n in self.met.values()):
            out.append("An == is true in almost no pixel, because x and y move in steps. For a line use a width, as in abs(y) < 0.01.")
        for op in ("sqrt", "log", "**"):
            n = max((v for (o, _), v in self.outside.items() if o == op), default=0)
            if n > 0.01 * pixels:
                took = {"sqrt": "sqrt of a negative number, taken as 0,", "log": "log of 0 or less, taken as log(1e-15),", "**": "A negative number to a power with decimals, taken as 0,"}[op]
                out.append(f"{took} in {_pct(n / pixels)} of the picture.")
        if self.crossed:
            out.append("A clamp has its lower limit above the upper one. The order is clamp(value, low, high).")
        return out


def _eval_node(node: Any, env: dict[str, torch.Tensor], seen: _Seen) -> torch.Tensor:
    if isinstance(node, NumNode):
        return torch.full_like(env["x"], node.v)
    if isinstance(node, VarNode):
        key = node.name.lower()
        # A program that assigns `tau`, as a time constant, means its own.
        if key in env:
            return env[key]
        if key == "pi":
            return torch.full_like(env["x"], math.pi)
        if key == "tau":
            return torch.full_like(env["x"], 2.0 * math.pi)
        raise CanvasDSLError(f"Unknown variable '{node.name}'. Known here: {', '.join([*env, 'pi', 'tau'])}. Assign a name before it is used.")
    if isinstance(node, UnaryNode):
        a = _eval_node(node.a, env, seen)
        op = node.op
        if op == "neg":
            return -a
        if op == "abs":
            return torch.abs(a)
        if op == "sqrt":
            seen.beyond("sqrt", node, a < -1e-9)
            return torch.sqrt(torch.clamp(a, min=0.0))
        if op == "sin":
            return torch.sin(a)
        if op == "cos":
            return torch.cos(a)
        if op == "tan":
            return torch.tan(a)
        if op == "exp":
            return torch.exp(torch.clamp(a, min=-80.0, max=80.0))
        if op in ("log", "log10"):
            seen.beyond("log", node, a <= 0.0)
        if op == "log":
            return torch.log(torch.clamp(a, min=1e-15))
        if op == "log10":
            return torch.log10(torch.clamp(a, min=1e-15))
        if op == "inv":
            return 1.0 / torch.where(a == 0.0, torch.full_like(a, 1e-15), a)
        if op == "not":
            return (a == 0.0).to(dtype=torch.float64)
        raise ValueError(f"Unsupported unary op '{op}'.")
    if isinstance(node, BinaryNode):
        a = _eval_node(node.a, env, seen)
        b = _eval_node(node.b, env, seen)
        op = node.op
        if op == "add":
            return a + b
        if op == "sub":
            return a - b
        if op == "mul":
            return a * b
        if op == "div":
            return a / torch.where(b == 0.0, torch.full_like(b, 1e-15), b)
        if op == "pow":
            seen.beyond("**", node, (a < -1e-9) & (b != torch.trunc(b)))
            base = torch.where(b == torch.trunc(b), a, torch.clamp(a, min=0.0))
            return torch.pow(base, b)
        if op == "lt":
            return (a < b).to(dtype=torch.float64)
        if op == "gt":
            return (a > b).to(dtype=torch.float64)
        if op == "le":
            return (a <= b).to(dtype=torch.float64)
        if op == "ge":
            return (a >= b).to(dtype=torch.float64)
        if op == "eq":
            met = (torch.abs(a - b) <= 1e-9).to(dtype=torch.float64)
            seen.met[id(node)] = seen.met.get(id(node), 0) + int(met.sum().item())
            return met
        if op == "and":
            return ((a != 0.0) & (b != 0.0)).to(dtype=torch.float64)
        if op == "or":
            return ((a != 0.0) | (b != 0.0)).to(dtype=torch.float64)
        if op == "min":
            return torch.minimum(a, b)
        if op == "max":
            return torch.maximum(a, b)
        if op == "atan2":
            return torch.atan2(a, b)
        raise ValueError(f"Unsupported binary op '{op}'.")
    if isinstance(node, TernaryNode):
        a = _eval_node(node.a, env, seen)
        b = _eval_node(node.b, env, seen)
        c = _eval_node(node.c, env, seen)
        if node.op == "clamp":
            seen.crossed = seen.crossed or bool((b > c).to(dtype=torch.float64).max().item())
            return torch.minimum(torch.maximum(a, b), c)
        if node.op == "smoothstep":
            denom = torch.where(b == a, torch.full_like(a, 1e-15), b - a)
            t = torch.clamp((c - a) / denom, 0.0, 1.0)
            return t * t * (3.0 - 2.0 * t)
        if node.op == "mix":
            return a * (1.0 - c) + b * c
        raise ValueError(f"Unsupported ternary op '{node.op}'.")
    raise ValueError(f"Unsupported AST node: {type(node).__name__}")


def encode_canonical_png(raw_bytes: bytes, width: int, height: int, channels: int = 3) -> bytes:
    """Encode raw RGB8 (channels=3) or RGBA8 (channels=4) bytes into a metadata-free deterministic PNG."""
    if channels not in (3, 4):
        raise ValueError(f"Unsupported PNG channel count: {channels} (expected 3 or 4).")

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    stride = width * channels
    scanlines = bytearray()
    for y in range(height):
        scanlines.append(0)
        scanlines.extend(raw_bytes[y * stride : (y + 1) * stride])

    color_type = 6 if channels == 4 else 2
    ihdr = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    idat = zlib.compress(bytes(scanlines), level=6)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


@torch.no_grad()
def render_canvas(
    code: str,
    width: int = 512,
    height: int = 512,
    device: str = "auto",
    preserve_aspect: bool = True,
    encode_png: bool = True,
) -> dict[str, Any]:
    """Render a CGRM-Canvas DSL program in float64 to canonical RGB8 + PNG + SHA-256 + diagnostics."""
    if width < 1 or height < 1 or width > 8192 or height > 8192:
        raise ValueError("Canvas width and height must be in 1..8192.")
    stmts = parse_canvas_dsl(code)
    try:
        operations = sum(_operations(st.expr) for st in stmts)
        work = operations * width * height
        if work > MAX_WORK:
            raise ValueError(
                f"This program has {operations} operations for each of {width * height} pixels, which would take minutes. "
                f"With this program the picture can have up to {MAX_WORK // operations} pixels."
            )
        return _draw(stmts, width, height, device, preserve_aspect, encode_png)
    except RecursionError:
        raise CanvasDSLError("An expression is too long. Give its parts a name in statements of their own.") from None


def _to_u8(t: torch.Tensor) -> torch.Tensor:
    clamped = torch.clamp(torch.nan_to_num(t, nan=0.0, posinf=1.0, neginf=0.0), 0.0, 1.0)
    return torch.floor(clamped * 255.0 + 0.5).to(dtype=torch.uint8)


def _describe(rgb: torch.Tensor, alpha: torch.Tensor | None) -> dict[str, Any]:
    """Numbers for a model that can't see the picture. A pixel counts as much as it can be seen."""
    height, width = int(rgb.shape[0]), int(rgb.shape[1])
    hm, wm = max(1, height // 2), max(1, width // 2)
    rows = max(1, BAND_PIXELS // width)
    light = {k: 0.0 for k in ("top_left", "top_right", "bottom_left", "bottom_right")}
    shown = dict(light)
    top = white = black = clear = solid = 0.0
    for y0 in range(0, height, rows):
        part = rgb[y0 : y0 + rows]
        c = part.to(dtype=torch.float64) / 255.0
        luma = 0.2126 * c[..., 0] + 0.7152 * c[..., 1] + 0.0722 * c[..., 2]
        if alpha is None:
            see = torch.zeros_like(luma) + 1.0
        else:
            a = alpha[y0 : y0 + rows]
            see = a.to(dtype=torch.float64) / 255.0
            clear += float((a == 0).to(dtype=torch.float64).sum().item())
            solid += float((a == 255).to(dtype=torch.float64).sum().item())
        top = max(top, float((luma * (see > 0.0).to(dtype=torch.float64)).max().item()))
        white += float((see * (part == 255).all(dim=-1).to(torch.float64)).sum().item())
        black += float((see * (part <= 10).all(dim=-1).to(torch.float64)).sum().item())
        split = min(max(hm - y0, 0), int(part.shape[0]))
        for name, piece in (("top", slice(0, split)), ("bottom", slice(split, None))):
            for side, cols in (("left", slice(0, wm)), ("right", slice(wm, None))):
                light[f"{name}_{side}"] += float((luma[piece, cols] * see[piece, cols]).sum().item())
                shown[f"{name}_{side}"] += float(see[piece, cols].sum().item())
    whole = max(sum(shown.values()), 1e-12)
    out: dict[str, Any] = {
        "mean_luma": round(sum(light.values()) / whole, 4),
        "max_luma": round(top, 4),
        "quadrant_luma": {k: round(light[k] / max(shown[k], 1e-12), 4) for k in light},
        "center_rgb": [round(float(v) / 255.0, 3) for v in rgb[min(hm, height - 1), min(wm, width - 1)].tolist()],
        "clipped_white_pct": round(white / whole * 100.0, 2),
        "near_black_pct": round(black / whole * 100.0, 2),
    }
    if alpha is not None:
        n = width * height
        out["transparent_pct"] = round(clear / n * 100.0, 2)
        out["semitransparent_pct"] = round((n - clear - solid) / n * 100.0, 2)
        out["opaque_pct"] = round(solid / n * 100.0, 2)
    return out


def _draw(stmts: list[Any], width: int, height: int, device: str, preserve_aspect: bool, encode_png: bool) -> dict[str, Any]:
    dev_str = ("cuda" if torch.cuda.is_available() else "cpu") if device == "auto" else device
    dev = torch.device(dev_str)
    if dev.type == "cuda":
        torch.cuda.synchronize()
    t0 = time.perf_counter()

    aspect = (width / height) if preserve_aspect else 1.0
    # One column or one row is the middle, not an edge.
    xs = torch.linspace(-aspect if width > 1 else 0.0, aspect, width, dtype=torch.float64, device=dev)
    ys = torch.linspace(-1.0 if height > 1 else 0.0, 1.0, height, dtype=torch.float64, device=dev)
    seen = _Seen()
    names = {st.target.lower() for st in stmts if st.target is not None}
    # Only `alpha` makes the picture transparent. `a` is an ordinary name: an angle, an amplitude, an acceleration.
    has_alpha = "alpha" in names
    channels = ["r", "g", "b", *(["alpha"] if has_alpha else [])]
    bands = []
    rows = max(1, BAND_PIXELS // width)
    for y0 in range(0, height, rows):
        grid_y, grid_x = torch.meshgrid(ys[y0 : y0 + rows], xs, indexing="ij")
        env: dict[str, torch.Tensor] = {"x": grid_x, "y": grid_y}
        last = grid_x
        for st in stmts:
            last = _eval_node(st.expr, env, seen)
            if st.target is not None:
                env[st.target.lower()] = last
        if "r" in names:
            for c in channels:
                seen.channel(c, env[c])
        else:
            seen.channel("the last value", last)
        bands.append(torch.stack([_to_u8(env.get(c, last)) for c in channels], dim=-1).contiguous().cpu())
    drawn = bands[0] if len(bands) == 1 else torch.cat(bands, dim=0)
    if dev.type == "cuda":
        torch.cuda.synchronize()
    compute_ms = (time.perf_counter() - t0) * 1000.0

    rgb_cpu = drawn[..., :3].contiguous()
    rgba_cpu = drawn if has_alpha else None
    diagnostics = _describe(rgb_cpu, rgba_cpu[..., 3] if rgba_cpu is not None else None)
    warnings = seen.warnings(width * height)
    unused = [i for i, st in enumerate(stmts, 1) if st.target is None and ("r" in names or i < len(stmts))]
    if unused:
        warnings.append(f"Statement {unused[0]} has no name, so its value is not used. Write name = value.")
    if diagnostics.get("transparent_pct") == 100.0:
        warnings.append("alpha is 0 everywhere: nothing can be seen.")
    elif width * height > 1 and bool((rgb_cpu == rgb_cpu[0, 0]).all()) and not (0.0 < diagnostics.get("transparent_pct", 0.0) or diagnostics.get("semitransparent_pct")):
        warnings.append("The whole picture has one color, #" + "".join(f"{int(v):02X}" for v in rgb_cpu[0, 0].tolist()) + ".")

    rgb_bytes = bytes(rgb_cpu.numpy().tobytes())
    raw_sha = hashlib.sha256(rgb_bytes).hexdigest()
    rgba_bytes = bytes(rgba_cpu.numpy().tobytes()) if rgba_cpu is not None else None
    raw_rgba_sha = hashlib.sha256(rgba_bytes).hexdigest() if rgba_bytes is not None else None
    if encode_png:
        if rgba_bytes is not None:
            png_bytes = encode_canonical_png(rgba_bytes, width, height, channels=4)
        else:
            png_bytes = encode_canonical_png(rgb_bytes, width, height, channels=3)
    else:
        png_bytes = b""
    png_sha = hashlib.sha256(png_bytes).hexdigest() if png_bytes else None
    total_ms = (time.perf_counter() - t0) * 1000.0

    out: dict[str, Any] = {
        "ok": True,
        "device": dev_str,
        "width": width,
        "height": height,
        "pixels": width * height,
        "has_alpha": has_alpha,
        "compute_ms": round(compute_ms, 2),
        "total_ms": round(total_ms, 2),
        "raw_rgb_sha256": raw_sha,
        "png_sha256": png_sha,
        "diagnostics": diagnostics,
        "warnings": warnings,
        "rgb_bytes": rgb_bytes,
        "png_bytes": png_bytes,
    }
    if rgba_bytes is not None:
        out["raw_rgba_sha256"] = raw_rgba_sha
        out["rgba_bytes"] = rgba_bytes
    return out
