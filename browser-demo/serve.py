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

import ipaddress
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from html.parser import HTMLParser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
GOLDEN = ROOT.parent / "lodalite-web-rs" / "golden"
PORT = int(os.environ.get("PORT", "8000"))
MAX_PAGE_BYTES = 512 * 1024
LOCAL_HOSTS = {"localhost"}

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


class TextExtractor(HTMLParser):
    """Very small HTML-to-text projector for the local browser demo."""

    SKIP = {"script", "style", "noscript", "template", "svg"}
    BLOCK = {
        "p", "div", "section", "article", "header", "footer", "main", "nav",
        "h1", "h2", "h3", "h4", "h5", "h6", "li", "tr", "br", "hr",
        "form", "label", "button", "table", "thead", "tbody", "ul", "ol",
    }

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.parts = []
        self.skip_depth = 0

    def handle_starttag(self, tag, attrs):
        if tag in self.SKIP:
            self.skip_depth += 1
        elif tag in self.BLOCK:
            self.parts.append("\n")

    def handle_endtag(self, tag):
        if tag in self.SKIP and self.skip_depth:
            self.skip_depth -= 1
        elif tag in self.BLOCK:
            self.parts.append("\n")

    def handle_data(self, data):
        if self.skip_depth == 0:
            self.parts.append(data)

    def text(self):
        raw = "".join(self.parts).replace("\r", "")
        lines = [" ".join(line.split()) for line in raw.split("\n")]
        output = []
        blank = False
        for line in lines:
            if line:
                output.append(line)
                blank = False
            elif not blank and output:
                output.append("")
                blank = True
        return "\n".join(output).strip()


def fetch_page_text(url: str) -> tuple[int, str]:
    parsed = urllib.parse.urlsplit(url)
    if parsed.scheme not in ("http", "https"):
        return 400, "Only http and https URLs are supported."
    host = parsed.hostname or ""
    if host in LOCAL_HOSTS or host.endswith(".local"):
        return 403, f"Local host not allowed: {host}"
    try:
        if ipaddress.ip_address(host).is_private or ipaddress.ip_address(host).is_loopback:
            return 403, f"Private host not allowed: {host}"
    except ValueError:
        pass

    request = urllib.request.Request(
        url,
        headers={
            "User-Agent": "LodaLiteWebBrowser/0.0.1 (+local demo)",
            "Accept": "text/html,text/plain;q=0.9,*/*;q=0.5",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=15) as response:
            body = response.read(MAX_PAGE_BYTES + 1)
            content_type = response.headers.get_content_type()
            charset = response.headers.get_content_charset() or "utf-8"
    except urllib.error.HTTPError as exc:
        return 502, f"HTTP {exc.code} fetching {url}\n{exc.reason}"
    except Exception as exc:  # noqa: BLE001
        return 502, f"Fetch failed for {url}\n{exc}"

    truncated = len(body) > MAX_PAGE_BYTES
    body = body[:MAX_PAGE_BYTES]
    text = body.decode(charset, errors="replace")
    if content_type in ("text/html", "application/xhtml+xml"):
        extractor = TextExtractor()
        extractor.feed(text)
        text = extractor.text()
    else:
        text = text.strip()
    if not text:
        text = "(No readable text extracted.)"
    if truncated:
        text += "\n\n[truncated]"
    return 200, text


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def do_GET(self) -> None:
        parsed = urllib.parse.urlsplit(self.path)
        if parsed.path == "/page":
            query = urllib.parse.parse_qs(parsed.query)
            url = query.get("url", [""])[0]
            status, text = fetch_page_text(url)
            body = text.encode("utf-8", errors="replace")
            self.send_response(status)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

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
