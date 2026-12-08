#include "core.h"

#include <emscripten/emscripten.h>
#include <stdint.h>
#include <stdlib.h>

static Pano g_pano;
static View g_view;
static unsigned int *g_pixels = NULL;
static int g_pixels_cap = 0;

extern "C" EMSCRIPTEN_KEEPALIVE int pano_web_has_image(void) {
    return g_pano.rgba != NULL;
}

extern "C" EMSCRIPTEN_KEEPALIVE int pano_web_load(const unsigned char *bytes, int len) {
    pano_free(&g_pano);
    pano_init(&g_pano);
    view_init(&g_view);
    return pano_load_bytes(&g_pano, bytes, len, "");
}

extern "C" EMSCRIPTEN_KEEPALIVE void pano_web_drag(int x, int y, int down) {
    g_view.dragging = down;
    view_drag(&g_view, x, y);
}

extern "C" EMSCRIPTEN_KEEPALIVE void pano_web_zoom(float steps) {
    view_zoom(&g_view, steps);
}

extern "C" EMSCRIPTEN_KEEPALIVE void pano_web_reset(void) {
    view_reset(&g_view);
}

extern "C" EMSCRIPTEN_KEEPALIVE void pano_web_exposure(float factor) {
    pano_adjust_exposure(&g_pano, factor);
}

extern "C" EMSCRIPTEN_KEEPALIVE void pano_web_render(int w, int h) {
    int need = w * h;
    if (need > g_pixels_cap) {
        free(g_pixels);
        g_pixels = (unsigned int *)malloc((size_t)need * 4);
        g_pixels_cap = g_pixels ? need : 0;
    }
    if (!g_pixels || !g_pano.rgba) return;
    pano_render(&g_pano, g_pixels, w, h, &g_view);
    EM_ASM(
        {
            if (typeof Module._pano_present === 'function') {
                Module._pano_present($0, $1, $2);
            }
        },
        (int)(intptr_t)g_pixels, w, h
    );
}
