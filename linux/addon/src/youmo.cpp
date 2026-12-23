#include "door.h"

#include <fcitx-utils/key.h>
#include <fcitx-utils/utf8.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/globalconfig.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/userinterface.h>

#include <memory>
#include <string>
#include <vector>

using namespace fcitx;

namespace {

struct Context : InputContextProperty {
    explicit Context(uint32_t id) : id(id) {}
    const uint32_t id;
};

class Youmo;

struct Word : CandidateWord {
    Word(Youmo *youmo, uint32_t page, uint32_t index, const YoumoCandidate &candidate);
    void select(InputContext *ic) const override;
    Youmo *const youmo;
    const uint32_t page, index;
};

// One page as the engine has it: fcitx5's own list would page and number by itself.
class Page : public CandidateList, public PageableCandidateList {
public:
    Page(Youmo *youmo, InputContext *ic, const YoumoShown &shown);
    const Text &label(int i) const override { return labels_.at(i); }
    const CandidateWord &candidate(int i) const override { return *words_.at(i); }
    int size() const override { return static_cast<int>(words_.size()); }
    int cursorIndex() const override { return highlighted_; }
    CandidateLayoutHint layoutHint() const override {
        return vertical_ ? CandidateLayoutHint::Vertical : CandidateLayoutHint::Horizontal;
    }
    bool hasPrev() const override { return previous_; }
    bool hasNext() const override { return next_; }
    void prev() override { turn(false); }
    void next() override { turn(true); }
    bool usedNextBefore() const override { return true; }

private:
    void turn(bool next);
    Youmo *const youmo_;
    InputContext *const ic_;
    const uint32_t page_;
    const int highlighted_;
    const bool previous_, next_, vertical_;
    std::vector<Text> labels_;
    std::vector<std::unique_ptr<Word>> words_;
};

size_t bytesOfUtf16(const std::string &text, uint32_t units) {
    size_t at = 0;
    while (at < text.size() && units > 0) {
        const auto lead = static_cast<unsigned char>(text[at]);
        units -= std::min(units, lead >= 0xF0 ? 2U : 1U);
        at += lead < 0x80 ? 1 : lead < 0xE0 ? 2 : lead < 0xF0 ? 3 : 4;
    }
    return std::min(at, text.size());
}

// The spaces between syllables are shown and never committed: where the field loses the focus, fcitx5 itself puts what
// is on show into it.
Text composition(const std::string &shown, uint32_t cursor, TextFormatFlags format) {
    Text text;
    size_t from = 0;
    while (from < shown.size()) {
        const bool space = shown[from] == ' ';
        size_t to = from;
        while (to < shown.size() && (shown[to] == ' ') == space) {
            to++;
        }
        text.append(shown.substr(from, to - from), space ? format | TextFormatFlag::DontCommit : format);
        from = to;
    }
    text.setCursor(static_cast<int>(bytesOfUtf16(shown, cursor)));
    return text;
}

class Youmo : public InputMethodEngine {
public:
    explicit Youmo(Instance *instance)
        : instance_(instance), door_(youmo_open()), contexts_([this](InputContext &) { return new Context(++last_); }) {
        instance_->inputContextManager().registerProperty("youmo", &contexts_);
        changes_ = instance_->watchEvent(
            EventType::InputContextCapabilityChanged, EventWatcherPhase::PostInputMethod, [this](Event &event) {
                auto *ic = static_cast<InputContextEvent &>(event).inputContext();
                if (focused_ == idOf(ic)) {
                    focus(ic);
                }
            });
    }

    ~Youmo() override { youmo_close(door_); }

    void keyEvent(const InputMethodEntry &, KeyEvent &event) override {
        auto *ic = event.inputContext();
        const Key raw = event.rawKey();
        if ((raw.sym() == FcitxKey_Shift_L || raw.sym() == FcitxKey_Shift_R) && fcitxSwitchesByShift()) {
            return;
        }
        KeyStates states = raw.states();
        const bool repeat = states.test(KeyState::Repeat);
        states = states.unset(KeyState::Repeat);
        const YoumoKey key{static_cast<int32_t>(raw.sym()),
                           static_cast<int32_t>(states.toInteger()),
                           static_cast<uint32_t>(raw.code()),
                           event.time(),
                           event.isRelease(),
                           repeat};
        const auto *shown = youmo_key(door_, idOf(ic), &key);
        if (shown == nullptr) {
            leave(ic, true);
            return;
        }
        show(ic, *shown);
        if (shown->taken) {
            event.filterAndAccept();
        }
    }

    void activate(const InputMethodEntry &, InputContextEvent &event) override { focus(event.inputContext()); }

    void deactivate(const InputMethodEntry &, InputContextEvent &event) override {
        auto *ic = event.inputContext();
        // At a change of focus the composition is in the field already, by fcitx5 or by the program; not where the program
        // shows none. A field that turned into another kind may be a password's by now.
        const bool keep = event.type() == EventType::InputContextSwitchInputMethod
                              ? static_cast<InputContextSwitchInputMethodEvent &>(event).reason() !=
                                    InputMethodSwitchedReason::CapabilityChanged
                              : !ic->capabilityFlags().test(CapabilityFlag::Preedit);
        leave(ic, keep);
        if (focused_ == idOf(ic)) {
            focused_ = 0;
            youmo_focus(door_, idOf(ic), nullptr);
        }
    }

    void reset(const InputMethodEntry &, InputContextEvent &event) override {
        youmo_reset(door_, idOf(event.inputContext()));
        leave(event.inputContext(), false);
    }

    void pick(InputContext *ic, uint32_t page, uint32_t index) { after(ic, youmo_pick(door_, idOf(ic), page, index)); }

    void turn(InputContext *ic, uint32_t page, bool next) { after(ic, youmo_turn(door_, idOf(ic), page, next)); }

private:
    uint32_t idOf(InputContext *ic) { return ic->propertyFor(&contexts_)->id; }

    bool fcitxSwitchesByShift() const {
        for (const auto &key : instance_->globalConfig().altTriggerKeys()) {
            if (key.sym() == FcitxKey_Shift_L || key.sym() == FcitxKey_Shift_R) {
                return true;
            }
        }
        return false;
    }

    void focus(InputContext *ic) {
        const auto is = ic->capabilityFlags();
        const CapabilityFlags address{CapabilityFlag::Url, CapabilityFlag::Email, CapabilityFlag::Digit,
                                      CapabilityFlag::Number, CapabilityFlag::Dialable};
        const auto program = is.test(CapabilityFlag::Terminal) ? YOUMO_TERMINAL
                             : ic->program().empty()           ? YOUMO_UNKNOWN
                                                               : YOUMO_PROGRAM;
        const YoumoField field{is.test(CapabilityFlag::Password), is.test(CapabilityFlag::Sensitive),
                               is.testAny(address), static_cast<uint8_t>(program)};
        focused_ = idOf(ic);
        youmo_focus(door_, focused_, &field);
    }

    void after(InputContext *ic, const YoumoShown *shown) {
        if (shown == nullptr) {
            leave(ic, true);
        } else {
            show(ic, *shown);
        }
    }

    void show(InputContext *ic, const YoumoShown &shown) {
        if (*shown.commit != '\0') {
            ic->commitString(shown.commit);
        }
        for (uint32_t i = 0; i < shown.cursor_back; i++) {
            ic->forwardKey(Key(FcitxKey_Left), false);
            ic->forwardKey(Key(FcitxKey_Left), true);
        }
        auto &panel = ic->inputPanel();
        panel.reset();
        if (*shown.preedit != '\0') {
            if (ic->capabilityFlags().test(CapabilityFlag::Preedit)) {
                panel.setClientPreedit(composition(shown.preedit, shown.preedit_cursor, TextFormatFlag::Underline));
            } else {
                panel.setPreedit(composition(shown.preedit, shown.preedit_cursor, TextFormatFlag::NoFlag));
            }
        }
        panel.setAuxUp(Text(shown.aux));
        if (shown.candidate_count > 0) {
            panel.setCandidateList(std::make_unique<Page>(this, ic, shown));
        }
        ic->updatePreedit();
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
    }

    // Takes the composition off the field; with `keep` its letters go in.
    void leave(InputContext *ic, bool keep) {
        auto &panel = ic->inputPanel();
        const auto letters = panel.clientPreedit().toStringForCommit() + panel.preedit().toStringForCommit();
        panel.reset();
        if (keep && !letters.empty()) {
            ic->commitString(letters);
        }
        ic->updatePreedit();
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
    }

    Instance *const instance_;
    YoumoDoor *const door_;
    uint32_t last_ = 0;
    // 0: none
    uint32_t focused_ = 0;
    FactoryFor<Context> contexts_;
    std::unique_ptr<HandlerTableEntry<EventHandler>> changes_;
};

// The comment is part of the text: 5.0.21 has no other place for it.
Word::Word(Youmo *youmo, uint32_t page, uint32_t index, const YoumoCandidate &candidate)
    : youmo(youmo), page(page), index(index) {
    Text text(candidate.text);
    if (*candidate.comment != '\0') {
        text.append(std::string(" ") + candidate.comment);
    }
    setText(std::move(text));
}

void Word::select(InputContext *ic) const { youmo->pick(ic, page, index); }

Page::Page(Youmo *youmo, InputContext *ic, const YoumoShown &shown)
    : youmo_(youmo), ic_(ic), page_(shown.page), highlighted_(shown.highlighted), previous_(shown.has_previous),
      next_(shown.has_next), vertical_(shown.vertical) {
    setPageable(this);
    for (size_t i = 0; i < shown.candidate_count; i++) {
        labels_.emplace_back(std::string(shown.candidates[i].label) + " ");
        words_.push_back(std::make_unique<Word>(youmo, page_, static_cast<uint32_t>(i), shown.candidates[i]));
    }
}

void Page::turn(bool next) { youmo_->turn(ic_, page_, next); }

class Factory : public AddonFactory {
    AddonInstance *create(AddonManager *manager) override { return new Youmo(manager->instance()); }
};

} // namespace

FCITX_ADDON_FACTORY(Factory)
