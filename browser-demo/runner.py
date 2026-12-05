"""Pyodide host for the LodaLiteWeb browser demo.

The Rust Wasm guest is exposed to Python through window.lodaBridge. Python
drives the scenario, reads the guest output, compares golden snapshots, and
builds a Markdown report string.
"""

import json
import sys

from js import window


def _view_record(bridge, index):
    record = json.loads(str(bridge.renderViewJson(index)))
    name = str(record["name"])
    golden = str(window.lodaGolden(name))
    record["golden_match"] = record["text"] == golden
    return record


def make_report():
    bridge = window.lodaBridge
    count = int(bridge.viewCount())
    views = [_view_record(bridge, index) for index in range(count)]
    matched = sum(1 for view in views if view["golden_match"])

    lines = [
        "# LodaLiteWeb browser demo",
        "",
        f"- Python: `{sys.version.split()[0]}` in Pyodide",
        f"- Rust ABI: `{int(bridge.abiVersion())}`",
        f"- Views: `{matched}/{count}` exact golden matches",
        f"- Guest linear memory: `{int(bridge.guestMemoryBytes())}` bytes",
        "",
    ]
    for view in views:
        status = "exact" if view["golden_match"] else "DIFF"
        lines.extend(
            [
                f"## {view['name']} ({status})",
                "",
                f"phase=`{view['phaseName']}` transitions=`{view['transitions']}` "
                f"user=`{view['userId']}` job=`{view['jobId']}`",
                "",
                "~~~text",
                view["text"].rstrip(),
                "~~~",
                "",
            ]
        )

    return json.dumps(
        {
            "views": views,
            "markdown": "\n".join(lines),
            "summary": {
                "views": count,
                "matched": matched,
                "abi": int(bridge.abiVersion()),
                "guestMemoryBytes": int(bridge.guestMemoryBytes()),
                "pythonVersion": sys.version.split()[0],
            },
        },
        ensure_ascii=False,
    )
