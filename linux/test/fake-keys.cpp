// Types evdev codes into KWin, from its arguments, as its fake input takes them; "29+47": the second with the first held.
#include "fake-input.h"

#include <unistd.h>

#include <cstdlib>
#include <cstring>
#include <initializer_list>

static org_kde_kwin_fake_input *input;

static void global(void *, wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
    if (std::strcmp(interface, org_kde_kwin_fake_input_interface.name) == 0 && version >= 4) {
        input = static_cast<org_kde_kwin_fake_input *>(
            wl_registry_bind(registry, name, &org_kde_kwin_fake_input_interface, 4));
    }
}

static void removed(void *, wl_registry *, uint32_t) {}

int main(int argc, char **argv) {
    auto *display = wl_display_connect(nullptr);
    if (display == nullptr) {
        return 1;
    }
    const wl_registry_listener listener{global, removed};
    wl_registry_add_listener(wl_display_get_registry(display), &listener, nullptr);
    wl_display_roundtrip(display);
    if (input == nullptr) {
        return 2;
    }
    org_kde_kwin_fake_input_authenticate(input, "tests", "typing");
    const auto turn = [&](const char *code, uint32_t down) {
        org_kde_kwin_fake_input_keyboard_key(input, static_cast<uint32_t>(std::atoi(code)), down);
        wl_display_roundtrip(display);
        usleep(30000);
    };
    for (int i = 1; i < argc; i++) {
        const char *more = std::strchr(argv[i], '+');
        turn(argv[i], 1);
        if (more != nullptr) {
            turn(more + 1, 1);
            turn(more + 1, 0);
        }
        turn(argv[i], 0);
    }
}
