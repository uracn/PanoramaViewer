#include "core.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#define STB_IMAGE_IMPLEMENTATION
#include "../third_party/stb_image.h"

#define MINIZ_IMPLEMENTATION
#include "../third_party/miniz.h"

#define TINYEXR_IMPLEMENTATION
#include "../third_party/tinyexr.h"

static float clampf(float x, float lo, float hi) {
    return x < lo ? lo : (x > hi ? hi : x);
}

static float aces(float x) {
    if (x < 0.0f) x = 0.0f;
    return clampf((x * (2.51f * x + 0.03f)) / (x * (2.43f * x + 0.59f) + 0.14f), 0.0f, 1.0f);
}

static float srgb_encode(float x) {
    return x <= 0.0031308f ? 12.92f * x : 1.055f * powf(x, 1.0f / 2.4f) - 0.055f;
}

static float estimate_exposure(const float *data, int n, int ch) {
    double sum = 0.0;
    unsigned long long count = 0;
    int i;
    for (i = 0; i < n; i += 16) {
        float l = 0.2126f * data[i * ch] + 0.7152f * data[i * ch + 1] + 0.0722f * data[i * ch + 2];
        if (isfinite(l) && l > 0.0f) {
            sum += log((double)l);
            ++count;
        }
    }
    if (!count) return 1.0f;
    return clampf(0.25f / (float)exp(sum / (double)count), 0.02f, 200.0f);
}

static void tonemap_rgba8(unsigned char *dst, const float *src, int n, int ch, float exposure) {
    int i;
    for (i = 0; i < n; ++i) {
        dst[i * 4 + 0] = (unsigned char)(clampf(srgb_encode(aces(src[i * ch + 0] * exposure)), 0.0f, 1.0f) * 255.0f + 0.5f);
        dst[i * 4 + 1] = (unsigned char)(clampf(srgb_encode(aces(src[i * ch + 1] * exposure)), 0.0f, 1.0f) * 255.0f + 0.5f);
        dst[i * 4 + 2] = (unsigned char)(clampf(srgb_encode(aces(src[i * ch + 2] * exposure)), 0.0f, 1.0f) * 255.0f + 0.5f);
        dst[i * 4 + 3] = ch == 4 ? (unsigned char)(clampf(src[i * ch + 3], 0.0f, 1.0f) * 255.0f + 0.5f) : 255;
    }
}

static int is_exr(const unsigned char *b, int len) {
    return len >= 4 && b[0] == 0x76 && b[1] == 0x2f && b[2] == 0x31 && b[3] == 0x01;
}

static int is_hdr(const unsigned char *b, int len, const char *hint) {
    if (len >= 10 && memcmp(b, "#?RADIANCE", 10) == 0) return 1;
    return hint && strstr(hint, ".hdr") != NULL;
}

int pano_load_bytes(Pano *p, const unsigned char *bytes, int len, const char *hint) {
    int w = 0, h = 0, ch = 0, n, i;
    float *float_data = NULL;
    unsigned char *ldr = NULL;

    if (len < 4) return 0;

    if (is_exr(bytes, len)) {
        const char *err = NULL;
        if (LoadEXRFromMemory(&float_data, &w, &h, bytes, (size_t)len, &err) != 0 || !float_data) {
            (void)err;
            return 0;
        }
        ch = 4;
    } else if (is_hdr(bytes, len, hint)) {
        float_data = stbi_loadf_from_memory(bytes, len, &w, &h, &ch, 3);
        if (!float_data) return 0;
        ch = 3;
    } else {
        ldr = stbi_load_from_memory(bytes, len, &w, &h, &ch, 4);
        if (!ldr) return 0;
    }

    p->w = w;
    p->h = h;
    n = w * h;
    p->rgba = (unsigned char *)malloc((size_t)n * 4);
    if (!p->rgba) {
        free(float_data);
        stbi_image_free(ldr);
        return 0;
    }

    if (float_data) {
        p->hdr_channels = ch;
        p->hdr = float_data;
        p->exposure = estimate_exposure(float_data, n, ch);
        tonemap_rgba8(p->rgba, float_data, n, ch, p->exposure);
    } else {
        if (ch == 4) {
            memcpy(p->rgba, ldr, (size_t)n * 4);
        } else {
            for (i = 0; i < n; ++i) {
                p->rgba[i * 4 + 0] = ldr[i * ch];
                p->rgba[i * 4 + 1] = ldr[i * ch + (ch > 1 ? 1 : 0)];
                p->rgba[i * 4 + 2] = ldr[i * ch + (ch > 2 ? 2 : 0)];
                p->rgba[i * 4 + 3] = 255;
            }
        }
        stbi_image_free(ldr);
    }
    return 1;
}
