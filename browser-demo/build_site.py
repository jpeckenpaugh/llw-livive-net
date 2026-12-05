#!/usr/bin/env python3
"""Build the static GitHub Pages site for the browser demo.

The local demo uses serve.py's /page proxy. GitHub Pages has no server-side
proxy, so this build captures the current favorites into static text files and
writes a pages.json URL mapping for the browser to fall back to.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path

DEMO = Path(__file__).resolve().parent
sys.path.insert(0, str(DEMO))
from serve import fetch_page_text  # noqa: E402

FAVORITES = [
    ("cp", "https://cp.livive.net/login"),
    ("lexd", "https://lexd.livive.net/"),
    ("mo-lab", "https://mo-lab.livive.net/"),
]

ASSETS = ["index.html", "hypervisor.js", "styles.css", "CNAME"]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=DEMO.parent / "_site")
    parser.add_argument(
        "--wasm",
        type=Path,
        default=DEMO.parent
        / "lodalite-web-wasm"
        / "target"
        / "wasm32-unknown-unknown"
        / "release"
        / "lodalite_web_wasm.wasm",
    )
    args = parser.parse_args()

    out = args.out.resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    for name in ASSETS:
        source = DEMO / name
        if source.exists():
            shutil.copy2(source, out / name)

    if not args.wasm.is_file():
        print(f"missing wasm: {args.wasm}", file=sys.stderr)
        return 1
    shutil.copy2(args.wasm, out / "lodalite.wasm")
    (out / ".nojekyll").write_text("", encoding="utf-8")

    pages_dir = out / "pages"
    pages_dir.mkdir()
    pages: dict[str, str] = {}
    for slug, url in FAVORITES:
        status, text = fetch_page_text(url)
        if status != 200:
            text = f"Capture failed ({status}) for {url}\n\n{text}"
        target = f"pages/{slug}.txt"
        (out / target).write_text(text + "\n", encoding="utf-8")
        pages[url] = target
        print(f"{url} -> {target} ({len(text)} bytes, status {status})")

    (out / "pages.json").write_text(
        json.dumps(pages, indent=2) + "\n", encoding="utf-8"
    )
    print(f"static site written to {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
