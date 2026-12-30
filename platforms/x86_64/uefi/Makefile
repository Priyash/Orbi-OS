CLANG ?= clang
LLD_LINK ?= lld-link
CARGO ?= cargo
HOST_CC ?= clang
OUT := build
ORBI_PRODUCTION_BOOT_QUALIFIED ?= 0
.PHONY: all clean image host-test qemu-image qemu-test platforms-kernel
all: $(OUT)/BOOTX64.EFI $(OUT)/BOOTX64-TPM-CHECK.EFI
$(OUT):
	mkdir -p $(OUT)
$(OUT)/orbi_boot.obj: src/orbi_boot.c | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -Wall -Wextra -Werror -c $< -o $@
$(OUT)/uefi_kernel_loader.obj: src/uefi_kernel_loader.c src/kernel_image.h src/kernel_manifest.h src/kernel_trust_store.h src/tpm2_nv_counter.h src/sha256.h crypto/include/orbi_ed25519.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -DORBI_PRODUCTION_BOOT_QUALIFIED=$(ORBI_PRODUCTION_BOOT_QUALIFIED) -Icrypto/include -c $< -o $@
$(OUT)/kernel_image.obj: src/kernel_image.c src/kernel_image.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/kernel_manifest.obj: src/kernel_manifest.c src/kernel_manifest.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/kernel_trust_store.obj: src/kernel_trust_store.c src/kernel_trust_store.h src/sha256.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/tpm2_crypto.obj: src/tpm2_crypto.c src/tpm2_crypto.h src/sha256.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/tpm2_nv_counter.obj: src/tpm2_nv_counter.c src/tpm2_nv_counter.h src/sha256.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/tpm2_session.obj: src/tpm2_session.c src/tpm2_session.h src/tpm2_crypto.h src/sha256.h | $(OUT)\n\t$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@\n$(OUT)/sha256.obj: src/sha256.c src/sha256.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c $< -o $@
$(OUT)/orbi_uefi_crypto.lib: | $(OUT)
	RUSTFLAGS='--cfg curve25519_dalek_backend="serial"' CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 $(CARGO) build --manifest-path ../../../core/Cargo.toml -p orbi-uefi-crypto --release --target x86_64-unknown-uefi
	@lib="$$(find ../../../core/target/x86_64-unknown-uefi/release -type f -name 'liborbi_uefi_crypto*.a' -print -quit)"; \
	if [ -z "$$lib" ]; then lib="$$(find ../../../core/target/x86_64-unknown-uefi/release -type f -name 'orbi_uefi_crypto*.lib' -print -quit)"; fi; \
	test -n "$$lib"; cp "$$lib" $@
$(OUT)/BOOTX64.EFI: $(OUT)/orbi_boot.obj $(OUT)/uefi_kernel_loader.obj $(OUT)/kernel_image.obj $(OUT)/kernel_manifest.obj $(OUT)/kernel_trust_store.obj $(OUT)/tpm2_nv_counter.obj $(OUT)/tpm2_crypto.obj $(OUT)/tpm2_session.obj $(OUT)/sha256.obj $(OUT)/orbi_uefi_crypto.lib
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /out:$@ $^
$(OUT)/uefi_kernel_loader_tpm_check.obj: src/uefi_kernel_loader.c src/kernel_image.h src/kernel_manifest.h src/kernel_trust_store.h src/tpm2_nv_counter.h src/sha256.h crypto/include/orbi_ed25519.h | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_PRODUCTION_BOOT_QUALIFIED=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -Icrypto/include -c $< -o $@
$(OUT)/BOOTX64-TPM-CHECK.EFI: $(OUT)/orbi_boot.obj $(OUT)/uefi_kernel_loader_tpm_check.obj $(OUT)/kernel_image.obj $(OUT)/kernel_manifest.obj $(OUT)/kernel_trust_store.obj $(OUT)/tpm2_nv_counter.obj $(OUT)/tpm2_crypto.obj $(OUT)/tpm2_session.obj $(OUT)/sha256.obj $(OUT)/orbi_uefi_crypto.lib
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /out:$@ $^
$(OUT)/BOOTX64-DEV.EFI: src/orbi_boot.c src/uefi_kernel_loader.c src/kernel_image.c src/kernel_image.h src/kernel_manifest.c src/kernel_manifest.h src/kernel_trust_store.c src/kernel_trust_store.h src/sha256.c src/sha256.h crypto/include/orbi_ed25519.h $(OUT)/orbi_uefi_crypto.lib | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c src/orbi_boot.c -o $(OUT)/orbi_boot_dev.obj
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -Icrypto/include -c src/uefi_kernel_loader.c -o $(OUT)/uefi_kernel_loader_dev.obj
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c src/kernel_image.c -o $(OUT)/kernel_image_dev.obj
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c src/kernel_manifest.c -o $(OUT)/kernel_manifest_dev.obj
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c src/kernel_trust_store.c -o $(OUT)/kernel_trust_store_dev.obj
	$(CLANG) --target=x86_64-pc-win32-coff -DORBI_DEV_UNSIGNED_BOOT=1 -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -fno-builtin -Wall -Wextra -Werror -c src/sha256.c -o $(OUT)/sha256_dev.obj
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /out:$@ $(OUT)/orbi_boot_dev.obj $(OUT)/uefi_kernel_loader_dev.obj $(OUT)/kernel_image_dev.obj $(OUT)/kernel_manifest_dev.obj $(OUT)/kernel_trust_store_dev.obj $(OUT)/sha256_dev.obj $(OUT)/orbi_uefi_crypto.lib
image: all platforms-kernel
	python3 scripts/make_fat12_image.py $(OUT)/BOOTX64.EFI $(OUT)/orbi-uefi-x86_64.img ../kernel/build/orbi-kernel.elf
platforms-kernel:
	$(MAKE) -C ../kernel all
qemu-image: $(OUT)/BOOTX64-DEV.EFI platforms-kernel
	python3 scripts/make_fat12_image.py $(OUT)/BOOTX64-DEV.EFI $(OUT)/orbi-uefi-x86_64.img ../kernel/build/orbi-kernel.elf
qemu-test: qemu-image
	bash scripts/qemu_boot_smoke.sh
host-test: | $(OUT)
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/kernel_image.c tests/test_kernel_image.c -o $(OUT)/test-kernel-image
	$(OUT)/test-kernel-image
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/kernel_manifest.c tests/test_kernel_manifest.c -o $(OUT)/test-kernel-manifest
	$(OUT)/test-kernel-manifest
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/sha256.c src/kernel_trust_store.c tests/test_kernel_trust_store.c -o $(OUT)/test-kernel-trust-store
	$(OUT)/test-kernel-trust-store
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/sha256.c src/tpm2_nv_counter.c tests/test_tpm2_nv_counter.c -o $(OUT)/test-tpm2-nv-counter
	$(OUT)/test-tpm2-nv-counter
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/sha256.c src/tpm2_crypto.c tests/test_tpm2_crypto.c -o $(OUT)/test-tpm2-crypto
	$(OUT)/test-tpm2-crypto
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/sha256.c src/tpm2_crypto.c src/tpm2_session.c tests/test_tpm2_session.c -o $(OUT)/test-tpm2-session
	$(OUT)/test-tpm2-session
	$(HOST_CC) -Isrc -std=c11 -O2 -Wall -Wextra -Werror src/sha256.c tests/test_sha256.c -o $(OUT)/test-sha256
	$(OUT)/test-sha256
	$(HOST_CC) -std=c11 -fshort-wchar -O2 -Wall -Wextra -Werror tests/test_uefi_handoff_native.c -o $(OUT)/test-uefi-handoff
	$(OUT)/test-uefi-handoff
clean:
	rm -rf $(OUT)
