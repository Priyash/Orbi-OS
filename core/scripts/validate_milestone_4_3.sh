#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
python3 -m unittest discover -s platform/agent-runtime -p 'test_*.py' -v
python3 -m unittest discover -s platform/hardware-fabric -p 'test_*.py' -v
python3 -m unittest discover -s platform/platform-runtime -p 'test_*.py' -v
python3 -m unittest discover -s platform/orbi-fabric -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-supervisor -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v
python3 -m py_compile platform/agent-runtime/*.py platform/hardware-fabric/*.py platform/platform-runtime/*.py platform/orbi-fabric/*.py platform/linux-supervisor/*.py platform/linux-sandbox/*.py scripts/*.py
node --check App.js
python3 scripts/validate_project.py
