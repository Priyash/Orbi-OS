#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
python3 -m unittest discover -s ../services/agent-os/reference -p 'test_*.py' -v
python3 -m unittest discover -s ../fabric/hardware -p 'test_*.py' -v
python3 -m unittest discover -s ../platforms/common/runtime -p 'test_*.py' -v
python3 -m unittest discover -s ../fabric/runtime -p 'test_*.py' -v
python3 -m unittest discover -s ../platforms/linux/supervisor -p 'test_*.py' -v
python3 -m unittest discover -s ../platforms/linux/sandbox -p 'test_*.py' -v
python3 -m py_compile ../services/agent-os/reference/*.py ../fabric/hardware/*.py ../platforms/common/runtime/*.py ../fabric/runtime/*.py ../platforms/linux/supervisor/*.py ../platforms/linux/sandbox/*.py scripts/*.py
node --check ../apps/intent-horizon/App.js
python3 scripts/validate_project.py
