CLANG ?= clang
LLD_LINK ?= lld-link
HOST_CC ?= clang
OUT := build
.PHONY: all clean image host-test
all: $(OUT)/BOOTX64.EFI
$(OUT):
	mkdir -p $(OUT)
$(OUT)/orbi_boot.obj: src/orbi_boot.c | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -Wall -Wextra -Werror -c $< -o $@
$(OUT)/BOOTX64.EFI: $(OUT)/orbi_boot.obj
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /out:$@ $<
image: all
	python3 scripts/make_fat12_image.py $(OUT)/BOOTX64.EFI $(OUT)/orbi-uefi-x86_64.img
host-test: | $(OUT)
	$(HOST_CC) -std=c11 -O2 -Wall -Wextra -Werror src/kernel_image.c tests/test_kernel_image.c -o $(OUT)/test-kernel-image
	$(OUT)/test-kernel-image
	$(HOST_CC) -std=c11 -fshort-wchar -O2 -Wall -Wextra -Werror tests/test_uefi_handoff_native.c -o $(OUT)/test-uefi-handoff
	$(OUT)/test-uefi-handoff
clean:
	rm -rf $(OUT)
