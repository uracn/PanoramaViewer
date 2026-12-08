CC ?= cc
CXX ?= c++
EMCC ?= emcc
EMPP ?= em++
WINCC ?= x86_64-w64-mingw32-gcc
ZIG ?= zig
UPX ?= upx
WASM_OPT ?= wasm-opt

CORE_SRC = src/core.c src/decode_image.c
MINIZ_SRC = third_party/miniz.c third_party/miniz_tdef.c third_party/miniz_tinfl.c
WEB_SRC = src/platform_web.c
WIN_SRC = src/platform_win.c
INCLUDES = -I. -Ithird_party

.PHONY: all win win-zig pack-win web web-opt size clean

all: win web

win:
	mkdir -p build
	$(WINCC) -Os -ffunction-sections -fdata-sections $(INCLUDES) \
		-x c++ $(CORE_SRC) $(MINIZ_SRC) $(WIN_SRC) \
		-Wl,--gc-sections -lcomdlg32 -lurlmon -luser32 -lgdi32 \
		-o build/panorama-viewer.exe

win-zig:
	mkdir -p build
	$(ZIG) c++ -target x86_64-windows-gnu -Os -ffunction-sections -fdata-sections \
		$(INCLUDES) -x c++ $(CORE_SRC) $(MINIZ_SRC) $(WIN_SRC) \
		-Wl,--gc-sections -lcomdlg32 -lurlmon -luser32 -lgdi32 \
		-o build/panorama-viewer.exe

pack-win: win-zig
	$(UPX) --best --ultra-brute -f \
		-o build/panorama-viewer-packed.exe build/panorama-viewer.exe

web:
	mkdir -p web
	$(EMPP) -flto -Oz -ffunction-sections -fdata-sections $(INCLUDES) -x c++ \
		$(CORE_SRC) $(MINIZ_SRC) $(WEB_SRC) \
		-s ALLOW_MEMORY_GROWTH=1 -s ENVIRONMENT=web \
		-s EXPORTED_FUNCTIONS='["_malloc","_free","_pano_web_has_image","_pano_web_load","_pano_web_drag","_pano_web_zoom","_pano_web_reset","_pano_web_exposure","_pano_web_render"]' \
		-o web/panorama.js

web-opt: web
	$(WASM_OPT) -Oz --strip-debug --strip-producers \
		--enable-bulk-memory --enable-mutable-globals --enable-sign-ext \
		--enable-nontrapping-float-to-int \
		-o web/panorama.opt.wasm web/panorama.wasm
	@if [ $$(wc -c < web/panorama.opt.wasm) -lt $$(wc -c < web/panorama.wasm) ]; then \
		mv web/panorama.opt.wasm web/panorama.wasm; \
	else \
		rm web/panorama.opt.wasm; \
	fi
	@if command -v npx >/dev/null 2>&1; then \
		npx --yes esbuild web/panorama.js --minify --target=es2020 --outfile=web/panorama.min.js >/dev/null 2>&1 && \
		mv web/panorama.min.js web/panorama.js || rm -f web/panorama.min.js; \
	fi

size:
	@echo "--- disk sizes ---"
	@ls -l build/panorama-viewer.exe 2>/dev/null || true
	@ls -l build/panorama-viewer-packed.exe 2>/dev/null || true
	@ls -l web/panorama.wasm web/panorama.js 2>/dev/null || true

clean:
	rm -rf build
	rm -f web/panorama.js web/panorama.wasm web/panorama.min.js web/panorama.opt.wasm
