"""CGRM-Canvas — Deterministic float64 mathematical image synthesis engine for LLMs."""
from __future__ import annotations

from cgrm_canvas.dsl import CanvasDSLError, parse_canvas_dsl
from cgrm_canvas.renderer import PRESET_SCENES, render_canvas

__version__ = "0.1.0"
__all__ = ["__version__", "CanvasDSLError", "PRESET_SCENES", "parse_canvas_dsl", "render_canvas"]
