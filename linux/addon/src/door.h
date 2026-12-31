// What the addon asks of the engine's side, a static library linked into it (door/): the messages of
// lib/engine-rs/wire, with that crate's deadline and breaker behind each call. Text is UTF-8 and ends in a zero. What a
// call returns is the door's, good until the next one. All of it is called on fcitx5's one thread.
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
    // of a clock of the program's own; 0: not told
    uint32_t time_ms;
    bool up;
    bool repeat;
} YoumoKey;

typedef struct {
    bool secret;
    bool private_;
    bool address;
    bool terminal;
    // as fcitx5 has it, empty where it has none
    const char *program;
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
    // it says what a key turned: the tray's menu may be another
    bool turned;
    // a notice and nothing else: it goes after youmo_tells_ms
    bool tells;
} YoumoShown;

typedef struct {
    // the tray's menu's
    const char *id;
    // a candidate's menu's
    uint32_t row;
    const char *label;
    bool checkable;
    bool checked;
} YoumoLine;

// `start` has the engine started and says whether it is there; called on a thread of its own, by no more than one at once,
// and maybe after youmo_close.
YoumoDoor *youmo_open(bool (*start)(void));
void youmo_close(YoumoDoor *);
// Null, here and below: no engine answered in time, and the key is the program's.
const YoumoShown *youmo_key(YoumoDoor *, uint32_t context, const YoumoKey *);
const YoumoShown *youmo_pick(YoumoDoor *, uint32_t context, uint32_t page, uint32_t index);
const YoumoShown *youmo_turn(YoumoDoor *, uint32_t context, uint32_t page, bool next);
// The menu of the candidate at `index` of `*page`, which has another number after that; none: it has none.
const YoumoLine *youmo_held(YoumoDoor *, uint32_t context, uint32_t *page, uint32_t index, size_t *count);
const YoumoShown *youmo_act(YoumoDoor *, uint32_t context, uint32_t page, uint32_t index, uint32_t row);
// The tray's menu. Null: no engine answered. `again`: asked by a clock, for which none is started.
const YoumoLine *youmo_menu(YoumoDoor *, bool again, size_t *count);
const YoumoShown *youmo_menu_pick(YoumoDoor *, uint32_t context, const char *id);
// 中, else 英, by the last answer
bool youmo_chinese(YoumoDoor *);
// The field typed in now, said again where it may have turned into another kind. True: it has, and the engine has
// nothing any more of what was composed there.
bool youmo_focus(YoumoDoor *, uint32_t context, const YoumoField *field);
// The text of the field typed in now, `cursor` in characters. Of a password's, private or terminal field: never called.
void youmo_before(YoumoDoor *, uint32_t context, const char *text, uint32_t cursor);
void youmo_left(YoumoDoor *, uint32_t context);
void youmo_reset(YoumoDoor *, uint32_t context);
uint64_t youmo_tells_ms(void);
// After a key no engine answered: what the user is to be told, for as long; null: nothing.
const char *youmo_trouble(YoumoDoor *);

#ifdef __cplusplus
}
#endif
