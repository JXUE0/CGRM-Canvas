"""Safe recursive-descent mathematical shader DSL compiler for CGRM-Canvas (zero eval/exec)."""
from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Any

_UNARY_FUNCS = frozenset({"neg", "not", "abs", "inv", "sqrt", "sin", "cos", "tan", "exp", "log", "log10"})
_BINARY_FUNCS = frozenset({"pow", "atan2"})
_VARIADIC_FUNCS = frozenset({"min", "max"})
_TERNARY_FUNCS = frozenset({"clamp", "smoothstep", "mix"})

_TOKEN_RX = re.compile(
    r"""
    (?P<WS>[ \t\r]+)
    | (?P<SEP>[;\n]+)
    | (?P<NUM>(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)
    | (?P<OP>\*\*|==|<=|>=|[+\-*/<>(),=])
    | (?P<IDENT>[A-Za-z_][A-Za-z0-9_]*)
    """,
    re.VERBOSE,
)


class CanvasDSLError(ValueError):
    """Raised when CGRM-Canvas DSL syntax is invalid."""


@dataclass(frozen=True)
class NumNode:
    v: float


@dataclass(frozen=True)
class VarNode:
    name: str


@dataclass(frozen=True)
class UnaryNode:
    op: str
    a: Any


@dataclass(frozen=True)
class BinaryNode:
    op: str
    a: Any
    b: Any


@dataclass(frozen=True)
class TernaryNode:
    op: str
    a: Any
    b: Any
    c: Any


@dataclass(frozen=True)
class Statement:
    target: str | None
    expr: Any


def _tokenize(src: str) -> list[tuple[str, str]]:
    tokens: list[tuple[str, str]] = []
    pos = 0
    n = len(src)
    while pos < n:
        m = _TOKEN_RX.match(src, pos)
        if not m:
            raise CanvasDSLError(f"Unexpected character near '{src[pos:pos + 20]}'.")
        kind = m.lastgroup or ""
        val = m.group()
        pos = m.end()
        if kind == "WS":
            continue
        if kind == "IDENT" and val in ("and", "or", "not"):
            tokens.append(("KW", val))
        else:
            tokens.append((kind, val))
    tokens.append(("EOF", ""))
    return tokens


class _Parser:
    def __init__(self, tokens: list[tuple[str, str]]) -> None:
        self.tokens = tokens
        self.pos = 0

    def _peek(self, off: int = 0) -> tuple[str, str]:
        idx = self.pos + off
        return self.tokens[idx] if idx < len(self.tokens) else ("EOF", "")

    def _eat(self, kind: str | None = None, val: str | None = None) -> tuple[str, str]:
        tok = self._peek()
        if kind is not None and tok[0] != kind:
            raise CanvasDSLError(f"Expected {kind}, got {tok[0]} ('{tok[1]}').")
        if val is not None and tok[1] != val:
            raise CanvasDSLError(f"Expected '{val}', got '{tok[1]}'.")
        self.pos += 1
        return tok

    def parse_program(self) -> list[Statement]:
        stmts: list[Statement] = []
        while self._peek()[0] == "SEP":
            self._eat("SEP")
        while self._peek()[0] != "EOF":
            stmts.append(self._parse_stmt())
            if self._peek()[0] == "SEP":
                while self._peek()[0] == "SEP":
                    self._eat("SEP")
            elif self._peek()[0] != "EOF":
                raise CanvasDSLError(f"Expected ';' or newline, got '{self._peek()[1]}'.")
        if not stmts:
            raise CanvasDSLError("Empty DSL program.")
        return stmts

    def _parse_stmt(self) -> Statement:
        if self._peek(0)[0] == "IDENT" and self._peek(1) == ("OP", "="):
            target = self._eat("IDENT")[1]
            self._eat("OP", "=")
            return Statement(target=target, expr=self._parse_or())
        return Statement(target=None, expr=self._parse_or())

    def _parse_or(self) -> Any:
        node = self._parse_and()
        while self._peek() == ("KW", "or"):
            self._eat("KW", "or")
            node = BinaryNode("or", node, self._parse_and())
        return node

    def _parse_and(self) -> Any:
        node = self._parse_cmp()
        while self._peek() == ("KW", "and"):
            self._eat("KW", "and")
            node = BinaryNode("and", node, self._parse_cmp())
        return node

    def _parse_cmp(self) -> Any:
        node = self._parse_add()
        op_map = {"==": "eq", "<": "lt", ">": "gt", "<=": "le", ">=": "ge"}
        while self._peek()[0] == "OP" and self._peek()[1] in op_map:
            tok = self._eat("OP")[1]
            node = BinaryNode(op_map[tok], node, self._parse_add())
        return node

    def _parse_add(self) -> Any:
        node = self._parse_mul()
        while self._peek()[0] == "OP" and self._peek()[1] in ("+", "-"):
            op = "add" if self._eat("OP")[1] == "+" else "sub"
            node = BinaryNode(op, node, self._parse_mul())
        return node

    def _parse_mul(self) -> Any:
        node = self._parse_unary()
        while self._peek()[0] == "OP" and self._peek()[1] in ("*", "/"):
            op = "mul" if self._eat("OP")[1] == "*" else "div"
            node = BinaryNode(op, node, self._parse_unary())
        return node

    def _parse_unary(self) -> Any:
        tok = self._peek()
        if tok == ("OP", "-"):
            self._eat("OP", "-")
            return UnaryNode("neg", self._parse_unary())
        if tok == ("OP", "+"):
            self._eat("OP", "+")
            return self._parse_unary()
        if tok == ("KW", "not"):
            self._eat("KW", "not")
            return UnaryNode("not", self._parse_unary())
        return self._parse_pow()

    def _parse_pow(self) -> Any:
        base = self._parse_primary()
        if self._peek() == ("OP", "**"):
            self._eat("OP", "**")
            return BinaryNode("pow", base, self._parse_unary())
        return base

    def _parse_primary(self) -> Any:
        kind, val = self._peek()
        if kind == "NUM":
            self._eat("NUM")
            return NumNode(float(val))
        if kind == "OP" and val == "(":
            self._eat("OP", "(")
            node = self._parse_or()
            self._eat("OP", ")")
            return node
        if kind == "IDENT":
            name = self._eat("IDENT")[1]
            if self._peek() == ("OP", "("):
                return self._parse_call(name)
            return VarNode(name)
        raise CanvasDSLError(f"Unexpected token {kind} ('{val}').")

    def _parse_call(self, name: str) -> Any:
        self._eat("OP", "(")
        args: list[Any] = []
        if self._peek() != ("OP", ")"):
            args.append(self._parse_or())
            while self._peek() == ("OP", ","):
                self._eat("OP", ",")
                args.append(self._parse_or())
        self._eat("OP", ")")

        if name in _UNARY_FUNCS:
            if len(args) != 1:
                raise CanvasDSLError(f"'{name}' expects 1 argument, got {len(args)}.")
            return UnaryNode(name, args[0])
        if name in _BINARY_FUNCS:
            if len(args) != 2:
                raise CanvasDSLError(f"'{name}' expects 2 arguments, got {len(args)}.")
            return BinaryNode(name, args[0], args[1])
        if name in _VARIADIC_FUNCS:
            if len(args) < 2:
                raise CanvasDSLError(f"'{name}' expects >=2 arguments, got {len(args)}.")
            acc = args[0]
            for nxt in args[1:]:
                acc = BinaryNode(name, acc, nxt)
            return acc
        if name in _TERNARY_FUNCS:
            if len(args) != 3:
                raise CanvasDSLError(f"'{name}' expects 3 arguments, got {len(args)}.")
            return TernaryNode(name, args[0], args[1], args[2])
        raise CanvasDSLError(
            f"Unknown function '{name}'. Supported: "
            f"{sorted(_UNARY_FUNCS | _BINARY_FUNCS | _VARIADIC_FUNCS | _TERNARY_FUNCS)}"
        )


def parse_canvas_dsl(code: str) -> list[Statement]:
    """Parse a CGRM-Canvas DSL program into a list of safe AST statements."""
    if not isinstance(code, str) or not code.strip():
        raise CanvasDSLError("DSL code must be a non-empty string.")
    if len(code) > 8192:
        raise CanvasDSLError("DSL code exceeds 8192 character limit.")
    # Strip // and # line comments safely before tokenizing
    cleaned = "\n".join(re.sub(r"(#|//).*$", "", ln) for ln in code.splitlines())
    return _Parser(_tokenize(cleaned)).parse_program()
