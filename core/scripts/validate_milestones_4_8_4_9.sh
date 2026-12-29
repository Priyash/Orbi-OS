#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
python3 scripts/validate_project.py
python3 -m py_compile ../platforms/common/kernel-boot/*.py ../platforms/linux/sandbox/*.py ../platforms/linux/supervisor/*.py ../services/agent-os/reference/*.py ../fabric/hardware/*.py ../platforms/common/runtime/*.py ../fabric/runtime/*.py ../services/core/*.py ../apps/intent-horizon/shell-reference/*.py ../services/updates/*.py scripts/*.py
PYTHONPATH=../platforms/common/kernel-boot python3 -m unittest discover -s ../platforms/common/kernel-boot -p 'test_*.py' -v
python3 -m unittest discover -s ../platforms/linux/sandbox -p 'test_*.py' -v
python3 -m unittest discover -s ../platforms/linux/supervisor -p 'test_*.py' -v
PYTHONPATH=../services/agent-os/reference python3 -m unittest discover -s ../services/agent-os/reference -p 'test_*.py' -v
PYTHONPATH=../fabric/hardware python3 -m unittest discover -s ../fabric/hardware -p 'test_*.py' -v
PYTHONPATH=../platforms/common/runtime python3 -m unittest discover -s ../platforms/common/runtime -p 'test_*.py' -v
PYTHONPATH=../fabric/runtime python3 -m unittest discover -s ../fabric/runtime -p 'test_*.py' -v
PYTHONPATH=../services/core python3 -m unittest discover -s ../services/core -p 'test_*.py' -v
PYTHONPATH=../apps/intent-horizon/shell-reference python3 -m unittest discover -s ../apps/intent-horizon/shell-reference -p 'test_*.py' -v
PYTHONPATH=../services/updates python3 -m unittest discover -s ../services/updates -p 'test_*.py' -v
make -C ../platforms/linux/supervisor/native clean all
make -C ../platforms/x86_64/uefi clean image host-test host-test
python3 -m unittest discover -s ../platforms/x86_64/uefi/tests -p 'test_*.py' -v
bash ../platforms/x86_64/uefi/scripts/qemu_boot_smoke.sh
python3 ../platforms/sel4/sdf_preflight.py
