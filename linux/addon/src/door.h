// What the addon asks of the engine's side, a static library linked into it: the messages of lib/engine-rs/wire, with
// that crate's deadline and breaker behind each call. Text is UTF-8 and ends in a zero. What a call returns is the
// door's, good until the next one. All of it is called on fcitx5's one thread.
#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct YoumoDoor YoumoDoor;

typedef struct {
    int32_t sym;
    int32_t states;
    // X11's: evdev's and 8; 0: not told
    uint32_t code;
    int64_t time_ms;
    bool up;
    bool repeat;
} YoumoKey;

enum { YOUMO_PROGRAM = 1, YOUMO_TERMINAL = 2, YOUMO_UNKNOWN = 3 };

typedef struct {
    bool secret;
    bool private_;
    bool address;
    uint8_t program;
} YoumoField;

typedef struct {
    const char *label;
    const char *text;
    const char *comment;
} YoumoCandidate;

typedef struct {
    bool taken;
    const char *commit;
    uint32_t cursor_back;
    const char *preedit;
    // in UTF-16 units
    uint32_t preedit_cursor;
    const char *aux;
    uint32_t page;
    const YoumoCandidate *candidates;
    size_t candidate_count;
    // -1: none
    int32_t highlighted;
    bool has_previous;
    bool has_next;
    bool vertical;
} YoumoShown;

YoumoDoor *youmo_open(void);
void youmo_close(YoumoDoor *);
// Null, here and below: no engine answered in time, and the key is the program's.
const YoumoShown *youmo_key(YoumoDoor *, uint32_t context, const YoumoKey *);
const YoumoShown *youmo_pick(YoumoDoor *, uint32_t context, uint32_t page, uint32_t index);
const YoumoShown *youmo_turn(YoumoDoor *, uint32_t context, uint32_t page, bool next);
// The field typed in now, said again where it turns into another kind; field null: none.
void youmo_focus(YoumoDoor *, uint32_t context, const YoumoField *field);
void youmo_reset(YoumoDoor *, uint32_t context);

#ifdef __cplusplus
}
#endif
