/* Optional Linux QA preload. Count actual SDL presentations, not screen hashes. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <unistd.h>

void SDL_RenderPresent(void *renderer) {
    static void (*present)(void *);
    if (!present) present = dlsym(RTLD_NEXT, "SDL_RenderPresent");
    const char *fd = getenv("VSSH_QA_FRAMES_FD");
    if (fd) (void) write(atoi(fd), ".", 1);
    present(renderer);
}
