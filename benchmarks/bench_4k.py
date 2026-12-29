"""Resolution scaling & CPU vs GPU bit-exact parity benchmark (256x256 up to 4096x4096)."""
from __future__ import annotations

import json
import torch

from cgrm_canvas import PRESET_SCENES, render_canvas


def main() -> None:
    has_gpu = torch.cuda.is_available()
    gpu_name = torch.cuda.get_device_name(0) if has_gpu else "None"
    code = PRESET_SCENES["electric_dipole"]
    if has_gpu:
        render_canvas(code, 128, 128, device="cuda", encode_png=False)

    rows = []
    for size in [256, 512, 1024, 2048, 4096]:
        cpu_r = render_canvas(code, size, size, device="cpu", encode_png=False)
        gpu_r = render_canvas(code, size, size, device="cuda", encode_png=False) if has_gpu else None
        parity = (cpu_r["raw_rgb_sha256"] == gpu_r["raw_rgb_sha256"]) if gpu_r else None
        speedup = round(cpu_r["compute_ms"] / max(0.01, gpu_r["compute_ms"]), 2) if gpu_r else 1.0
        rows.append({
            "size": f"{size}x{size}",
            "mpix": round((size * size) / 1e6, 2),
            "cpu_ms": cpu_r["compute_ms"],
            "gpu_ms": gpu_r["compute_ms"] if gpu_r else None,
            "speedup": speedup,
            "cpu_gpu_bit_exact": parity,
            "sha256": cpu_r["raw_rgb_sha256"][:16],
        })
    print(json.dumps({"gpu": gpu_name, "scaling": rows}, indent=2))


if __name__ == "__main__":
    main()
