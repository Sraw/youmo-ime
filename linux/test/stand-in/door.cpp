// The door with a toy engine behind it, for the tests: it knows three words, and writes down each call it gets. With
// YOUMO_ECHO, a socket's path, each key first goes to `youmo-echo` and back, by the deadline and the breaker the real
// one has.
#include "door.h"

#include <poll.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <string>
#include <vector>

namespace {

constexpr int CALL_MS = 150;
constexpr int REDIAL_MS = 500;

int64_t nowUs() {
    return std::chrono::duration_cast<std::chrono::microseconds>(
               std::chrono::steady_clock::now().time_since_epoch())
        .count();
}

const std::map<std::string, std::vector<const char *>> WORDS{
    {"ni", {"你", "呢", "尼"}}, {"nihao", {"你好", "你", "尼"}}, {"zhongwen", {"中文", "中"}}};

} // namespace

struct YoumoDoor {
    std::map<uint32_t, std::string> typed;
    std::map<uint32_t, uint32_t> pages;
    std::string commit, preedit;
    std::vector<YoumoCandidate> candidates;
    YoumoShown shown{};
    FILE *log = nullptr;
    const char *echo = nullptr;
    int socket = -1;
    int64_t redialAt = 0;

    void note(const std::string &line) {
        if (log != nullptr) {
            std::fprintf(log, "%s\n", line.c_str());
            std::fflush(log);
        }
    }

    bool dial() {
        socket = ::socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        sockaddr_un at{};
        at.sun_family = AF_UNIX;
        std::strncpy(at.sun_path, echo, sizeof at.sun_path - 1);
        if (connect(socket, reinterpret_cast<sockaddr *>(&at), sizeof at) == 0) {
            return true;
        }
        close(socket);
        socket = -1;
        return false;
    }

    bool answers() {
        if (echo == nullptr) {
            return true;
        }
        const auto from = nowUs();
        if (socket < 0 && (from < redialAt || !dial())) {
            return false;
        }
        char frame[64] = {};
        bool good = send(socket, frame, sizeof frame, MSG_NOSIGNAL) == sizeof frame;
        // what a page of nine candidates with a theme's colours comes to
        char reply[2048];
        for (size_t have = 0; good && have < sizeof reply;) {
            pollfd wait{socket, POLLIN, 0};
            const auto left = CALL_MS - (nowUs() - from) / 1000;
            const auto n =
                left > 0 && poll(&wait, 1, static_cast<int>(left)) > 0 ? recv(socket, reply, sizeof reply - have, 0) : 0;
            good = n > 0;
            have += good ? static_cast<size_t>(n) : 0;
        }
        note("trip " + std::to_string(nowUs() - from) + (good ? " us" : " us lost"));
        if (!good) {
            close(socket);
            socket = -1;
            redialAt = nowUs() + REDIAL_MS * 1000;
        }
        return good;
    }

    const YoumoShown *show(uint32_t context, bool taken) {
        const auto &letters = typed[context];
        preedit = letters;
        if (letters.size() > 2 && letters.rfind("ni", 0) == 0) {
            preedit.insert(2, " ");
        }
        candidates.clear();
        const auto found = WORDS.find(letters);
        if (found != WORDS.end()) {
            static const char *const LABELS[] = {"1", "2", "3"};
            for (const auto *word : found->second) {
                candidates.push_back({LABELS[candidates.size()], word, candidates.empty() ? "nǐ" : ""});
            }
        }
        shown = {};
        shown.taken = taken;
        shown.commit = commit.c_str();
        shown.preedit = preedit.c_str();
        shown.preedit_cursor = static_cast<uint32_t>(preedit.size());
        if (letters == "lv") {
            shown.preedit = "𠮷好lv";
            shown.preedit_cursor = 4;
        }
        shown.aux = "";
        shown.page = candidates.empty() ? 0 : ++pages[context];
        shown.candidates = candidates.data();
        shown.candidate_count = candidates.size();
        shown.highlighted = candidates.empty() ? -1 : 0;
        shown.has_next = !candidates.empty();
        return &shown;
    }

    void take(uint32_t context, size_t index) {
        auto &letters = typed[context];
        const auto found = WORDS.find(letters);
        commit = found != WORDS.end() && index < found->second.size() ? found->second[index] : letters;
        letters.clear();
    }
};

YoumoDoor *youmo_open(void) {
    auto *door = new YoumoDoor;
    if (const auto *path = std::getenv("YOUMO_CALLS")) {
        door->log = std::fopen(path, "a");
    }
    door->echo = std::getenv("YOUMO_ECHO");
    door->note("open");
    return door;
}

void youmo_close(YoumoDoor *door) {
    door->note("close");
    if (door->log != nullptr) {
        std::fclose(door->log);
    }
    delete door;
}

const YoumoShown *youmo_key(YoumoDoor *door, uint32_t context, const YoumoKey *key) {
    char line[160];
    std::snprintf(line, sizeof line, "key %u %s sym=%x states=%x code=%u%s", context, key->up ? "up" : "down", key->sym,
                  key->states, key->code, key->repeat ? " repeat" : "");
    door->note(line);
    door->commit.clear();
    auto &letters = door->typed[context];
    if (!door->answers()) {
        letters.clear();
        return nullptr;
    }
    // Ctrl, Alt and Super
    if (key->up || (key->states & 0x4c) != 0) {
        return door->show(context, false);
    }
    if (key->sym >= 'a' && key->sym <= 'z') {
        letters.push_back(static_cast<char>(key->sym));
        return door->show(context, true);
    }
    if (key->sym == '(' && letters.empty()) {
        door->commit = "（）";
        door->show(context, true);
        door->shown.cursor_back = 1;
        return &door->shown;
    }
    if (letters.empty()) {
        return door->show(context, false);
    }
    if (key->sym == ' ') {
        door->take(context, 0);
    } else if (key->sym >= '1' && key->sym <= '3') {
        door->take(context, static_cast<size_t>(key->sym - '1'));
    } else if (key->sym == 0xff08) {
        letters.pop_back();
    } else if (key->sym == 0xff1b) {
        letters.clear();
    } else {
        return door->show(context, false);
    }
    return door->show(context, true);
}

const YoumoShown *youmo_pick(YoumoDoor *door, uint32_t context, uint32_t page, uint32_t index) {
    door->note("pick " + std::to_string(context) + " " + std::to_string(index));
    door->commit.clear();
    if (page == door->pages[context]) {
        door->take(context, index);
    }
    return door->show(context, true);
}

const YoumoShown *youmo_turn(YoumoDoor *door, uint32_t context, uint32_t, bool next) {
    door->note("turn " + std::to_string(context) + (next ? " next" : " previous"));
    door->commit.clear();
    return door->show(context, true);
}

void youmo_focus(YoumoDoor *door, uint32_t context, const YoumoField *field) {
    auto line = "focus " + std::to_string(context);
    if (field == nullptr) {
        door->typed[context].clear();
        door->note(line + " none");
        return;
    }
    static const char *const PROGRAMS[] = {"", " program", " terminal", " unknown"};
    door->note(line + PROGRAMS[field->program] + (field->secret ? " secret" : "") + (field->private_ ? " private" : "") +
               (field->address ? " address" : ""));
}

void youmo_reset(YoumoDoor *door, uint32_t context) {
    door->typed[context].clear();
    door->note("reset " + std::to_string(context));
}
