.intel_syntax noprefix
.section .rdata
className:      .asciz "PanoAsm64"
windowTitle:    .asciz "Panorama ASM Reference"
rawFallback:    .asciz "panorama.raw"

.section .data
bmi:
    .long 40          # biSize
    .long 0           # biWidth
    .long 0           # biHeight (negative for top-down)
    .short 1          # biPlanes
    .short 32         # biBitCount
    .long 0           # biCompression BI_RGB
    .long 0           # biSizeImage
    .long 0, 0        # x/y ppm
    .long 0, 0        # clr used/important

.section .bss
hInstance:  .quad 0
hwndMain:   .quad 0
hdcMem:     .quad 0
hbm:        .quad 0
bits:       .quad 0
srcBits:    .quad 0
srcW:       .long 256
srcH:       .long 128
outW:       .long 1
outH:       .long 1
yawPx:      .long 0
pitchPx:    .long 0
fullscreen: .long 0
rect:       .skip 16
msg:        .skip 80
ps:         .skip 80
wc:         .skip 80
cmdline:    .quad 0

.extern GetModuleHandleA
.extern RegisterClassA
.extern LoadCursorA
.extern CreateWindowExA
.extern ShowWindow
.extern UpdateWindow
.extern GetMessageA
.extern TranslateMessage
.extern DispatchMessageA
.extern ExitProcess
.extern BeginPaint
.extern EndPaint
.extern GetClientRect
.extern CreateCompatibleDC
.extern CreateDIBSection
.extern SelectObject
.extern BitBlt
.extern DeleteDC
.extern DeleteObject
.extern GetWindowRect
.extern SetWindowLongA
.extern SetWindowPos
.extern GetProcessHeap
.extern HeapAlloc
.extern CreateFileA
.extern GetFileSize
.extern ReadFile
.extern CloseHandle
.extern GetCommandLineA

.text
.global start
    jmp start                    # PE entry lands at .text start

# ---------------------------------------------------------------------------
# procedural source: 256x128 RGBA gradient/checker
# ---------------------------------------------------------------------------
make_source:
    sub rsp, 40
    mov rcx, 256 * 128 * 4
    call GetProcessHeap
    mov rcx, rax
    mov rdx, 0
    mov r8, 256 * 128 * 4
    add rsp, 40
    sub rsp, 40
    call HeapAlloc
    add rsp, 40
    mov [rip + srcBits], rax
    mov r10, rax
    xor r11, r11
make_src_loop:
    cmp r11, 256 * 128
    jae make_src_done
    mov eax, r11d
    xor edx, edx
    mov ecx, 256
    div ecx                      # eax = y, edx = x
    mov r8d, edx                 # x
    mov r9d, eax                 # y
    and r8d, 31
    and r9d, 31
    xor r8d, r9d
    and r8d, 16
    mov r9d, edx
    shl r9d, 1                   # x*2
    mov [r10], r9b               # R
    mov eax, r11d
    xor edx, edx
    mov ecx, 256
    div ecx
    mov [r10 + 1], dl            # G = y
    mov [r10 + 2], r8b           # B checker
    mov BYTE PTR [r10 + 3], 255
    add r10, 4
    add r11, 1
    jmp make_src_loop
make_src_done:
    ret

# ---------------------------------------------------------------------------
# optional raw file load: first arg must be 256x128 RGBA (131072 bytes)
# ---------------------------------------------------------------------------
try_load_raw:
    sub rsp, 40
    call GetCommandLineA
    add rsp, 40
    mov [rip + cmdline], rax
    mov rsi, rax
    cmp BYTE PTR [rsi], 34
    jne skip_quote
    add rsi, 1
find_quote:
    cmp BYTE PTR [rsi], 0
    je no_arg
    cmp BYTE PTR [rsi], 34
    je quote_done
    add rsi, 1
    jmp find_quote
quote_done:
    add rsi, 1
    jmp skip_spaces
skip_quote:
    cmp BYTE PTR [rsi], 0
    je no_arg
    cmp BYTE PTR [rsi], 32
    jae skip_spaces
    add rsi, 1
    jmp skip_quote
skip_spaces:
    cmp BYTE PTR [rsi], 32
    jne have_arg
    add rsi, 1
    jmp skip_spaces
have_arg:
    cmp BYTE PTR [rsi], 34
    jne open_raw
    add rsi, 1
open_raw:
    sub rsp, 40
    mov rcx, rsi
    mov rdx, 0x80000000          # GENERIC_READ
    mov r8, 1                    # FILE_SHARE_READ
    xor r9, r9
    mov QWORD PTR [rsp + 32], 3  # OPEN_EXISTING
    mov QWORD PTR [rsp + 40], 0x80
    mov QWORD PTR [rsp + 48], 0
    call CreateFileA
    add rsp, 40
    cmp rax, -1
    je no_arg
    mov rbx, rax
    sub rsp, 40
    mov rcx, rbx
    xor rdx, rdx
    call GetFileSize
    add rsp, 40
    cmp eax, 256 * 128 * 4
    jne close_raw
    mov r12, rax
    mov rax, [rip + srcBits]
    sub rsp, 40
    mov rcx, rbx
    mov rdx, rax
    mov r8, r12
    mov r9, 0
    mov QWORD PTR [rsp + 32], 0
    call ReadFile
    add rsp, 40
close_raw:
    sub rsp, 40
    mov rcx, rbx
    call CloseHandle
    add rsp, 40
no_arg:
    ret

# ---------------------------------------------------------------------------
# render: simple equirectangular pan/tilt sample (no trig, size reference)
# ---------------------------------------------------------------------------
render_frame:
    mov r10, [rip + bits]
    test r10, r10
    je render_done
    mov r11, [rip + srcBits]
    test r11, r11
    je render_done
    xor r12d, r12d               # y
render_y:
    cmp r12d, [rip + outH]
    jae render_done
    xor r13d, r13d               # x
render_x:
    cmp r13d, [rip + outW]
    jae render_next_y
    mov eax, r13d
    add eax, [rip + yawPx]
    xor edx, edx
    mov ecx, [rip + srcW]
    div ecx
    mov r14d, edx                # sx
    mov eax, r12d
    add eax, [rip + pitchPx]
    mov ecx, [rip + srcH]
    cmp eax, 0
    jg pitch_ok1
    xor eax, eax
pitch_ok1:
    cmp eax, ecx
    jl pitch_ok2
    lea eax, [ecx - 1]
pitch_ok2:
    mov r15d, eax                # sy
    imul r14d, r14d, 4
    imul r15d, r15d, [rip + srcW]
    add r15d, r14d
    mov eax, r12d
    imul eax, [rip + outW]
    add eax, r13d
    mov r14d, eax
    mov eax, [r11 + r15]
    mov [r10 + r14*4], eax
    add r13d, 1
    jmp render_x
render_next_y:
    add r12d, 1
    jmp render_y
render_done:
    ret

# ---------------------------------------------------------------------------
# window procedure
# ---------------------------------------------------------------------------
WndProc:
    sub rsp, 40                  # one shadow frame for the whole handler
    cmp edx, 2
    je wm_destroy
    cmp edx, 5
    je wm_size
    cmp edx, 15
    je wm_paint
    cmp edx, 0x200
    je wm_mousemove
    cmp edx, 0x201
    je wm_lbuttondown
    cmp edx, 0x100
    je wm_keydown
    jmp wm_default

wm_destroy:
    mov rcx, [rip + hbm]
    test rcx, rcx
    je destroy_no_dc
    mov rcx, [rip + hbm]
    call DeleteObject
    mov rcx, [rip + hdcMem]
    call DeleteDC
destroy_no_dc:
    xor rcx, rcx
    call PostQuitMessage
    xor rax, rax
    add rsp, 40
    ret

wm_size:
    mov eax, r9d
    and eax, 0xFFFF
    mov [rip + outW], eax
    mov eax, r9d
    shr eax, 16
    and eax, 0xFFFF
    mov [rip + outH], eax
    test eax, eax
    je size_done
    mov ecx, [rip + outW]
    test ecx, ecx
    je size_done
    mov rcx, [rip + hwndMain]
    call GetDC
    mov [rip + hdcMem], rax
    mov DWORD PTR [rip + bmi + 4], ecx
    neg eax
    mov DWORD PTR [rip + bmi + 8], eax
    mov rcx, [rip + hdcMem]
    lea rdx, [rip + bmi]
    xor r8, r8
    lea r9, [rip + bits]
    mov QWORD PTR [rsp + 32], 0
    mov QWORD PTR [rsp + 40], 0
    call CreateDIBSection
    mov [rip + hbm], rax
    mov rcx, [rip + hdcMem]
    mov rdx, [rip + hbm]
    call SelectObject
    mov rcx, [rip + hwndMain]
    xor rdx, rdx
    call InvalidateRect
size_done:
    xor rax, rax
    add rsp, 40
    ret

wm_paint:
    mov rcx, [rip + hwndMain]
    lea rdx, [rip + ps]
    call BeginPaint
    mov [rip + ps], rax
    call render_frame
    mov rcx, [rip + ps]
    xor rdx, rdx
    xor r8, r8
    mov r9d, [rip + outW]
    mov eax, [rip + outH]
    mov [rsp + 32], rax
    mov rax, [rip + hdcMem]
    mov [rsp + 40], rax
    mov QWORD PTR [rsp + 48], 0
    mov QWORD PTR [rsp + 56], 0
    mov QWORD PTR [rsp + 64], 0x00CC0020
    call BitBlt
    mov rcx, [rip + hwndMain]
    lea rdx, [rip + ps]
    call EndPaint
    xor rax, rax
    add rsp, 40
    ret

wm_lbuttondown:
    mov eax, r9d
    and eax, 0xFFFF
    mov [rip + yawPx], eax
    mov eax, r9d
    shr eax, 16
    and eax, 0xFFFF
    mov [rip + pitchPx], eax
    xor rax, rax
    add rsp, 40
    ret

wm_mousemove:
    test r8, 1
    je move_done
    mov eax, r9d
    and eax, 0xFFFF
    sub eax, [rip + yawPx]
    add [rip + yawPx], eax
    mov eax, r9d
    shr eax, 16
    and eax, 0xFFFF
    sub eax, [rip + pitchPx]
    add [rip + pitchPx], eax
    mov rcx, [rip + hwndMain]
    xor rdx, rdx
    call InvalidateRect
move_done:
    xor rax, rax
    add rsp, 40
    ret

wm_keydown:
    cmp r8, 0x1B
    je wm_destroy
    cmp r8, 0x46
    je toggle_fs
    cmp r8, 0x52
    je reset_view
    jmp wm_default
reset_view:
    mov DWORD PTR [rip + yawPx], 0
    mov DWORD PTR [rip + pitchPx], 0
    jmp invalidate
toggle_fs:
    cmp DWORD PTR [rip + fullscreen], 0
    jne leave_fs
    mov rcx, [rip + hwndMain]
    call GetWindowRect
    mov rcx, [rip + hwndMain]
    mov rdx, -16
    mov r8, 0x80000000
    call SetWindowLongA
    xor rcx, rcx
    xor rdx, rdx
    call GetSystemMetrics
    mov r10d, eax
    xor rcx, rcx
    mov rdx, 1
    call GetSystemMetrics
    mov r11d, eax
    mov rcx, [rip + hwndMain]
    xor rdx, rdx
    xor r8, r8
    xor r9, r9
    mov QWORD PTR [rsp + 32], 0
    mov QWORD PTR [rsp + 40], 0
    mov [rsp + 48], r10d
    mov [rsp + 56], r11d
    mov QWORD PTR [rsp + 64], 0x20
    mov DWORD PTR [rip + fullscreen], 1
    call SetWindowPos
    jmp invalidate
leave_fs:
    mov DWORD PTR [rip + fullscreen], 0
    mov eax, [rip + rect + 8]
    sub eax, [rip + rect]
    mov r10d, eax
    mov eax, [rip + rect + 12]
    sub eax, [rip + rect + 4]
    mov r11d, eax
    mov rcx, [rip + hwndMain]
    mov rdx, -16
    mov r8, 0x00CF0000
    call SetWindowLongA
    mov rcx, [rip + hwndMain]
    mov rdx, 0
    mov r8d, [rip + rect]
    mov r9d, [rip + rect + 4]
    mov [rsp + 32], r10d
    mov [rsp + 40], r11d
    mov QWORD PTR [rsp + 48], 0x20
    call SetWindowPos
invalidate:
    mov rcx, [rip + hwndMain]
    xor rdx, rdx
    call InvalidateRect
    xor rax, rax
    add rsp, 40
    ret

wm_default:
    mov rcx, [rsp + 40]
    mov rdx, [rsp + 48]
    mov r8, [rsp + 56]
    mov r9, [rsp + 64]
    call DefWindowProcA
    add rsp, 40
    ret

.extern DefWindowProcA
.extern InvalidateRect
.extern GetDC
.extern PostQuitMessage
.extern GetSystemMetrics

# ---------------------------------------------------------------------------
# entry point
# ---------------------------------------------------------------------------
start:
    sub rsp, 40
    xor rcx, rcx
    call GetModuleHandleA
    add rsp, 40
    mov [rip + hInstance], rax

    sub rsp, 40
    call make_source
    add rsp, 40

    lea rdi, [rip + wc]
    xor eax, eax
    mov ecx, 80
    rep stosb
    lea rax, [WndProc]
    mov [rip + wc + 8], rax
    mov rax, [rip + hInstance]
    mov [rip + wc + 24], rax
    sub rsp, 40
    xor rcx, rcx
    mov rdx, 32512
    call LoadCursorA
    add rsp, 40
    mov [rip + wc + 40], rax
    mov QWORD PTR [rip + wc + 48], 6
    lea rax, [rip + className]
    mov [rip + wc + 64], rax
    sub rsp, 40
    lea rcx, [rip + wc]
    call RegisterClassA
    add rsp, 40

    sub rsp, 40
    xor rcx, rcx
    lea rdx, [rip + className]
    lea r8, [rip + windowTitle]
    mov r9, 0x00CF0000
    mov QWORD PTR [rsp + 32], 100
    mov QWORD PTR [rsp + 40], 100
    mov QWORD PTR [rsp + 48], 1024
    mov QWORD PTR [rsp + 56], 640
    xor rax, rax
    mov [rsp + 64], rax
    mov [rsp + 72], rax
    mov rax, [rip + hInstance]
    mov [rsp + 80], rax
    xor rax, rax
    mov [rsp + 88], rax
    call CreateWindowExA
    add rsp, 40
    mov [rip + hwndMain], rax

    sub rsp, 40
    mov rcx, rax
    mov rdx, 5
    call ShowWindow
    add rsp, 40
    sub rsp, 40
    mov rcx, [rip + hwndMain]
    call UpdateWindow
    add rsp, 40

msg_loop:
    sub rsp, 40
    lea rcx, [rip + msg]
    xor rdx, rdx
    xor r8, r8
    xor r9, r9
    call GetMessageA
    add rsp, 40
    cmp rax, 0
    jle exit_app
    sub rsp, 40
    lea rcx, [rip + msg]
    call TranslateMessage
    add rsp, 40
    sub rsp, 40
    lea rcx, [rip + msg]
    call DispatchMessageA
    add rsp, 40
    jmp msg_loop

exit_app:
    sub rsp, 40
    xor rcx, rcx
    call ExitProcess
    add rsp, 40
    ret
