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

for tool in qemu-system-aarch64 mkfs.vfat mmd mcopy timeout sbsign openssl; do
  command -v "$tool" >/dev/null 2>&1 || { echo "missing required tool: $tool" >&2; exit 2; }
done
[[ -s "$KERNEL" && -s "$EFI" ]] || { echo "AArch64 kernel or EFI loader artifact missing" >&2; exit 2; }

CODE="/usr/share/AAVMF/AAVMF_CODE.snakeoil.fd"
VARS_TEMPLATE="/usr/share/AAVMF/AAVMF_VARS.snakeoil.fd"
SIGN_KEY="/usr/share/qemu-efi-aarch64/PkKek-1-snakeoil.key"
SIGN_CERT="/usr/share/qemu-efi-aarch64/PkKek-1-snakeoil.pem"
for required in "$CODE" "$VARS_TEMPLATE" "$SIGN_KEY" "$SIGN_CERT"; do
  [[ -s "$required" ]] || { echo "AAVMF Secure Boot test fixture missing: $required" >&2; exit 2; }
done
VARS="$WORK/uefi-vars.fd"
EFI_SIGNED="$WORK/BOOTAA64-SIGNED.EFI"
SIGN_KEY_CLEAR="$WORK/snakeoil-unencrypted.key"
cp "$VARS_TEMPLATE" "$VARS"
# Test-only package snakeoil key: decrypt it only in the ephemeral runner, then
# sign only the CI EFI application. It is never a production key.
openssl pkey -in "$SIGN_KEY" -passin pass:snakeoil -out "$SIGN_KEY_CLEAR"
sbsign --key "$SIGN_KEY_CLEAR" --cert "$SIGN_CERT" \
  --output "$EFI_SIGNED" "$EFI"

dd if=/dev/zero of="$IMAGE" bs=1M count=64 status=none
mkfs.vfat "$IMAGE" >/dev/null
mmd -i "$IMAGE" ::/EFI
mmd -i "$IMAGE" ::/EFI/BOOT
mmd -i "$IMAGE" ::/EFI/ORBI
mcopy -i "$IMAGE" "$EFI_SIGNED" ::/EFI/BOOT/BOOTAA64.EFI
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
