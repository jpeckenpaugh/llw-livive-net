#!/usr/bin/env python3.14
"""LodaLiteWeb: a reduced-fidelity, inspectable model of the cp.livive.net SPA.

This is a distillation test, not a replacement for the Playwright harness. It
reproduces the six text snapshots from the happy-dom experiment using only the
Python standard library and the backend API.

What is modeled:
  * sign-in per role (admin, technician, customer)
  * the route sequence: login, dashboard, job detail
  * the text content of each view, assembled from API data and known labels
  * date/currency/status formatting

What is intentionally reduced:
  * no JavaScript, React, DOM, CSS, or browser
  * no layout engine; line order and spacing are approximated
  * no event handling, polling, or interactive state
  * no screenshot or PDF output

Every view also writes an inspectable state document containing the user,
route, fetched data, and transition log used to produce the text.

Usage:
    # against an already-running backend
    python3.14 lodalite_web.py

    # start a seeded backend first
    python3.14 lodalite_web.py --start-server --node /path/to/node22/bin/node

    # preview frontend instead of backend (requires --api-prefix /api)
    python3.14 lodalite_web.py --base-url http://127.0.0.1:4173 --api-prefix /api
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any

APP_TITLE = "cp.livive.net — Client Portal"
BRAND = "cp.livive.net"
ROLE_LABEL = {"admin": "Admin", "technician": "Technician", "customer": "Customer"}
DEMO_ACCOUNTS = (
    ("Admin Owner", "admin@cp.livive.net", "admin123", "admin"),
    ("Tech One", "tech1@cp.livive.net", "tech123", "technician"),
    ("Tech Two", "tech2@cp.livive.net", "tech123", "technician"),
    ("Client One", "client1@cp.livive.net", "client123", "customer"),
    ("Client Two", "client2@cp.livive.net", "client123", "customer"),
    ("Client Three", "client3@cp.livive.net", "client123", "customer"),
)
JOB_STATUSES = ("pending", "scheduled", "in_progress", "completed")
BUILD_REPORT = "Build report"


# ---------------------------------------------------------------------------
# HTTP client
# ---------------------------------------------------------------------------


class ApiError(RuntimeError):
    def __init__(self, status: int, code: str, message: str) -> None:
        super().__init__(f"{status} {code}: {message}")
        self.status = status
        self.code = code
        self.message = message


class ApiClient:
    """Minimal JSON client with the same conventions as web/src/api.ts.

    The backend marks the session cookie ``Secure``. Over plain HTTP, cookiejar
    implementations correctly refuse to send it, so this client keeps the token
    explicitly and adds a ``Cookie`` header itself.
    """

    def __init__(self, base_url: str, api_prefix: str = "", timeout: float = 20.0) -> None:
        self.base_url = base_url.rstrip("/")
        self.api_prefix = "/" + api_prefix.strip("/") if api_prefix.strip("/") else ""
        self.timeout = timeout
        self.sid: str | None = None
        self.calls: list[dict[str, Any]] = []

    def _url(self, path: str) -> str:
        if not path.startswith("/"):
            path = "/" + path
        return f"{self.base_url}{self.api_prefix}{path}"

    def request(
        self,
        method: str,
        path: str,
        body: dict[str, Any] | None = None,
        *,
        auth: bool = True,
    ) -> Any:
        url = self._url(path)
        data = json.dumps(body).encode("utf-8") if body is not None else None
        headers = {"Accept": "application/json"}
        if data is not None:
            headers["Content-Type"] = "application/json"
        if method.upper() not in ("GET", "HEAD"):
            headers["X-Requested-With"] = "XMLHttpRequest"
        if auth and self.sid:
            headers["Cookie"] = f"sid={self.sid}"

        request = urllib.request.Request(url, data=data, headers=headers, method=method.upper())
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                self._capture_cookie(response.headers)
                status = response.status
                raw = response.read()
        except urllib.error.HTTPError as exc:
            self._capture_cookie(exc.headers)
            payload = _decode_json(exc.read())
            error = payload.get("error", {}) if isinstance(payload, dict) else {}
            raise ApiError(
                exc.code,
                str(error.get("code", "request_failed")),
                str(error.get("message", f"HTTP {exc.code}")),
            ) from None

        self.calls.append({"method": method.upper(), "path": path, "status": status})
        return _decode_json(raw)

    def _capture_cookie(self, headers: Any) -> None:
        values = headers.get_all("Set-Cookie") if hasattr(headers, "get_all") else []
        for value in values or []:
            match = re.search(r"(?:^|;\s*)sid=([^;]+)", value)
            if match:
                self.sid = match.group(1)
                return

    def get(self, path: str, *, auth: bool = True) -> Any:
        return self.request("GET", path, auth=auth)

    def post(self, path: str, body: dict[str, Any] | None = None) -> Any:
        return self.request("POST", path, body)


def _decode_json(raw: bytes) -> Any:
    if not raw:
        return None
    return json.loads(raw.decode("utf-8"))


# ---------------------------------------------------------------------------
# Formatting helpers
# ---------------------------------------------------------------------------


def format_date(value: str | None) -> str:
    if not value:
        return "—"
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00")).astimezone()
    except ValueError:
        return value
    # Matches the en-US output of the SPA's toLocaleString options closely:
    # Dec 5, 2026, 03:23 AM
    return f"{parsed:%b} {parsed.day}, {parsed.year}, {parsed:%I:%M %p}"


def format_money(cents: int | None) -> str:
    return f"${(cents or 0) / 100:,.2f}"


def status_label(value: str) -> str:
    return value.replace("_", " ").title()


def role_path(role: str, suffix: str = "") -> str:
    return f"/{role}{suffix}"


# ---------------------------------------------------------------------------
# Scenario definition
# ---------------------------------------------------------------------------


@dataclass(frozen=True, slots=True)
class View:
    name: str
    role: str | None
    path: str
    phase: str


VIEWS: tuple[View, ...] = (
    View("login", None, "/login", "login"),
    View("admin-dashboard", "admin", "/admin", "dashboard"),
    View("admin-job-detail", "admin", "/admin/jobs/1", "job_detail"),
    View("technician-dashboard", "technician", "/technician", "dashboard"),
    View("customer-dashboard", "customer", "/customer", "dashboard"),
    View("customer-quote", "customer", "/customer/jobs/1", "job_detail"),
)


# ---------------------------------------------------------------------------
# Renderer
# ---------------------------------------------------------------------------


def _header(path: str, user: dict[str, Any] | None) -> list[str]:
    lines = [APP_TITLE, path, "", BRAND]
    if user:
        lines.append(str(user["name"]))
        lines.append(ROLE_LABEL[str(user["role"])])
        if user["role"] == "admin":
            lines.append(BUILD_REPORT)
        lines.append("Log out")
    return lines


def _job_card(job: dict[str, Any]) -> list[str]:
    technician = job.get("technician_name") or "unassigned"
    return [
        str(job["title"]),
        str(job["address"]),
        status_label(str(job["status"])),
        f"{job['customer_name']} · {technician}",
        format_date(job.get("created_at")),
    ]


def _render_login() -> str:
    lines = [
        APP_TITLE,
        "/login",
        "",
        BRAND,
        "",
        "Client Portal & Field Service Manager",
        "",
        "EMAIL",
        "PASSWORD",
        "Sign in",
        "DEMO ACCOUNTS",
    ]
    lines.extend(label for label, _email, _password, _role in DEMO_ACCOUNTS)
    return "\n".join(lines)


def _render_admin_dashboard(user: dict[str, Any], data: dict[str, Any]) -> str:
    lines = [*_header(role_path("admin"), user), "Admin dashboard", "New Job"]

    lines.extend(
        [
            "TITLE",
            "ADDRESS",
            "DESCRIPTION",
            "CUSTOMER",
            "Select customer…",
        ]
    )
    for customer in data["customers"]:
        lines.append(f"{customer['name']} ({customer['email']})")

    lines.extend(["TECHNICIAN", "Unassigned"])
    for technician in data["technicians"]:
        lines.append(f"{technician['name']} ({technician['email']})")

    lines.extend(["STATUS", *[status.replace("_", " ") for status in JOB_STATUSES], "Create job", "All jobs"])
    for job in data["jobs"]:
        lines.extend(_job_card(job))
    return "\n".join(lines)


def _render_technician_dashboard(user: dict[str, Any], data: dict[str, Any]) -> str:
    lines = [
        *_header(role_path("technician"), user),
        "Technician dashboard",
        "My assigned jobs",
    ]
    for job in data["jobs"]:
        lines.extend(_job_card(job))
    return "\n".join(lines)


def _render_customer_dashboard(user: dict[str, Any], data: dict[str, Any]) -> str:
    lines = [*_header(role_path("customer"), user), "My jobs"]
    for job in data["jobs"]:
        lines.extend(_job_card(job))
    return "\n".join(lines)


def _render_job_detail(user: dict[str, Any], data: dict[str, Any]) -> str:
    role = str(user["role"])
    job = data["job"]
    detail = data["detail"]
    customer = detail["customer"]
    technician = detail.get("technician")
    quote = detail.get("quote")
    invoice = detail.get("invoice")
    messages = detail.get("messages", [])

    lines = [
        *_header(role_path(role, f"/jobs/{job['id']}"), user),
        f"← Back to {role} dashboard",
        str(job["title"]),
        status_label(str(job["status"])),
        "",
        str(job["address"]),
    ]
    if job.get("description"):
        lines.extend(["", str(job["description"]), ""])
    else:
        lines.append("")

    lines.extend(
        [
            "CUSTOMER",
            f"{customer['name']} ({customer['email']})",
            "TECHNICIAN",
            f"{technician['name']} ({technician['email']})" if technician else "Unassigned",
            "CREATED",
            format_date(job.get("created_at")),
        ]
    )

    if role == "admin":
        lines.extend(
            [
                "STATUS",
                *[status.replace("_", " ") for status in JOB_STATUSES],
                "TECHNICIAN",
                "Unassigned",
            ]
        )
        lines.extend(str(tech["name"]) for tech in data.get("technicians", []))
        lines.append("Save")

    # Message thread.
    lines.extend(["Messages", "Refresh"])
    for message in messages:
        lines.append(str(message["sender_name"]))
        if message.get("visibility") == "internal":
            lines.append("Internal")
        lines.append(format_date(message.get("created_at")))
        lines.extend(["", str(message["body"]), ""])

    if role in ("admin", "technician"):
        lines.extend(["Shared", "Internal note"])
    lines.append("Send")

    if role != "technician":
        lines.extend(_render_quote(role, quote))
        lines.extend(_render_invoice(role, invoice))

    return "\n".join(lines)


def _render_quote(role: str, quote: dict[str, Any] | None) -> list[str]:
    lines = ["Quote"]
    if not quote:
        lines.extend(["No quote yet", "Your quote will appear here once sent."])
        return lines

    lines.append(status_label(str(quote["status"])))
    lines.extend(_line_item_table(quote["items"], None))
    total = sum(int(item["quantity"]) * int(item["unit_price"]) for item in quote["items"])
    lines.append(f"Total\t{format_money(total)}")

    if role == "customer" and quote["status"] in ("draft", "sent"):
        lines.extend(
            [
                "Comment (optional)",
                "Approve",
                "Reject",
            ]
        )
    return lines


def _render_invoice(role: str, invoice: dict[str, Any] | None) -> list[str]:
    lines = ["Invoice"]
    if not invoice:
        lines.extend(["No invoice yet", "Your invoice will appear here once issued."])
        return lines

    lines.append(status_label(str(invoice["status"])))
    lines.extend(_line_item_table(invoice["items"], int(invoice["total_cents"])))
    if role == "admin":
        lines.extend(["Status:", "draft", "sent", "paid"])
    return lines


def _line_item_table(items: list[dict[str, Any]], total_cents: int | None) -> list[str]:
    lines = ["DESCRIPTION\tQTY\tUNIT\tUNIT PRICE\tAMOUNT"]
    for item in items:
        quantity = int(item["quantity"])
        unit_price = int(item["unit_price"])
        lines.append(
            "\t".join(
                (
                    str(item["description"]),
                    str(quantity),
                    str(item["unit"]),
                    format_money(unit_price),
                    format_money(quantity * unit_price),
                )
            )
        )
    if total_cents is not None:
        lines.append(f"Total\t{format_money(total_cents)}")
    return lines


def render(view: View, user: dict[str, Any] | None, data: dict[str, Any]) -> str:
    if view.phase == "login":
        return _render_login()
    if view.phase == "dashboard":
        if view.role == "admin":
            return _render_admin_dashboard(user or {}, data)
        if view.role == "technician":
            return _render_technician_dashboard(user or {}, data)
        return _render_customer_dashboard(user or {}, data)
    if view.phase == "job_detail":
        return _render_job_detail(user or {}, data)
    raise ValueError(f"unknown phase: {view.phase}")


# ---------------------------------------------------------------------------
# State machine
# ---------------------------------------------------------------------------


class LodaLiteWeb:
    """Explicit, inspectable state transitions over the reduced view model."""

    def __init__(self, base_url: str, api_prefix: str, out_dir: Path) -> None:
        self.base_url = base_url
        self.api_prefix = api_prefix
        self.out_dir = out_dir
        self.sessions: dict[str, tuple[ApiClient, dict[str, Any]]] = {}
        self.events: list[dict[str, Any]] = []

    def emit(self, action: str, **fields: Any) -> None:
        self.events.append({"step": len(self.events) + 1, "action": action, **fields})

    def login(self, role: str) -> tuple[ApiClient, dict[str, Any]]:
        if role in self.sessions:
            return self.sessions[role]

        email = next(email for _label, email, _password, account_role in DEMO_ACCOUNTS if account_role == role)
        password = next(password for _label, _email, password, account_role in DEMO_ACCOUNTS if account_role == role)
        client = ApiClient(self.base_url, self.api_prefix)
        self.emit("login_start", role=role, email=email)
        payload = client.post("/auth/login", {"email": email, "password": password})
        user = payload["user"]
        self.sessions[role] = (client, user)
        self.emit("login_complete", role=role, user=user, calls=client.calls)
        return client, user

    def load(self, view: View) -> tuple[dict[str, Any] | None, dict[str, Any], list[dict[str, Any]]]:
        start = len(self.events)
        if view.phase == "login":
            self.emit("navigate", view=view.name, path=view.path)
            return None, {}, self.events[start:]

        assert view.role is not None
        client, user = self.login(view.role)
        self.emit("navigate", view=view.name, path=view.path, role=view.role)
        data: dict[str, Any] = {}

        if view.phase == "dashboard":
            data["jobs"] = client.get("/jobs")["jobs"]
            if view.role == "admin":
                data["customers"] = client.get("/users?role=customer")["users"]
                data["technicians"] = client.get("/users?role=technician")["users"]
        elif view.phase == "job_detail":
            job_id = int(view.path.rsplit("/", 1)[1])
            detail = client.get(f"/jobs/{job_id}")
            data["job"] = detail["job"]
            data["detail"] = detail
            if view.role == "admin":
                data["technicians"] = client.get("/users?role=technician")["users"]
        else:
            raise ValueError(f"unknown phase: {view.phase}")

        self.emit("loaded", view=view.name, calls=client.calls[-4:])
        return user, data, self.events[start:]

    def run(self) -> dict[str, Any]:
        text_dir = self.out_dir / "text"
        state_dir = self.out_dir / "state"
        for directory in (text_dir, state_dir):
            directory.mkdir(parents=True, exist_ok=True)

        manifest: dict[str, Any] = {
            "base_url": self.base_url,
            "api_prefix": self.api_prefix,
            "views": [],
        }

        for view in VIEWS:
            user, data, view_events = self.load(view)
            text = render(view, user, data)
            text_path = text_dir / f"{view.name}.txt"
            text_path.write_text(text + "\n", encoding="utf-8")

            state = {
                "view": view.name,
                "phase": view.phase,
                "route": view.path,
                "role": view.role,
                "user": user,
                "data": data,
                "transitions": view_events,
            }
            state_path = state_dir / f"{view.name}.json"
            state_path.write_text(json.dumps(state, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

            manifest["views"].append(
                {
                    "name": view.name,
                    "phase": view.phase,
                    "route": view.path,
                    "role": view.role,
                    "text": str(text_path.relative_to(self.out_dir)),
                    "state": str(state_path.relative_to(self.out_dir)),
                    "characters": len(text) + 1,
                    "lines": text.count("\n") + 1,
                }
            )
            print(f"wrote {text_path}")
            print(f"wrote {state_path}")

        # Combined Markdown makes the reduced snapshots easy to read in one pass.
        combined = ["# LodaLiteWeb snapshots", "", f"_Base URL: `{self.base_url}`_", ""]
        for entry in manifest["views"]:
            combined.extend([f"## {entry['name']}", "", "~~~text", (self.out_dir / entry["text"]).read_text(encoding="utf-8").rstrip(), "~~~", ""])
        (self.out_dir / "snapshots.md").write_text("\n".join(combined), encoding="utf-8")

        manifest["transitions"] = self.events
        (self.out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {self.out_dir / 'snapshots.md'}")
        print(f"wrote {self.out_dir / 'manifest.json'}")
        return manifest


# ---------------------------------------------------------------------------
# Server lifecycle
# ---------------------------------------------------------------------------


def _health_ok(url: str) -> bool:
    try:
        with urllib.request.urlopen(url, timeout=1.0) as response:
            return response.status == 200
    except Exception:
        return False


def _start_backend(base_url: str, server_dir: Path, node: str, log_path: Path):
    parsed = urllib.parse.urlsplit(base_url)
    port = parsed.port or 80
    health = f"{base_url.rstrip('/')}/health"
    if _health_ok(health):
        print(f"reusing backend at {base_url}")
        return None, None

    db_dir = tempfile.mkdtemp(prefix="lodalite-db-")
    env = {
        **os.environ,
        "SEED_DEMO": "1",
        "DB_PATH": str(Path(db_dir) / "app.db"),
        "PORT": str(port),
    }
    log = log_path.open("w", encoding="utf-8")
    process = subprocess.Popen(
        [node, "src/index.js"],
        cwd=server_dir,
        env=env,
        stdout=log,
        stderr=subprocess.STDOUT,
    )
    print(f"starting backend on :{port} (log: {log_path})")
    for _ in range(100):
        if process.poll() is not None:
            break
        if _health_ok(health):
            return process, db_dir
        time.sleep(0.1)

    log.close()
    process.terminate()
    tail = log_path.read_text(encoding="utf-8", errors="replace")[-2000:]
    raise RuntimeError(f"backend did not become healthy at {health}\n{tail}")


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="LodaLiteWeb reduced-fidelity snapshot generator")
    parser.add_argument("--base-url", default="http://127.0.0.1:3000", help="Backend or preview base URL")
    parser.add_argument("--api-prefix", default="", help="Prefix for API calls (e.g. /api for Vite preview)")
    parser.add_argument("--out-dir", type=Path, default=Path("artifacts/lodalite-web"))
    parser.add_argument("--start-server", action="store_true", help="Start a seeded backend if not already running")
    parser.add_argument("--server-dir", type=Path, default=Path("cp-livive-net/server"))
    parser.add_argument("--node", default="node", help="Node binary used with --start-server")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    if sys.version_info < (3, 14):
        print("lodalite_web.py requires Python 3.14+", file=sys.stderr)
        return 2

    args = parse_args(argv or sys.argv[1:])
    out_dir = args.out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    for generated in ("text", "state"):
        directory = out_dir / generated
        if directory.exists():
            shutil.rmtree(directory)

    if not args.base_url.startswith(("http://", "https://")):
        print("--base-url must start with http:// or https://", file=sys.stderr)
        return 2

    backend = None
    db_dir = None
    try:
        if args.start_server:
            backend, db_dir = _start_backend(
                args.base_url,
                args.server_dir.resolve(),
                args.node,
                out_dir / "backend.log",
            )

        machine = LodaLiteWeb(args.base_url, args.api_prefix, out_dir)
        machine.run()
    finally:
        if backend is not None:
            backend.terminate()
            try:
                backend.wait(timeout=5)
            except subprocess.TimeoutExpired:
                backend.kill()
        if db_dir:
            shutil.rmtree(db_dir, ignore_errors=True)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
