#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
IMAGE="${ROOT}/build/orbi-uefi-x86_64.img"
CODE=""
VARS=""
for candidate in /usr/share/OVMF/OVMF_CODE.fd /usr/share/ovmf/OVMF_CODE.fd /usr/share/OVMF/OVMF_CODE_4M.fd; do
  if [[ -f "$candidate" ]]; then CODE="$candidate"; break; fi
done
for candidate in /usr/share/OVMF/OVMF_VARS.fd /usr/share/ovmf/OVMF_VARS.fd /usr/share/OVMF/OVMF_VARS_4M.fd; do
  if [[ -f "$candidate" ]]; then VARS="$candidate"; break; fi
done
if [[ -z "$CODE" || -z "$VARS" || ! -s "$IMAGE" ]]; then
  echo "OVMF firmware or UEFI image missing" >&2
  exit 2
fi
tmp="$(mktemp -d)"
trap 'if [[ -n "${ORBI_SERIAL_LOG:-}" ]]; then cp "$tmp/serial-positive.log" "$ORBI_SERIAL_LOG"; fi; rm -rf "$tmp"' EXIT
run_qemu() {
  local image="$1" log="$2" vars="$3"
  cp "$VARS" "$vars"
  set +e
  timeout 12s qemu-system-x86_64 \
    -machine q35 -m 512 \
    -drive if=pflash,format=raw,readonly=on,file="$CODE" \
    -drive if=pflash,format=raw,file="$vars" \
    -drive format=raw,file="$image" \
    -display none -serial stdio -monitor none -no-reboot -no-shutdown \
    >"$log" 2>&1
  local status=$?
  set -e
  if [[ "$status" -ne 124 && "$status" -ne 0 ]]; then
    cat "$log" >&2
    echo "QEMU exited unexpectedly: $status" >&2
    return 1
  fi
}
run_qemu "$IMAGE" "$tmp/serial-positive.log" "$tmp/OVMF-positive.fd"
if ! grep -Fq "ORBI_UEFI_LOADER_ENTRY_V1" "$tmp/serial-positive.log" ||
   ! grep -Fq "ORBI_NATIVE_KERNEL_ENTRY_V1" "$tmp/serial-positive.log"; then
  cat "$tmp/serial-positive.log" >&2
  echo "Valid development image did not reach native kernel entry" >&2
  exit 1
fi
# Corrupt only the manifest digest. The loader must reject it before allocating
# or transferring control to the kernel entry point.
python3 - "$IMAGE" "$tmp/corrupt.img" <<'PY'
import pathlib, struct, sys
image = bytearray(pathlib.Path(sys.argv[1]).read_bytes())
root = 19 * 512
entry = root + 64
if image[entry:entry + 11] != b"KERNEL  MAN":
    raise SystemExit("kernel manifest directory entry missing")
cluster = struct.unpack_from("<H", image, entry + 26)[0]
data_start = 33 * 512
image[data_start + (cluster - 2) * 512 + 72] ^= 0x01
pathlib.Path(sys.argv[2]).write_bytes(image)
PY
run_qemu "$tmp/corrupt.img" "$tmp/serial-negative.log" "$tmp/OVMF-negative.fd"
if ! grep -Fq "ORBI_UEFI_LOADER_ENTRY_V1" "$tmp/serial-negative.log"; then
  cat "$tmp/serial-negative.log" >&2
  echo "Corrupt-manifest test did not reach the UEFI loader" >&2
  exit 1
fi
if grep -Fq "ORBI_NATIVE_KERNEL_ENTRY_V1" "$tmp/serial-negative.log"; then
  cat "$tmp/serial-negative.log" >&2
  echo "Corrupt manifest reached native kernel entry" >&2
  exit 1
fi
python3 - "$IMAGE" "$tmp/corrupt-signature.img" <<'PY'
import pathlib, struct, sys
image = bytearray(pathlib.Path(sys.argv[1]).read_bytes())
entry = 19 * 512 + 64
cluster = struct.unpack_from("<H", image, entry + 26)[0]
image[33 * 512 + (cluster - 2) * 512 + 104] ^= 0x01
pathlib.Path(sys.argv[2]).write_bytes(image)
PY
run_qemu "$tmp/corrupt-signature.img" "$tmp/serial-bad-signature.log" "$tmp/OVMF-bad-signature.fd"
if ! grep -Fq "ORBI_UEFI_LOADER_ENTRY_V1" "$tmp/serial-bad-signature.log" ||
   grep -Fq "ORBI_NATIVE_KERNEL_ENTRY_V1" "$tmp/serial-bad-signature.log"; then
  cat "$tmp/serial-bad-signature.log" >&2
  echo "Invalid Ed25519 signature was not rejected before native kernel entry" >&2
  exit 1
fi
echo "QEMU/OVMF valid manifest boot, digest rejection and Ed25519 rejection: PASS"
