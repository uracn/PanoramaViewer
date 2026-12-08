ZIG ?= zig
WASM_AS ?= wasm-as
WASM_OPT ?= wasm-opt
UPX ?= upx

.PHONY: all wasm win pack size clean

all: wasm win pack

wasm:
	mkdir -p web
	$(WASM_AS) src/pano.wat -o web/pano.wasm
	$(WASM_OPT) -Oz --strip-debug --strip-producers -o web/pano.opt.wasm web/pano.wasm
	@if [ $$(wc -c < web/pano.opt.wasm) -le $$(wc -c < web/pano.wasm) ]; then \
		mv web/pano.opt.wasm web/pano.wasm; \
	else \
		rm web/pano.opt.wasm; \
	fi

win:
	mkdir -p build
	$(ZIG) cc -target x86_64-windows-gnu -nostdlib \
		-Wl,-e,start -Wl,--subsystem,windows \
		src/pano_win64.s -lkernel32 -luser32 -lgdi32 \
		-o build/pano-asm.exe

pack: win
	$(UPX) --best --ultra-brute -f \
		-o build/pano-asm-packed.exe build/pano-asm.exe

size:
	@echo "--- assembly build sizes ---"
	@ls -l web/pano.wasm web/shell.js web/index.html 2>/dev/null || true
	@ls -l build/pano-asm.exe build/pano-asm-packed.exe 2>/dev/null || true

clean:
	rm -rf build
	rm -f web/pano.wasm web/pano.opt.wasm
