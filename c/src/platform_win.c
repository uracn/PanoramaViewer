#include "core.h"

#include <windows.h>
#include <commdlg.h>
#include <urlmon.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static Pano g_pano;
static View g_view;
static HDC g_memdc = NULL;
static HBITMAP g_dib = NULL;
static unsigned int *g_bits = NULL;
static int g_w = 1, g_h = 1;
static int g_fullscreen = 0;
static RECT g_saved_rect;

static void resize_dib(HWND hwnd, int w, int h) {
    BITMAPINFO bi;
    HDC dc = GetDC(hwnd);
    if (g_dib) {
        SelectObject(g_memdc, (HGDIOBJ)g_dib);
        DeleteObject(g_dib);
        g_dib = NULL;
        g_bits = NULL;
    }
    memset(&bi, 0, sizeof(bi));
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    g_dib = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, (void **)&g_bits, NULL, 0);
    if (!g_memdc) g_memdc = CreateCompatibleDC(dc);
    SelectObject(g_memdc, g_dib);
    ReleaseDC(hwnd, dc);
    g_w = w;
    g_h = h;
}

static void rgba_to_bgra(unsigned int *bits, int count) {
    unsigned char *b = (unsigned char *)bits;
    int i;
    for (i = 0; i < count; ++i) {
        unsigned char t = b[i * 4];
        b[i * 4] = b[i * 4 + 2];
        b[i * 4 + 2] = t;
    }
}

static void redraw(HWND hwnd) {
    PAINTSTRUCT ps;
    HDC dc = BeginPaint(hwnd, &ps);
    if (g_pano.rgba && g_bits) {
        pano_render(&g_pano, g_bits, g_w, g_h, &g_view);
        rgba_to_bgra(g_bits, g_w * g_h);
        BitBlt(dc, 0, 0, g_w, g_h, g_memdc, 0, 0, SRCCOPY);
    }
    EndPaint(hwnd, &ps);
}

static int load_file(const wchar_t *src) {
    FILE *f = NULL;
    unsigned char *bytes = NULL;
    long len;
    char narrow[1024];
    int ok = 0;

    if (wcsncmp(src, L"http://", 7) == 0 || wcsncmp(src, L"https://", 8) == 0) {
        wchar_t tmp[MAX_PATH];
        swprintf(tmp, MAX_PATH, L"pano-%lu.tmp", GetCurrentProcessId());
        if (URLDownloadToFileW(NULL, src, tmp, 0, NULL) != S_OK) return 0;
        f = _wfopen(tmp, L"rb");
        _wremove(tmp);
    } else {
        f = _wfopen(src, L"rb");
    }
    if (!f) return 0;
    fseek(f, 0, SEEK_END);
    len = ftell(f);
    fseek(f, 0, SEEK_SET);
    bytes = (unsigned char *)malloc((size_t)len ? (size_t)len : 1);
    if (bytes && fread(bytes, 1, (size_t)len, f) == (size_t)len) {
        WideCharToMultiByte(CP_UTF8, 0, src, -1, narrow, sizeof(narrow), NULL, NULL);
        pano_free(&g_pano);
        pano_init(&g_pano);
        view_init(&g_view);
        ok = pano_load_bytes(&g_pano, bytes, (int)len, narrow);
    }
    free(bytes);
    fclose(f);
    return ok;
}

static void choose_file(HWND hwnd) {
    wchar_t file[MAX_PATH] = {0};
    OPENFILENAMEW ofn;
    memset(&ofn, 0, sizeof(ofn));
    ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = L"All\0*.*\0Panorama\0*.jpg;*.jpeg;*.png;*.hdr;*.exr\0\0";
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file;
    ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    if (GetOpenFileNameW(&ofn)) {
        if (!load_file(file)) MessageBoxW(hwnd, L"解码失败", L"Panorama Viewer", MB_ICONERROR);
    }
}

static void toggle_fullscreen(HWND hwnd) {
    if (!g_fullscreen) {
        GetWindowRect(hwnd, &g_saved_rect);
        SetWindowLongPtr(hwnd, GWL_STYLE, WS_POPUP | WS_VISIBLE);
        SetWindowPos(hwnd, HWND_TOP, 0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), SWP_FRAMECHANGED);
        g_fullscreen = 1;
    } else {
        SetWindowLongPtr(hwnd, GWL_STYLE, WS_OVERLAPPEDWINDOW | WS_VISIBLE);
        SetWindowPos(hwnd, HWND_TOP, g_saved_rect.left, g_saved_rect.top,
                     g_saved_rect.right - g_saved_rect.left, g_saved_rect.bottom - g_saved_rect.top,
                     SWP_FRAMECHANGED);
        g_fullscreen = 0;
    }
}

static LRESULT CALLBACK wndproc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
    case WM_CREATE:
        resize_dib(hwnd, 1024, 640);
        return 0;
    case WM_SIZE:
        resize_dib(hwnd, LOWORD(lp), HIWORD(lp));
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;
    case WM_PAINT:
        redraw(hwnd);
        return 0;
    case WM_LBUTTONDOWN:
        g_view.dragging = 1;
        g_view.last_x = LOWORD(lp);
        g_view.last_y = HIWORD(lp);
        return 0;
    case WM_LBUTTONUP:
        g_view.dragging = 0;
        return 0;
    case WM_MOUSEMOVE:
        if (g_view.dragging) {
            view_drag(&g_view, LOWORD(lp), HIWORD(lp));
            InvalidateRect(hwnd, NULL, FALSE);
        }
        return 0;
    case WM_MOUSEWHEEL:
        view_zoom(&g_view, GET_WHEEL_DELTA_WPARAM(wp) / 120.0f);
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;
    case WM_KEYDOWN:
        if (wp == VK_ESCAPE) PostQuitMessage(0);
        else if (wp == 'F') toggle_fullscreen(hwnd);
        else if (wp == 'R') view_reset(&g_view);
        else if (wp == VK_ADD) view_zoom(&g_view, 1);
        else if (wp == VK_SUBTRACT) view_zoom(&g_view, -1);
        else if (wp == VK_OEM_4) pano_adjust_exposure(&g_pano, 1 / 1.25f);
        else if (wp == VK_OEM_6) pano_adjust_exposure(&g_pano, 1.25f);
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;
    case WM_DESTROY:
        PostQuitMessage(0);
        return 0;
    default:
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
}

int WINAPI WinMain(HINSTANCE inst, HINSTANCE prev, LPSTR cmd, int show) {
    WNDCLASSW wc;
    HWND hwnd;
    MSG msg;
    (void)prev; (void)cmd;

    memset(&wc, 0, sizeof(wc));
    wc.lpfnWndProc = wndproc;
    wc.hInstance = inst;
    wc.lpszClassName = L"PanoAlt";
    RegisterClassW(&wc);

    hwnd = CreateWindowExW(0, L"PanoAlt", L"Panorama Viewer - C validation", WS_OVERLAPPEDWINDOW,
                           CW_USEDEFAULT, CW_USEDEFAULT, 1024, 640, NULL, NULL, inst, NULL);
    ShowWindow(hwnd, show);
    choose_file(hwnd);
    InvalidateRect(hwnd, NULL, FALSE);

    while (GetMessageW(&msg, NULL, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return 0;
}
