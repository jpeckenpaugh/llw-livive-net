#!/usr/bin/env bash
#
# Run the cp-livive-net CI pipeline locally.
#
# This mirrors .github/workflows/ci.yml in the cp-livive-net submodule:
#   1. install dependencies (server, web, Python venv)
#   2. run the pytest API suite       -> artifacts/junit.xml
#   3. start a seeded backend         (:3000)
#   4. build + serve the web app      (:4173)
#   5. capture Playwright screenshots -> artifacts/screenshots/*.png
#   6. generate report.md/index.html/report.pdf -> artifacts/
#
# Usage:
#   ./run-report.sh                # full run
#   ./run-report.sh --open         # full run, then open index.html
#   ./run-report.sh --skip-tests   # skip pytest
#   ./run-report.sh --skip-install # reuse existing node_modules/.venv
#   ./run-report.sh --help
#
# Env overrides:
#   SKIP_INSTALL=1   same as --skip-install
#   SKIP_TESTS=1     same as --skip-tests
#   OPEN_REPORT=1    same as --open
#   KEEP_SERVICES=1  leave backend/preview running after the run (debugging)
#   PYTHON_BIN=...   use a specific Python (>= 3.10; CI uses 3.12)
#   NODE_BIN_DIR=... prepend a specific Node bin dir (Node 20-22; CI uses 22)
#
# Requirements: Node 20-22 and Python >= 3.10. CI uses Node 22 / Python 3.12;
# better-sqlite3 11.x does not build on newer Node versions.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUBMODULE="$ROOT_DIR/cp-livive-net"
SERVER_DIR="$SUBMODULE/server"
WEB_DIR="$SUBMODULE/web"
VENV="$SUBMODULE/.venv"
ARTIFACTS="$SUBMODULE/artifacts"
LOGS="$ARTIFACTS/logs"

BACKEND_PORT=3000
PREVIEW_PORT=4173
APP_URL="http://127.0.0.1:$PREVIEW_PORT"

OPEN_REPORT="${OPEN_REPORT:-0}"
SKIP_INSTALL="${SKIP_INSTALL:-0}"
SKIP_TESTS="${SKIP_TESTS:-0}"
KEEP_SERVICES="${KEEP_SERVICES:-0}"

BACKEND_PID=""
PREVIEW_PID=""
DB_DIR=""
TEST_STATUS=0

usage() {
  sed -n '3,29p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

for arg in "$@"; do
  case "$arg" in
    --open) OPEN_REPORT=1 ;;
    --skip-tests) SKIP_TESTS=1 ;;
    --skip-install) SKIP_INSTALL=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $arg (try --help)" >&2; exit 2 ;;
  esac
done

log()  { printf '\n==> %s\n' "$*"; }
warn() { printf '[warn] %s\n' "$*" >&2; }

cleanup() {
  local status=$?
  if [[ "$KEEP_SERVICES" != "1" ]]; then
    if [[ -n "$PREVIEW_PID" ]]; then
      kill "$PREVIEW_PID" 2>/dev/null || true
      wait "$PREVIEW_PID" 2>/dev/null || true
    fi
    if [[ -n "$BACKEND_PID" ]]; then
      kill "$BACKEND_PID" 2>/dev/null || true
      wait "$BACKEND_PID" 2>/dev/null || true
    fi
    if [[ -n "$DB_DIR" ]]; then
      rm -rf "$DB_DIR"
    fi
  fi
  exit "$status"
}
trap cleanup EXIT INT TERM

port_in_use() {
  local port=$1
  if command -v lsof >/dev/null 2>&1; then
    lsof -nP -iTCP:"$port" -sTCP:LISTEN -t 2>/dev/null | head -n1
  elif command -v ss >/dev/null 2>&1; then
    ss -ltn "sport = :$port" 2>/dev/null | awk 'NR>1 {print $0; exit}'
  fi
}

wait_for_url() {
  local url=$1 name=$2 logfile=$3
  for _ in $(seq 1 60); do
    if curl -fsS "$url" >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done
  echo "[error] $name did not become healthy at $url" >&2
  [[ -f "$logfile" ]] && tail -n 80 "$logfile" >&2
  return 1
}

# --- preflight ---------------------------------------------------------------

if [[ -n "${NODE_BIN_DIR:-}" ]]; then
  PATH="$NODE_BIN_DIR:$PATH"
  export PATH
  hash -r
fi

for cmd in node npm curl git; do
  command -v "$cmd" >/dev/null 2>&1 || {
    echo "[error] required command not found: $cmd" >&2
    exit 1
  }
done

NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]')"

# The backend pins better-sqlite3 11.x, which has prebuilt binaries for Node
# 20-22 (CI uses 22). Newer V8 versions break its native build, so try to
# switch to an installed Node 22 via nvm before giving up.
if [[ "$NODE_MAJOR" -lt 20 || "$NODE_MAJOR" -gt 22 ]]; then
  # Prefer an already-installed nvm-managed Node 20-22.
  for d in "$HOME"/.nvm/versions/node/v{20,21,22}.*/bin; do
    if [[ -x "$d/node" ]]; then
      PATH="$d:$PATH"
      export PATH
      hash -r
      break
    fi
  done
  NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]')"
fi

if [[ "$NODE_MAJOR" -lt 20 || "$NODE_MAJOR" -gt 22 ]]; then
  if [[ -s "${NVM_DIR:-$HOME/.nvm}/nvm.sh" ]]; then
    set +u
    # shellcheck disable=SC1091
    . "${NVM_DIR:-$HOME/.nvm}/nvm.sh"
    nvm use 22 >/dev/null 2>&1 || true
    set -u
    hash -r
    NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]')"
  fi
fi

if [[ "$NODE_MAJOR" -lt 20 || "$NODE_MAJOR" -gt 22 ]]; then
  echo "[error] Node 20-22 is required (CI uses 22); found $(node --version)." >&2
  echo "        better-sqlite3 11.x does not build on newer Node versions." >&2
  echo "        Try: nvm install 22 && nvm use 22" >&2
  exit 1
fi

# screenshots.py uses PEP 604 unions (str | None), so CI's Python 3.12 is the
# floor. Prefer a newer interpreter if the default python3 is too old (e.g. the
# macOS system Python 3.9).
pick_python() {
  local candidate
  for candidate in ${PYTHON_BIN:-} python3.13 python3.12 python3.11 python3.10 python3; do
    command -v "$candidate" >/dev/null 2>&1 || continue
    if "$candidate" -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)' 2>/dev/null; then
      command -v "$candidate"
      return 0
    fi
  done
  return 1
}

PYTHON="$(pick_python || true)"
if [[ -z "$PYTHON" ]]; then
  echo "[error] Python >= 3.10 is required (CI uses 3.12)." >&2
  echo "        Install it or set PYTHON_BIN=/path/to/python3.12" >&2
  exit 1
fi
echo "Using $(basename "$PYTHON") $("$PYTHON" -V 2>&1 | awk '{print $2}')"

if [[ ! -f "$SERVER_DIR/src/index.js" ]]; then
  log "Initializing cp-livive-net submodule"
  git -C "$ROOT_DIR" submodule update --init --recursive
fi

for port in "$BACKEND_PORT" "$PREVIEW_PORT"; do
  pid="$(port_in_use "$port" || true)"
  if [[ -n "$pid" ]]; then
    echo "[error] port $port is already in use (pid $pid); stop it and retry" >&2
    exit 1
  fi
done

mkdir -p "$ARTIFACTS" "$LOGS"
rm -rf "$ARTIFACTS/junit.xml" "$ARTIFACTS/screenshots" "$ARTIFACTS/text" \
       "$ARTIFACTS/report.md" "$ARTIFACTS/index.html" "$ARTIFACTS/report.pdf"
mkdir -p "$ARTIFACTS/screenshots" "$ARTIFACTS/text"

if [[ "$SKIP_INSTALL" != "1" ]]; then
  log "Installing server dependencies"
  (cd "$SERVER_DIR" && npm ci)

  log "Installing web dependencies"
  (cd "$WEB_DIR" && npm ci)

  log "Preparing Python venv"
  if [[ -x "$VENV/bin/python" ]] && \
     ! "$VENV/bin/python" -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)' 2>/dev/null; then
    warn "existing venv uses Python < 3.10; recreating it"
    rm -rf "$VENV"
  fi
  if [[ ! -x "$VENV/bin/python" ]]; then
    "$PYTHON" -m venv "$VENV"
  fi
  "$VENV/bin/python" -m pip install --upgrade pip --disable-pip-version-check
  "$VENV/bin/python" -m pip install --disable-pip-version-check \
    -r "$SUBMODULE/tests/requirements.txt" \
    -r "$SUBMODULE/scripts/requirements.txt"

  log "Installing Playwright Chromium"
  "$VENV/bin/python" -m playwright install chromium
else
  log "Skipping dependency installation (--skip-install)"
fi

# --- tests -------------------------------------------------------------------

if [[ "$SKIP_TESTS" != "1" ]]; then
  log "Running pytest API suite"
  if (cd "$SUBMODULE" && "$VENV/bin/python" -m pytest -v tests \
        --junitxml="$ARTIFACTS/junit.xml"); then
    TEST_STATUS=0
  else
    TEST_STATUS=$?
    warn "pytest failed (exit $TEST_STATUS); continuing so the report is still generated"
  fi
else
  log "Skipping pytest (--skip-tests)"
fi

# --- seeded backend ----------------------------------------------------------

log "Starting seeded backend on :$BACKEND_PORT"
DB_DIR="$(mktemp -d "${TMPDIR:-/tmp}/cp-livive-db.XXXXXX")"
(
  cd "$SERVER_DIR"
  exec env SEED_DEMO=1 DB_PATH="$DB_DIR/app.db" PORT="$BACKEND_PORT" \
    node src/index.js
) >"$LOGS/backend.log" 2>&1 &
BACKEND_PID=$!

if ! wait_for_url "http://127.0.0.1:$BACKEND_PORT/health" "backend" "$LOGS/backend.log"; then
  exit 1
fi
echo "backend healthy"

# --- frontend ----------------------------------------------------------------

log "Building frontend"
(cd "$WEB_DIR" && npm run build)

log "Serving production build on :$PREVIEW_PORT"
(
  cd "$WEB_DIR"
  exec ./node_modules/.bin/vite preview \
    --host 127.0.0.1 --port "$PREVIEW_PORT" --strictPort
) >"$LOGS/preview.log" 2>&1 &
PREVIEW_PID=$!

if ! wait_for_url "$APP_URL/" "frontend" "$LOGS/preview.log"; then
  exit 1
fi
echo "frontend serving"

# --- screenshots + report ----------------------------------------------------

log "Capturing screenshots"
APP_URL="$APP_URL" "$VENV/bin/python" "$SUBMODULE/scripts/screenshots.py" \
  | tee "$LOGS/screenshots.log"

log "Generating report"
(cd "$SUBMODULE" && "$VENV/bin/python" scripts/report.py) | tee "$LOGS/report.log"

# --- summary -----------------------------------------------------------------

log "Done"
printf 'Artifacts: %s\n' "$ARTIFACTS"
printf '  - %s\n' "$ARTIFACTS/index.html"
printf '  - %s\n' "$ARTIFACTS/report.md"
printf '  - %s\n' "$ARTIFACTS/report.pdf"
[[ -f "$ARTIFACTS/junit.xml" ]] && printf '  - %s\n' "$ARTIFACTS/junit.xml"
printf '  - %s\n' "$ARTIFACTS/screenshots/"
printf '  - %s\n' "$ARTIFACTS/text/"
printf 'Logs: %s\n' "$LOGS"

if [[ "$OPEN_REPORT" == "1" ]]; then
  if [[ "$(uname -s)" == "Darwin" ]]; then
    open "$ARTIFACTS/index.html"
  elif command -v xdg-open >/dev/null 2>&1; then
    xdg-open "$ARTIFACTS/index.html" >/dev/null 2>&1 || true
  else
    warn "no 'open'/'xdg-open' available; open $ARTIFACTS/index.html manually"
  fi
fi

if [[ "$TEST_STATUS" -ne 0 ]]; then
  warn "pytest failed; generated report anyway (exit $TEST_STATUS)"
fi
exit "$TEST_STATUS"
