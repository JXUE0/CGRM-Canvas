"""CGRM-Canvas — Deterministic float64 mathematical image synthesis engine for LLMs."""
from __future__ import annotations

from cgrm_canvas.dsl import CanvasDSLError, parse_canvas_dsl
from cgrm_canvas.renderer import (
    PRESET_ANIMATIONS,
    PRESET_SCENES,
    encode_canonical_apng,
    encode_gif,
    render_animation,
    render_canvas,
)

__version__ = "0.2.0"
__all__ = [
    "__version__",
    "CanvasDSLError",
    "PRESET_ANIMATIONS",
    "PRESET_SCENES",
    "encode_canonical_apng",
    "encode_gif",
    "parse_canvas_dsl",
    "render_animation",
    "render_canvas",
]
