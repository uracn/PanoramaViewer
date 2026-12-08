#ifndef PANO_CORE_H
#define PANO_CORE_H

typedef struct {
    int w, h;
    unsigned char *rgba;   /* 4 bytes per pixel */
    float *hdr;            /* 3 or 4 floats per pixel, HDR/EXR only */
    int hdr_channels;
    float exposure;
} Pano;

typedef struct {
    float yaw, pitch, fov;
    int dragging;
    int last_x, last_y;
} View;

void view_init(View *v);
void view_reset(View *v);
void view_zoom(View *v, float steps);
void view_drag(View *v, int x, int y);

void pano_init(Pano *p);
void pano_free(Pano *p);
int pano_load_bytes(Pano *p, const unsigned char *bytes, int len, const char *hint);
void pano_adjust_exposure(Pano *p, float factor);
void pano_render(const Pano *p, unsigned int *out, int w, int h, const View *v);

#endif
