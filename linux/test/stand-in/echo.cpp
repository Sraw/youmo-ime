// The other end of the stand-in's socket: 2 KB for each 64 bytes, one caller at a time.
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#include <cstring>

int main(int argc, char **argv) {
    if (argc != 2) {
        return 2;
    }
    unlink(argv[1]);
    const int listener = socket(AF_UNIX, SOCK_STREAM, 0);
    sockaddr_un at{};
    at.sun_family = AF_UNIX;
    std::strncpy(at.sun_path, argv[1], sizeof at.sun_path - 1);
    if (bind(listener, reinterpret_cast<sockaddr *>(&at), sizeof at) != 0 || listen(listener, 8) != 0) {
        return 1;
    }
    char ask[64];
    const char answer[2048] = {};
    for (;;) {
        const int caller = accept(listener, nullptr, nullptr);
        while (recv(caller, ask, sizeof ask, MSG_WAITALL) == sizeof ask &&
               send(caller, answer, sizeof answer, MSG_NOSIGNAL) == sizeof answer) {
        }
        close(caller);
    }
}
