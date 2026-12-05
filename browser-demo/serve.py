#!/usr/bin/env python3
"""Local static server for the LodaLiteWeb browser demo.

Routes:
  /            -> index.html
  /golden/*    -> ../lodalite-web-rs/golden/*
  everything else -> browser-demo/

The demo has no runtime Python or Node dependency. Python is only used here to
serve static files.

Usage:
    python3 serve.py
    PORT=8080 python3 serve.py
"""

from __future__ import annotations

import os
import sys
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
GOLDEN = ROOT.parent / "lodalite-web-rs" / "golden"
PORT = int(os.environ.get("PORT", "8000"))

MIME_TYPES = {
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".wasm": "application/wasm",
    ".json": "application/json; charset=utf-8",
    ".py": "text/plain; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".html": "text/html; charset=utf-8",
    ".txt": "text/plain; charset=utf-8",
}


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def translate_path(self, path: str) -> str:
        clean = path.split("?", 1)[0].split("#", 1)[0]
        if clean.startswith("/golden/"):
            relative = clean.removeprefix("/golden/")
            return str(_safe_join(GOLDEN, relative))
        return super().translate_path(path)

    def guess_type(self, path: str) -> str:
        return MIME_TYPES.get(Path(path).suffix.lower(), super().guess_type(path))

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, fmt: str, *args) -> None:
        sys.stderr.write("[demo] " + (fmt % args) + "\n")


def _safe_join(base: Path, relative: str) -> Path:
    candidate = (base / relative).resolve()
    if candidate != base and base not in candidate.parents:
        raise FileNotFoundError(relative)
    return candidate


def main() -> int:
    if not (ROOT / "lodalite.wasm").is_file():
        print("Missing browser-demo/lodalite.wasm", file=sys.stderr)
        print("Run: ./build.sh", file=sys.stderr)
        return 1

    served = (ROOT / "lodalite.wasm").stat().st_size
    print("LodaLiteWeb browser demo")
    print(f"  http://127.0.0.1:{PORT}/")
    print(f"  Rust Wasm: {served / 1024:.1f} KiB")
    print("Ctrl-C to stop.")
    try:
        ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
    except KeyboardInterrupt:
        print("\nstopped")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
