"""Command-line interface for CGRM-Canvas deterministic float64 renderer."""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from cgrm_canvas.renderer import PRESET_ANIMATIONS, PRESET_SCENES, render_animation, render_canvas


def main() -> None:
    ap = argparse.ArgumentParser(prog="cgrm-canvas", description="Deterministic float64 mathematical canvas renderer.")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_ren = sub.add_parser("render", help="Render a DSL formula or preset to canonical PNG + JSON audit.")
    p_ren.add_argument("--code", default=None, help="Compact CGRM-Canvas DSL program string.")
    p_ren.add_argument("--preset", choices=sorted(PRESET_SCENES), default=None, help="Built-in scene preset.")
    p_ren.add_argument("-W", "--width", type=int, default=512)
    p_ren.add_argument("-H", "--height", type=int, default=512)
    p_ren.add_argument("--t", type=float, default=None, help="Optional physical time scalar t.")
    p_ren.add_argument("--device", choices=["auto", "cpu", "cuda"], default="auto")
    p_ren.add_argument("-o", "--output", default="canvas.png", help="Output PNG path.")

    p_anim = sub.add_parser("animate", help="Render a time-evolving DSL formula f(x, y, t) to APNG or GIF.")
    p_anim.add_argument("--code", default=None, help="Compact CGRM-Canvas DSL program using t and/or u.")
    p_anim.add_argument("--preset", choices=sorted(PRESET_ANIMATIONS), default=None, help="Built-in physics animation preset.")
    p_anim.add_argument("--t0", type=float, default=None, help="Start physical time.")
    p_anim.add_argument("--t1", type=float, default=None, help="End physical time.")
    p_anim.add_argument("--frames", type=int, default=None, help="Number of frames (2..300).")
    p_anim.add_argument("--fps", type=int, default=None, help="Frames per second (1..120).")
    p_anim.add_argument("--format", choices=["apng", "gif"], default="apng", help="Output animation format.")
    p_anim.add_argument("-W", "--width", type=int, default=None)
    p_anim.add_argument("-H", "--height", type=int, default=None)
    p_anim.add_argument("--device", choices=["auto", "cpu", "cuda"], default="auto")
    p_anim.add_argument("-o", "--output", default="animation.png", help="Output APNG/GIF path.")

    sub.add_parser("presets", help="List built-in mathematical scene and animation presets.")

    args = ap.parse_args()
    if args.cmd == "presets":
        print(json.dumps({"presets": sorted(PRESET_SCENES), "animations": sorted(PRESET_ANIMATIONS)}, indent=2))
        return

    if args.cmd == "animate":
        spec = PRESET_ANIMATIONS[args.preset] if args.preset else {}
        code = args.code or spec.get("code")
        if not code:
            print(json.dumps({"ok": False, "error": "Pass either --code '<dsl>' or --preset <name>."}))
            sys.exit(2)
        try:
            res = render_animation(
                code,
                width=args.width or int(spec.get("width", 640)),
                height=args.height or int(spec.get("height", 360)),
                t0=spec.get("t0", 0.0) if args.t0 is None else args.t0,
                t1=spec.get("t1", 1.0) if args.t1 is None else args.t1,
                frames=args.frames or int(spec.get("frames", 48)),
                fps=args.fps or int(spec.get("fps", 24)),
                fmt=args.format,
                device=args.device,
            )
            out_path = Path(args.output)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_bytes(res["animation_bytes"])
            summary = {k: v for k, v in res.items() if k not in ("frames_raw", "animation_bytes", "timestamps")}
            summary["output"] = str(out_path.resolve())
            print(json.dumps(summary, indent=2))
        except Exception as exc:
            print(json.dumps({"ok": False, "error": str(exc)}))
            sys.exit(1)
        return

    if args.code and args.preset:
        print(json.dumps({"ok": False, "error": "Pass --code or --preset, not both."}))
        sys.exit(2)
    if Path(args.output).suffix.lower() in (".jpg", ".jpeg", ".webp", ".gif", ".svg", ".bmp", ".tif", ".tiff"):
        print(json.dumps({"ok": False, "error": f"The picture is a PNG, and '{args.output}' does not end in .png."}))
        sys.exit(2)
    code = args.code or (PRESET_SCENES[args.preset] if args.preset else None)
    if not code:
        print(json.dumps({"ok": False, "error": "Pass either --code '<dsl>' or --preset <name>."}))
        sys.exit(2)

    try:
        res = render_canvas(code, width=args.width, height=args.height, device=args.device, encode_png=True, t=args.t)
        out_path = Path(args.output)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_bytes(res["png_bytes"])
        summary = {k: v for k, v in res.items() if k not in ("rgb_bytes", "rgba_bytes", "png_bytes")}
        summary["output"] = str(out_path.resolve())
        print(json.dumps(summary, indent=2))
    except Exception as exc:
        print(json.dumps({"ok": False, "error": str(exc)}))
        sys.exit(1)


if __name__ == "__main__":
    main()
