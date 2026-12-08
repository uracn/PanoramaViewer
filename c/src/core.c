#include "core.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#define PI 3.14159265358979323846f
#define TAU 6.28318530717958647692f
#define DEFAULT_FOV (70.0f * PI / 180.0f)
#define MIN_FOV (12.0f * PI / 180.0f)
#define MAX_FOV (110.0f * PI / 180.0f)

static float clampf(float x, float lo, float hi) {
    return x < lo ? lo : (x > hi ? hi : x);
}

void view_init(View *v) {
    v->yaw = 0.0f;
    v->pitch = 0.0f;
    v->fov = DEFAULT_FOV;
    v->dragging = 0;
    v->last_x = 0;
    v->last_y = 0;
}

void view_reset(View *v) {
    v->yaw = 0.0f;
    v->pitch = 0.0f;
    v->fov = DEFAULT_FOV;
}

void view_zoom(View *v, float steps) {
    v->fov = clampf(v->fov * powf(0.9f, steps), MIN_FOV, MAX_FOV);
}

void view_drag(View *v, int x, int y) {
    const float sens = 0.0045f;
    if (v->dragging) {
        v->yaw += (float)(x - v->last_x) * sens;
        v->pitch = clampf(v->pitch + (float)(y - v->last_y) * sens, -PI / 2, PI / 2);
    }
    v->last_x = x;
    v->last_y = y;
}

void pano_init(Pano *p) {
    memset(p, 0, sizeof(*p));
    p->exposure = 1.0f;
}

void pano_free(Pano *p) {
    free(p->rgba);
    free(p->hdr);
    pano_init(p);
}

static float aces(float x) {
    if (x < 0.0f) x = 0.0f;
    return clampf((x * (2.51f * x + 0.03f)) / (x * (2.43f * x + 0.59f) + 0.14f), 0.0f, 1.0f);
}

static float srgb_encode(float x) {
    return x <= 0.0031308f ? 12.92f * x : 1.055f * powf(x, 1.0f / 2.4f) - 0.055f;
}

void pano_adjust_exposure(Pano *p, float factor) {
    int i, n;
    float e;
    if (!p->hdr) return;
    p->exposure = clampf(p->exposure * factor, 0.01f, 200.0f);
    e = p->exposure;
    n = p->w * p->h;
    for (i = 0; i < n; ++i) {
        float r = p->hdr[i * p->hdr_channels + 0];
        float g = p->hdr[i * p->hdr_channels + 1];
        float b = p->hdr[i * p->hdr_channels + 2];
        p->rgba[i * 4 + 0] = (unsigned char)(clampf(srgb_encode(aces(r * e)), 0.0f, 1.0f) * 255.0f + 0.5f);
        p->rgba[i * 4 + 1] = (unsigned char)(clampf(srgb_encode(aces(g * e)), 0.0f, 1.0f) * 255.0f + 0.5f);
        p->rgba[i * 4 + 2] = (unsigned char)(clampf(srgb_encode(aces(b * e)), 0.0f, 1.0f) * 255.0f + 0.5f);
        p->rgba[i * 4 + 3] = p->hdr_channels == 4
            ? (unsigned char)(clampf(p->hdr[i * p->hdr_channels + 3], 0.0f, 1.0f) * 255.0f + 0.5f)
            : 255;
    }
}

static float fast_atan2(float y, float x) {
    float ax = fabsf(x), ay = fabsf(y), a, s, r;
    if (ax == 0.0f && ay == 0.0f) return 0.0f;
    a = ax > ay ? ay / ax : ax / ay;
    s = a * a;
    r = (((-0.046496475f * s + 0.15931422f) * s - 0.32762276f) * s) * a + a;
    if (ay > ax) r = PI / 2 - r;
    if (x < 0.0f) r = PI - r;
    if (y < 0.0f) r = -r;
    return r;
}

static void sample_bilinear(const Pano *p, float u, float v, unsigned char out[3]) {
    int w = p->w, h = p->h;
    float fx = u * (float)w - 0.5f;
    float fy = v * (float)h - 0.5f;
    int ix = (int)floorf(fx), iy = (int)floorf(fy);
    float tx = fx - (float)ix, ty = fy - (float)iy;
    int x0 = ((ix % w) + w) % w;
    int x1 = (x0 + 1) % w;
    int y0 = iy < 0 ? 0 : (iy >= h ? h - 1 : iy);
    int y1 = y0 + 1 >= h ? h - 1 : y0 + 1;
    int c;
    for (c = 0; c < 3; ++c) {
        float top = p->rgba[(y0 * w + x0) * 4 + c] * (1.0f - tx) + p->rgba[(y0 * w + x1) * 4 + c] * tx;
        float bot = p->rgba[(y1 * w + x0) * 4 + c] * (1.0f - tx) + p->rgba[(y1 * w + x1) * 4 + c] * tx;
        out[c] = (unsigned char)(clampf(top * (1.0f - ty) + bot * ty, 0.0f, 255.0f) + 0.5f);
    }
}

void pano_render(const Pano *p, unsigned int *out, int w, int h, const View *v) {
    int x, y;
    float tan_half = tanf(v->fov * 0.5f);
    float aspect = (float)w / (float)h;
    float cp = cosf(v->pitch), sp = sinf(v->pitch);
    float cy = cosf(v->yaw), sy = sinf(v->yaw);
    unsigned char *dst = (unsigned char *)out;
    for (y = 0; y < h; ++y) {
        float ry = (1.0f - ((y + 0.5f) / (float)h) * 2.0f) * tan_half;
        float ry2 = ry * ry;
        for (x = 0; x < w; ++x) {
            float rx = (((x + 0.5f) / (float)w) * 2.0f - 1.0f) * aspect * tan_half;
            float inv = 1.0f / sqrtf(1.0f + rx * rx + ry2);
            float nx = rx * inv, ny = ry * inv, nz = -inv;
            float y1 = ny * cp - nz * sp;
            float z1 = ny * sp + nz * cp;
            float x2 = nx * cy + z1 * sy;
            float z2 = -nx * sy + z1 * cy;
            float lon = fast_atan2(x2, -z2);
            float lat = asinf(clampf(y1, -1.0f, 1.0f));
            float u = lon / TAU + 0.5f;
            float vv = 0.5f - lat / PI;
            unsigned char rgb[3];
            u -= floorf(u);
            sample_bilinear(p, u, clampf(vv, 0.0f, 0.999999f), rgb);
            int di = (y * w + x) * 4;
            dst[di + 0] = rgb[0];
            dst[di + 1] = rgb[1];
            dst[di + 2] = rgb[2];
            dst[di + 3] = 255;
        }
    }
}
