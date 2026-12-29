CLANG ?= clang
LLD_LINK ?= lld-link
OUT := build
.PHONY: all clean image
all: $(OUT)/BOOTX64.EFI
$(OUT):
	mkdir -p $(OUT)
$(OUT)/orbi_boot.obj: src/orbi_boot.c | $(OUT)
	$(CLANG) --target=x86_64-pc-win32-coff -ffreestanding -fshort-wchar -mno-red-zone -fno-stack-protector -Wall -Wextra -Werror -c $< -o $@
$(OUT)/BOOTX64.EFI: $(OUT)/orbi_boot.obj
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /out:$@ $<
image: all
	python3 scripts/make_fat12_image.py $(OUT)/BOOTX64.EFI $(OUT)/orbi-uefi-x86_64.img
clean:
	rm -rf $(OUT)
