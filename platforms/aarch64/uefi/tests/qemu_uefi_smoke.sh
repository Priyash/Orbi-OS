#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
KERNEL="$ROOT/platforms/aarch64/kernel/build/orbi-kernel-aarch64.elf"
EFI="$ROOT/platforms/aarch64/kernel/build/BOOTAA64-DEV.EFI"
WORK="$(mktemp -d)"
IMAGE="$WORK/orbi-aarch64-uefi.img"
LOG="$WORK/serial.log"
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT

for tool in qemu-system-aarch64 mkfs.vfat mmd mcopy timeout virt-fw-vars; do
  command -v "$tool" >/dev/null 2>&1 || { echo "missing required tool: $tool" >&2; exit 2; }
done
[[ -s "$KERNEL" && -s "$EFI" ]] || { echo "AArch64 kernel or EFI loader artifact missing" >&2; exit 2; }

CODE=""
VARS_TEMPLATE=""
CODE="/usr/share/AAVMF/AAVMF_CODE.no-secboot.fd"
[[ -s "$CODE" ]] || {
  echo "AArch64 non-Secure-Boot firmware CODE image not found: $CODE" >&2
  exit 2
}
echo "AArch64 QEMU firmware: $CODE (non-Secure-Boot, fresh un-enrolled variable store)"
VARS_TEMPLATE="/usr/share/AAVMF/AAVMF_VARS.fd"
[[ -s "$VARS_TEMPLATE" ]] || { echo "AAVMF variable-store template not found" >&2; exit 2; }
VARS="$WORK/uefi-vars.fd"
# Disable Secure Boot in a private test copy and remove the platform key so
# the unsigned development loader can be exercised only in this QEMU fixture.
virt-fw-vars --input "$VARS_TEMPLATE" --output "$VARS" --set-false SecureBoot --delete PK
virt-fw-vars --input "$VARS" --print | grep -E 'SecureBoot|SetupMode' || true

dd if=/dev/zero of="$IMAGE" bs=1M count=64 status=none
mkfs.vfat "$IMAGE" >/dev/null
mmd -i "$IMAGE" ::/EFI
mmd -i "$IMAGE" ::/EFI/BOOT
mmd -i "$IMAGE" ::/EFI/ORBI
mcopy -i "$IMAGE" "$EFI" ::/EFI/BOOT/BOOTAA64.EFI
mcopy -i "$IMAGE" "$KERNEL" ::/EFI/ORBI/KERNEL.ELF

set +e
timeout 25s qemu-system-aarch64 \
  -machine virt -cpu cortex-a57 -m 1024 \
  -drive if=pflash,format=raw,unit=0,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,unit=1,file="$VARS" \
  -drive if=virtio,format=raw,file="$IMAGE" \
  -display none -monitor none -serial "file:$LOG" -no-reboot
QEMU_STATUS=$?
set -e

if ! grep -Fq "ELF validated; transfer disabled pending MMU handoff." "$LOG"; then
  echo "AArch64 UEFI firmware did not reach the expected kernel validation point (qemu status $QEMU_STATUS)." >&2
  cat "$LOG" >&2 || true
  exit 1
fi
echo "AArch64 QEMU/UEFI removable-media and kernel-validation smoke test: PASS"
