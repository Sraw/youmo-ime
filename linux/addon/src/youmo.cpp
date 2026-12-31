#include "door.h"
#include "newer.h"

#include <fcitx-config/configuration.h>
#include <fcitx-config/option.h>
#include <fcitx-utils/dbus/bus.h>
#include <fcitx-utils/dbus/message.h>
#include <fcitx-utils/dbus/servicewatcher.h>
#include <fcitx-utils/event.h>
#include <fcitx-utils/key.h>
#include <fcitx-utils/trackableobject.h>
#include <fcitx-utils/utf8.h>
#include <fcitx/action.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/globalconfig.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/inputmethodmanager.h>
#include <fcitx/instance.h>
#include <fcitx/statusarea.h>
#include <fcitx/surroundingtext.h>
#include <fcitx/userinterface.h>
#include <fcitx/userinterfacemanager.h>

#include <algorithm>
#include <exception>
#include <functional>
#include <memory>
#include <string>
#include <unordered_map>
#include <vector>

// fcitx5's own header of it is in a package that nothing else here needs
FCITX_ADDON_DECLARE_FUNCTION(DBusModule, bus, fcitx::dbus::Bus *());

using namespace fcitx;

namespace {

struct Context : InputContextProperty {
    explicit Context(uint32_t id) : id(id) {}
    const uint32_t id;
};

// All there is to set is in the settings program: fcitx5's own has a button that starts it.
FCITX_CONFIGURATION(Settings, ExternalOption program{this, "Program", "幽默输入法设置", "/usr/bin/youmo-settings"};);

class Youmo;
class Page;

struct Word : CandidateWord {
    Word(Page *page, uint32_t index, const YoumoCandidate &candidate);
    void select(InputContext *ic) const override;
    Page *const page;
    const uint32_t index;
};

// One page as the engine has it: fcitx5's own list would page and number by itself.
class Page : public CandidateList, public PageableCandidateList, public ActionableCandidateList {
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
    bool hasAction(const CandidateWord &) const override { return true; }
    std::vector<CandidateAction> candidateActions(const CandidateWord &candidate) const override;
    void triggerAction(const CandidateWord &candidate, int id) override;
    void pick(InputContext *ic, uint32_t index) const;

private:
    void turn(bool next);
    Youmo *const youmo_;
    InputContext *const ic_;
    // another once a menu was looked at
    mutable uint32_t page_;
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

// The menu's lines, where no engine answered: how often and how long they are asked for again.
constexpr uint64_t ASK_AGAIN_US = 500'000;
constexpr int ASKED_MOST = 20;

// The bus starts it, once for all who ask, and answers when it is there or has ended.
bool startEngine() {
    // longer than the engine waits for one that is leaving
    constexpr uint64_t MOST_US = 15'000'000;
    try {
        dbus::Bus bus(dbus::BusType::Session);
        auto call = bus.createMethodCall("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                                         "StartServiceByName");
        call << "io.github.sraw.youmo.Engine" << static_cast<uint32_t>(0);
        return call.call(MOST_US).type() == dbus::MessageType::Reply;
    } catch (const std::exception &) {
        return false;
    }
}

// What a program says through IBus of the kind of its field, heard here as well. GNOME's Wayland session has fcitx5 for its
// IBus, Qt says there by a hint alone that a field is a password's, and fcitx5 (5.1.25 still) passes over that hint and
// over the private one. It is kept here, not in fcitx5's own flags, which it writes anew at each key.
class Kinds {
public:
    // `changed`: what is said of the field in front is another now
    Kinds(Instance *instance, std::function<void()> changed) : changed_(std::move(changed)) {
        auto *dbus = instance->addonManager().addon("dbus", true);
        auto *bus = dbus == nullptr ? nullptr : dbus->call<IDBusModule::bus>();
        if (bus == nullptr) {
            return;
        }
        watcher_ = std::make_unique<dbus::ServiceWatcher>(*bus);
        heard_ = bus->addFilter([this](dbus::Message &message) {
            try {
                hear(message);
            } catch (const std::exception &) {
                // fcitx5 goes on without what this one said
            }
            message.rewind();
            return false;
        });
    }

    enum class Is { Ordinary, Private, Terminal, Secret };
    Is is(const InputContext *ic) const { return of(ic) == nullptr ? Is::Ordinary : of(ic)->is; }
    // whether the text fcitx5 has of it is, or was, of a field not to be read
    bool unread(const InputContext *ic) const { return of(ic) != nullptr; }

private:
    struct Kind {
        Is is = Is::Ordinary;
        // who said so
        std::string program;
        std::shared_ptr<dbus::ServiceWatcherEntry> gone;
    };

    const Kind *of(const InputContext *ic) const {
        const auto kind = ic->frontend() == std::string("ibus") ? kinds_.find(focused_) : kinds_.end();
        return kind == kinds_.end() ? nullptr : &kind->second;
    }

    void hear(dbus::Message &message) {
        const auto path = message.path();
        if (message.type() != dbus::MessageType::MethodCall || path.rfind("/org/freedesktop/IBus/InputContext_", 0) != 0) {
            return;
        }
        const auto method = message.member();
        const auto known = kinds_.find(path);
        const bool another = known != kinds_.end() && known->second.program != message.sender();
        if (method == "FocusIn" || method == "ProcessKeyEvent") {
            // fcitx5 gives the focus to one that has a key without it
            focused_ = path;
        } else if (method == "FocusOut" && focused_ == path && !another) {
            focused_.clear();
        } else if (method == "Destroy" && !another) {
            kinds_.erase(path);
        } else if (method == "SetSurroundingText" && known != kinds_.end() && known->second.is == Is::Ordinary) {
            // its own at last
            kinds_.erase(known);
        } else if (method == "Set") {
            std::string interface, property;
            message >> interface >> property;
            if (property == "ContentType") {
                told(path, message);
            }
        }
    }

    void told(const std::string &path, dbus::Message &message) {
        // IBus's: PASSWORD, PIN and TERMINAL of the purposes, PRIVATE and HIDDEN_TEXT of the hints
        constexpr uint32_t PASSWORD = 8, PIN = 9, TERMINAL = 10, PRIVATE = 1 << 11, HIDDEN_TEXT = 1 << 12;
        dbus::DBusStruct<uint32_t, uint32_t> said;
        message >> dbus::Container(dbus::Container::Type::Variant, dbus::Signature("(uu)")) >> said >> dbus::ContainerEnd();
        if (!message) {
            return;
        }
        const auto purpose = std::get<0>(said), hints = std::get<1>(said);
        const Is is = purpose == PASSWORD || purpose == PIN || (hints & HIDDEN_TEXT) != 0 ? Is::Secret
                      : purpose == TERMINAL                                               ? Is::Terminal
                      : (hints & PRIVATE) != 0                                            ? Is::Private
                                                                                          : Is::Ordinary;
        if (kinds_.count(path) == 0) {
            if (is == Is::Ordinary) {
                return;
            }
            auto &kind = kinds_[path];
            kind.program = message.sender();
            // a program that ends says nothing more of its fields
            kind.gone = watcher_->watchService(
                kind.program, [this, path](const std::string &, const std::string &, const std::string &now) {
                    if (now.empty()) {
                        kinds_.erase(std::string(path));
                    }
                });
        }
        auto &kind = kinds_[path];
        if (kind.is == is) {
            return;
        }
        // an ordinary one now is kept till it has told its own text
        kind.is = is;
        if (path == focused_) {
            changed_();
        }
    }

    const std::function<void()> changed_;
    std::unique_ptr<dbus::ServiceWatcher> watcher_;
    // of those that are not ordinary, or were, by their path
    std::unordered_map<std::string, Kind> kinds_;
    std::string focused_;
    std::unique_ptr<dbus::Slot> heard_;
};

// A line of the menu under fcitx5's icon in the tray.
struct Line : Action {
    explicit Line(Youmo *youmo) : youmo(youmo) {}
    std::string shortText(InputContext *) const override { return label; }
    std::string icon(InputContext *) const override { return {}; }
    bool isChecked(InputContext *) const override { return checked; }
    void activate(InputContext *ic) override;
    Youmo *const youmo;
    std::string id, label;
    bool checked = false;
};

class Youmo : public InputMethodEngineV2 {
public:
    explicit Youmo(Instance *instance)
        : instance_(instance), door_(youmo_open(startEngine)), contexts_([this](InputContext &) { return new Context(++last_); }) {
        instance_->inputContextManager().registerProperty("youmo", &contexts_);
        changes_ = instance_->watchEvent(
            EventType::InputContextCapabilityChanged, EventWatcherPhase::PostInputMethod, [this](Event &event) {
                auto *ic = static_cast<InputContextEvent &>(event).inputContext();
                if (focused_ == idOf(ic)) {
                    focus(ic);
                    tray(ic);
                }
            });
        moves_ = instance_->watchEvent(
            EventType::InputContextSurroundingTextUpdated, EventWatcherPhase::PostInputMethod, [this](Event &event) {
                auto *ic = static_cast<InputContextEvent &>(event).inputContext();
                if (focused_ == idOf(ic)) {
                    before(ic);
                }
            });
    }

    ~Youmo() override { youmo_close(door_); }

    const Configuration *getConfig() const override { return &settings_; }

    void keyEvent(const InputMethodEntry &, KeyEvent &event) override {
        auto *ic = event.inputContext();
        if (kinds_.is(ic) == Kinds::Is::Secret) {
            return;
        }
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
                           static_cast<uint32_t>(event.time()),
                           event.isRelease(),
                           repeat};
        const auto *shown = youmo_key(door_, idOf(ic), &key);
        if (shown == nullptr) {
            const auto &panel = ic->inputPanel();
            if (event.isRelease() && panel.clientPreedit().empty() && panel.preedit().empty()) {
                // what its press had to say stays to be read
                return;
            }
            leave(ic, true);
            const auto *why = event.isRelease() ? nullptr : youmo_trouble(door_);
            if (why != nullptr) {
                ic->inputPanel().setAuxUp(Text(why));
                ic->updateUserInterface(UserInterfaceComponent::InputPanel);
                tells(ic, why);
            }
            return;
        }
        show(ic, *shown);
        if (shown->taken) {
            event.filterAndAccept();
        }
    }

    void activate(const InputMethodEntry &, InputContextEvent &event) override {
        auto *ic = event.inputContext();
        focus(ic);
        asked_ = 0;
        tray(ic);
    }

    std::string subModeIconImpl(const InputMethodEntry &, InputContext &) override {
        return youmo_chinese(door_) ? "youmo-chinese" : "youmo-english";
    }

    std::string subModeLabelImpl(const InputMethodEntry &, InputContext &) override {
        return youmo_chinese(door_) ? "中" : "英";
    }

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
            youmo_left(door_, idOf(ic));
        }
    }

    void reset(const InputMethodEntry &, InputContextEvent &event) override {
        youmo_reset(door_, idOf(event.inputContext()));
        leave(event.inputContext(), false);
    }

    void pick(InputContext *ic, uint32_t page, uint32_t index) { after(ic, youmo_pick(door_, idOf(ic), page, index)); }

    void turn(InputContext *ic, uint32_t page, bool next) { after(ic, youmo_turn(door_, idOf(ic), page, next)); }

    std::vector<CandidateAction> held(InputContext *ic, uint32_t &page, uint32_t index) {
        size_t count = 0;
        const auto *lines = youmo_held(door_, idOf(ic), &page, index, &count);
        std::vector<CandidateAction> actions(count);
        for (size_t i = 0; i < count; i++) {
            actions[i].setId(static_cast<int>(lines[i].row));
            actions[i].setText(lines[i].label);
        }
        return actions;
    }

    void act(InputContext *ic, uint32_t page, uint32_t index, uint32_t row) {
        after(ic, youmo_act(door_, idOf(ic), page, index, row));
    }

    void menuPick(InputContext *ic, const std::string &id) {
        after(ic, youmo_menu_pick(door_, idOf(ic), id.c_str()));
        tray(ic);
    }

private:
    uint32_t idOf(InputContext *ic) { return ic->propertyFor(&contexts_)->id; }

    bool fcitxSwitchesByShift() const {
        // with nothing to switch to it leaves the key alone
        if (instance_->inputMethodManager().currentGroup().inputMethodList().size() < 2) {
            return false;
        }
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
        const auto program = ic->program();
        const auto told = kinds_.is(ic);
        const YoumoField field{is.test(CapabilityFlag::Password) || told == Kinds::Is::Secret,
                               is.test(CapabilityFlag::Sensitive) || told == Kinds::Is::Private, is.testAny(address),
                               is.test(CapabilityFlag::Terminal) || told == Kinds::Is::Terminal, program.c_str()};
        focused_ = idOf(ic);
        if (youmo_focus(door_, focused_, &field)) {
            leave(ic, !field.secret);
        }
        before(ic);
    }

    void before(InputContext *ic) {
        const auto is = ic->capabilityFlags();
        const CapabilityFlags unread{CapabilityFlag::Password, CapabilityFlag::Sensitive, CapabilityFlag::Terminal};
        const auto &text = ic->surroundingText();
        if (is.test(CapabilityFlag::SurroundingText) && !is.testAny(unread) && !kinds_.unread(ic) && text.isValid()) {
            // what is selected goes as the word is put in
            youmo_before(door_, idOf(ic), text.text().c_str(), std::min(text.cursor(), text.anchor()));
        }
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
        if (shown.tells) {
            tells(ic, shown.aux);
        } else {
            told(ic);
        }
        // a key turned something the menu tells of, or it is not known yet
        if (youmo_chinese(door_) != chinese_ || shown.turned || !known_) {
            tray(ic);
        }
    }

    // fcitx5's icon and the lines under it
    void tray(InputContext *ic, bool again = false) {
        size_t count = 0;
        const auto *lines = youmo_menu(door_, again, &count);
        known_ = lines != nullptr;
        chinese_ = youmo_chinese(door_);
        if (known_) {
            told_ = count;
            asked_ = 0;
        } else if (!askAgain()) {
            // none came, and a click on them would do nothing
            told_ = 0;
        }
        for (size_t i = lines_.size(); i < count; i++) {
            lines_.push_back(std::make_unique<Line>(this));
            lines_.back()->registerAction("youmo-" + std::to_string(i), &instance_->userInterfaceManager());
        }
        auto &area = ic->statusArea();
        area.clearGroup(StatusGroup::InputMethod);
        for (size_t i = 0; i < count; i++) {
            auto &line = *lines_[i];
            line.id = lines[i].id;
            line.label = lines[i].label;
            line.checked = lines[i].checked;
            line.setCheckable(lines[i].checkable);
        }
        for (size_t i = 0; i < told_; i++) {
            area.addAction(StatusGroup::InputMethod, lines_[i].get());
        }
        ic->updateUserInterface(UserInterfaceComponent::StatusArea);
    }

    // The engine is starting, and nothing may be typed before the menu is looked at. False: it was long enough.
    bool askAgain() {
        if (asked_ >= ASKED_MOST) {
            return false;
        }
        asked_++;
        if (again_) {
            again_->setNextInterval(ASK_AGAIN_US);
            again_->setOneShot();
            return true;
        }
        again_ = instance_->eventLoop().addTimeEvent(
            CLOCK_MONOTONIC, now(CLOCK_MONOTONIC) + ASK_AGAIN_US, 0, [this](EventSourceTime *, uint64_t) {
                auto *ic = instance_->mostRecentInputContext();
                if (!known_ && ic != nullptr && instance_->inputMethodEngine(ic) == this) {
                    tray(ic, true);
                }
                return true;
            });
        return true;
    }

    // What is on show now is a notice alone, and is taken off by the clock where nobody types on.
    void tells(InputContext *ic, const char *words) {
        notice_ = ic->watch();
        words_ = words;
        const uint64_t us = youmo_tells_ms() * 1000;
        if (gone_) {
            gone_->setNextInterval(us);
            gone_->setOneShot();
            return;
        }
        gone_ = instance_->eventLoop().addTimeEvent(CLOCK_MONOTONIC, now(CLOCK_MONOTONIC) + us, 0,
                                                    [this](EventSourceTime *, uint64_t) {
                                                        if (auto *there = notice_.get(); there != nullptr && stillTells(there)) {
                                                            leave(there, false);
                                                        }
                                                        return true;
                                                    });
    }

    // fcitx5's own clipboard or quick phrases may be on show in its place, told to nobody
    bool stillTells(InputContext *ic) const {
        const auto &panel = ic->inputPanel();
        const auto &list = panel.candidateList();
        return panel.auxUp().toString() == words_ && (!list || list->empty());
    }

    void told(InputContext *ic) {
        if (notice_.get() == ic) {
            notice_.unwatch();
        }
    }

    // Takes the composition off the field; with `keep` its letters go in.
    void leave(InputContext *ic, bool keep) {
        told(ic);
        auto &panel = ic->inputPanel();
        const auto letters = panel.clientPreedit().toStringForCommit() + panel.preedit().toStringForCommit();
        panel.reset();
        if (keep && !letters.empty()) {
            ic->commitString(letters);
        }
        ic->updatePreedit();
        ic->updateUserInterface(UserInterfaceComponent::InputPanel);
    }

    const Settings settings_;
    Instance *const instance_;
    YoumoDoor *const door_;
    uint32_t last_ = 0;
    // 0: none
    uint32_t focused_ = 0;
    std::vector<std::unique_ptr<Line>> lines_;
    // as the tray was last told
    bool known_ = false, chinese_ = true;
    // the lines last told, and how often they were asked for since
    size_t told_ = 0;
    int asked_ = 0;
    std::unique_ptr<EventSourceTime> again_;
    // the field a notice alone is on show in
    TrackableObjectReference<InputContext> notice_;
    std::string words_;
    std::unique_ptr<EventSourceTime> gone_;
    FactoryFor<Context> contexts_;
    Kinds kinds_{instance_, [this] {
        auto *ic = instance_->lastFocusedInputContext();
        if (ic != nullptr && focused_ == idOf(ic)) {
            focus(ic);
        }
    }};
    std::unique_ptr<HandlerTableEntry<EventHandler>> changes_, moves_;
};

Word::Word(Page *page, uint32_t index, const YoumoCandidate &candidate) : page(page), index(index) {
    Text text(candidate.text);
    if (*candidate.comment != '\0') {
        if (youmoSetComment != nullptr) {
            youmoSetComment(this, Text(candidate.comment));
        } else {
            text.append(std::string(" ") + candidate.comment);
        }
    }
    setText(std::move(text));
}

void Word::select(InputContext *ic) const { page->pick(ic, index); }

void Line::activate(InputContext *ic) {
    // kept: the lines are told anew by it
    const auto picked = id;
    youmo->menuPick(ic, picked);
}

Page::Page(Youmo *youmo, InputContext *ic, const YoumoShown &shown)
    : youmo_(youmo), ic_(ic), page_(shown.page), highlighted_(shown.highlighted), previous_(shown.has_previous),
      next_(shown.has_next), vertical_(shown.vertical) {
    setPageable(this);
    if (youmoSetActionable != nullptr) {
        youmoSetActionable(this, this);
    }
    for (size_t i = 0; i < shown.candidate_count; i++) {
        const std::string label = shown.candidates[i].label;
        labels_.emplace_back(label.empty() ? label : label + " ");
        words_.push_back(std::make_unique<Word>(this, static_cast<uint32_t>(i), shown.candidates[i]));
    }
}

std::vector<CandidateAction> Page::candidateActions(const CandidateWord &candidate) const {
    return youmo_->held(ic_, page_, static_cast<const Word &>(candidate).index);
}

void Page::triggerAction(const CandidateWord &candidate, int id) {
    youmo_->act(ic_, page_, static_cast<const Word &>(candidate).index, static_cast<uint32_t>(id));
}

void Page::pick(InputContext *ic, uint32_t index) const { youmo_->pick(ic, page_, index); }

void Page::turn(bool next) { youmo_->turn(ic_, page_, next); }

class Factory : public AddonFactory {
    AddonInstance *create(AddonManager *manager) override { return new Youmo(manager->instance()); }
};

} // namespace

FCITX_ADDON_FACTORY(Factory)
