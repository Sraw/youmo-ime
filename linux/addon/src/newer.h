// What fcitx5 has since 5.0.21, which the addon is compiled with: looked for by name as it is loaded, null where it is not.
#pragma once

#include <fcitx/candidatelist.h>
#include <fcitx/text.h>

#include <memory>
#include <string>
#include <vector>

#define YOUMO_NEWER __attribute__((weak, visibility("default")))

#if __has_include(<fcitx/candidateaction.h>)
#include <fcitx/candidateaction.h>
#else
namespace fcitx {

class CandidateActionPrivate;

// 5.1.10's, in its headers' words: the order and the kind of each member are the ABI.
class CandidateAction {
public:
    YOUMO_NEWER CandidateAction();
    YOUMO_NEWER virtual ~CandidateAction();
    YOUMO_NEWER CandidateAction(const CandidateAction &);
    YOUMO_NEWER CandidateAction &operator=(const CandidateAction &);
    YOUMO_NEWER CandidateAction(CandidateAction &&) noexcept;
    YOUMO_NEWER CandidateAction &operator=(CandidateAction &&) noexcept;
    YOUMO_NEWER void setId(int);
    YOUMO_NEWER void setText(std::string);

private:
    std::unique_ptr<CandidateActionPrivate> d_ptr;
};

class ActionableCandidateList {
public:
    virtual ~ActionableCandidateList() = default;
    virtual bool hasAction(const CandidateWord &candidate) const = 0;
    virtual std::vector<CandidateAction> candidateActions(const CandidateWord &candidate) const = 0;
    virtual void triggerAction(const CandidateWord &candidate, int id) = 0;
};

} // namespace fcitx
#endif

extern "C" {
// CandidateList::setActionable, 5.1.10
YOUMO_NEWER void youmoSetActionable(fcitx::CandidateList *, fcitx::ActionableCandidateList *) __asm__(
    "_ZN5fcitx13CandidateList13setActionableEPNS_23ActionableCandidateListE");
// CandidateWord::setComment, 5.1.9
YOUMO_NEWER void youmoSetComment(fcitx::CandidateWord *, fcitx::Text) __asm__(
    "_ZN5fcitx13CandidateWord10setCommentENS_4TextE");
}
