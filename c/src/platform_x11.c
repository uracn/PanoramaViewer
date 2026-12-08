/* Placeholder: real X11 backend needs Xlib/XCB event + XImage blit.
   Kept as a compile-only stub so the shared core stays portable. */
#include <stdio.h>

int main(void) {
    fprintf(stderr, "X11 backend not implemented in this validation scaffold.\n");
    return 1;
}
