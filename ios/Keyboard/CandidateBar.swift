import UIKit

/// The pinyin typed above, this page's candidates below with ‹ › to page and ⌄ for them all, as the theme draws them over its
/// ground.
final class CandidateBar: UIView {
    var picked: ((_ index: Int, _ text: String) -> Void)?
    var paged: ((Bool) -> Void)?
    /// A candidate held: its menu.
    var held: ((_ index: Int, _ text: String) -> Void)?
    /// ⌄: the whole list, or the keys again while it is [expanded].
    var expand: (() -> Void)?
    /// 联想's × .
    var dropPredictions: (() -> Void)?
    private let dropKey = ToolButton(type: .system)
    /// 形: an aux code after the pinyin, or none again.
    var auxCode: (() -> Void)?
    private let auxKey = UIButton(type: .system)
    private let auxChip = UILabel()
    /// 筛选方式 is tones while lines are drawn on the keys: a drawn line is no stroke then.
    var tonesDrawn: () -> Bool = { false }
    // under the words, seen by none: VoiceOver says it
    private let tonesSaid = UIView()
    /// English's words are in three equal places.
    var inEnglish: () -> Bool = { false }
    // the candidate drawn as the first, what space commits; -1 none
    private var lit = -1
    private var relight: KeyTimer?
    // the words' room they were cut and placed for, and the longest but the first's own width
    private var laidFor: CGFloat = 0, longest: CGFloat = 0
    /// ⌄ held or swiped down: the keyboard hidden.
    var expandHeld: (() -> Void)?
    var expanded = false {
        didSet {
            guard expanded != oldValue else { return }
            showExpandKey()
            showPageKeys()
        }
    }
    /// A panel's tabs hide it.
    private(set) var alone = false
    /// Over the bar's own content: the buttons of an idle one, or a panel's tabs, which hide it ([alone]).
    func cover(_ v: UIView?, alone: Bool = false) {
        self.alone = alone
        defer { tellLive() }
        for c in [content, notices] { c.alpha = alone ? 0 : 1 }
        notices.isUserInteractionEnabled = !alone
        notices.accessibilityElementsHidden = alone
        content.isUserInteractionEnabled = v == nil
        content.accessibilityElementsHidden = alone
        rowFilled = alone
        v?.setNeedsLayout()
        guard v !== covering else { return }
        covering?.removeFromSuperview()
        covering = v
        guard let v else { return }
        v.translatesAutoresizingMaskIntoConstraints = false
        addSubview(v)
        NSLayoutConstraint.activate([
            v.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: -4),
            v.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            v.topAnchor.constraint(equalTo: topAnchor),
            v.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        // the toolbar's touch is the code row's too: a notice there keeps its own
        bringSubviewToFront(notices)
    }
    /// What it shows changed: typed, candidates, a notice, a status.
    var changed: (() -> Void)?
    private weak var covering: UIView?
    private weak var shows: UIView?
    private var sides: (leading: NSLayoutConstraint, trailing: NSLayoutConstraint)?
    /// The room left on each side, where the keys are one-handed: what it shows is over them.
    var beside: (left: CGFloat, right: CGFloat) = (0, 0) {
        didSet {
            guard beside != oldValue else { return }
            sides?.leading.constant = 4 + beside.left
            sides?.trailing.constant = -4 - beside.right
            setNeedsLayout()
            levelMoved?()
        }
    }
    /// What it shows comes from where it was, as the keys under it.
    func slide(_ m: HandMove, was: LayerMotion.Span, now: LayerMotion.Span) {
        layoutIfNeeded()
        if let shows { LayerMotion.move(shows.layer, m, was: was, now: now) }
    }

    private let content = UIStackView()
    /// A panel's buttons in the candidates' place, the notices above them still said.
    var header: UIView? {
        didSet {
            oldValue?.removeFromSuperview()
            line.alpha = header == nil ? 1 : 0
            line.isUserInteractionEnabled = header == nil
            line.accessibilityElementsHidden = header != nil
            tellLive()
            guard let header else { return }
            header.translatesAutoresizingMaskIntoConstraints = false
            addSubview(header)
            headerSides = (header.leadingAnchor.constraint(equalTo: line.leadingAnchor),
                           header.trailingAnchor.constraint(equalTo: line.trailingAnchor))
            placeHeader()
            NSLayoutConstraint.activate([
                headerSides!.0, headerSides!.1,
                header.topAnchor.constraint(equalTo: line.topAnchor),
                header.bottomAnchor.constraint(equalTo: line.bottomAnchor),
            ])
        }
    }
    private var headerSides: (NSLayoutConstraint, NSLayoutConstraint)?
    // the toolbar keeps clear of the pet's room too
    private func placeHeader() {
        let room = { (start: Bool) in self.petRoom.flatMap { $0.start == start ? $0.width : nil } ?? 0 }
        headerSides?.0.constant = 4 + room(true)
        headerSides?.1.constant = -4 - room(false)
    }
    private let line = UIStackView()
    private let expandKey = ToolButton(type: .system)
    var status: String? {
        didSet {
            if isEmpty { showStatus() }
            if status != oldValue { changed?() }
        }
    }
    private(set) var isEmpty = true
    /// The system's next keyboard, its list where held, on a phone that shows no such key of its own.
    let switchKey = UIButton(type: .system)
    /// Over the code row: what the keyboard says, with 撤销 or another tap beside it where it has one.
    var notice: (text: String, taps: [(title: String, id: String, said: String?, act: () -> Void)])? {
        didSet {
            showNotice()
            changed?()
        }
    }
    private let notices = NoticeRow()
    #if DEBUG
    /// The tests' count of engines opened: "<pid> <count>", the process told apart from one started anew.
    var opened: String? {
        didSet { preedit.accessibilityValue = opened }
    }
    #endif

    #if DEBUG
    static var alive = 0
    deinit { Self.alive -= 1 }
    #endif

    private let preedit = CodeLabel()
    /// Beside the code: what the first keys not taken may be read as.
    let syllables = SyllableStrip()
    /// The keyboard shown has its syllables here, not in a column of its own.
    var holdsSyllables = false
    /// The code's row has no height for them: in the words' line, before ›.
    var syllablesInWords = false {
        didSet { if syllablesInWords != oldValue { placeSyllables() } }
    }
    /// A tap or a hold on the code: the code point the cursor goes before.
    var codeTapped: ((UInt32) -> Void)?
    /// A tap within the code, its syllable listed too.
    var syllableTapped: ((UInt32) -> Void)?
    var noticeTapped: (() -> Void)?
    /// The code row grown for editing, or back.
    var codeGrown: ((Bool) -> Void)?
    /// A step of the cursor under a finger held on the code.
    var codeStepped: (() -> Void)?
    /// Where the magnifier goes: the bar is too low for it, so over the candidates in the keyboard's view.
    weak var magnifierHost: UIView?
    private let magnifier = UILabel()
    private var grown = false, touched = false, holding = false
    private var heldAt: UInt32?
    private var heldX: CGFloat = 0
    private let codeLine = UIStackView()
    private lazy var syllablesMost = syllables.widthAnchor.constraint(lessThanOrEqualTo: codeLine.widthAnchor, multiplier: SyllableStrip.mostShare)
    private lazy var preeditHeight = codeLine.heightAnchor.constraint(equalToConstant: 15)
    /// 候选字号, 候选词注音 and 首选词加底色.
    var style = SizeStyle() {
        didSet {
            guard style != oldValue else { return }
            show(shown)
            covering?.setNeedsLayout()
        }
    }
    /// The candidates' line, without the code row.
    var lineHeight: CGFloat = 40
    /// The code row's height over the candidates.
    var codeHeight: CGFloat = 15 {
        didSet {
            preeditHeight.constant = codeHeight
            placeEnds()
            covering?.setNeedsLayout()
        }
    }
    /// What covers the bar stands over the code row too, in the middle of both.
    var rowFilled = false {
        didSet {
            guard rowFilled != oldValue else { return }
            placeEnds()
            levelMoved?()
        }
    }
    /// [level], or the room [beside] it, is another.
    var levelMoved: (() -> Void)?
    /// [level]'s height as the keyboard is placed, known before the bar is laid out; 0 until then.
    var rowHeight: CGFloat = 0 {
        didSet {
            guard rowHeight != oldValue else { return }
            rowChanged?()
            fitIcons()
            iconsChanged()
        }
    }
    var rowChanged: (() -> Void)?
    /// A line's height in the middle of what the bar shows: the candidates' line, or moved up with what fills the code row.
    var level: CGRect {
        CGRect(x: 0, y: rowFilled ? codeHeight / 2 : codeHeight, width: bounds.width, height: max(0, bounds.height - codeHeight))
    }
    // the end keys in the middle of the line beside them, their touch the bar's whole height
    private func placeEnds() {
        expandKey.contentEdgeInsets.top = codeHeight
        switchKey.contentEdgeInsets.top = rowFilled ? 0 : codeHeight
    }
    /// What the theme writes besides its colours, 首选词加底色's block with it.
    var theme = ThemeLooks() {
        didSet {
            guard theme != oldValue else { return }
            colorCode()
            fitIcons()
            tintIcons()
            iconsChanged()
            show(shown)
        }
    }

    // the label's own is that of the first letter it shows
    private var codeColor: UIColor { theme.shell?.preedit.map { UIColor(argb: $0) } ?? color("candidateComment") ?? .secondaryLabel }

    private func colorCode() {
        preedit.textColor = codeColor
        syllables.color = theme.shell?.preedit.map { UIColor(argb: $0) } ?? color("candidateText") ?? .label
    }

    /// A candidate as the theme has it, in the bar or ⌄'s page.
    func wordLook(first: Bool = false, label: String = "") -> CandidateFace.Look {
        var l = CandidateFace.Look(size: CGFloat(style.textSp), color: color("candidateText") ?? .label,
                                   readingColor: color("candidateComment") ?? .secondaryLabel, reading: style.reading)
        guard let bar = theme.bar else { return l }
        let word = first ? bar.first : bar.plain
        (l.color, l.readingColor, l.labelColor) = (UIColor(argb: word.color), UIColor(argb: word.commentColor), UIColor(argb: word.labelColor))
        if let named = word.font.flatMap({ theme.files?.font($0, size: Double(l.size)) }) {
            l.font = named as UIFont
        } else if word.weight != 400 {
            l.font = ScenePainter.font(weight: word.weight, size: Double(l.size)) as UIFont
        }
        (l.fill, l.radius, l.inset) = (word.fill.map { UIColor(argb: $0) }, word.radius, word.inset)
        l.pressed = theme.shell?.candidatePressed.map { UIColor(argb: $0) }
        l.label = label
        // bar_layout's padding_dp
        let own = min((0.45 * l.size).rounded(), 10)
        if spaced || l.fill != nil { l.padding = bar.padding.map { $0.map { CGFloat($0) } } ?? [own, own] }
        return l
    }

    private var spaced: Bool { theme.shell?.spaced == true }
    /// What the pet takes of the words' row at its start or end (pt); nil for nothing. ⌄ stays where it is.
    var petRoom: (start: Bool, width: CGFloat)? {
        didSet {
            guard petRoom?.start != oldValue?.start || petRoom?.width != oldValue?.width else { return }
            for (v, width, start) in [(petLead, petLeadWidth, true), (petTrail, petTrailWidth, false)] {
                let w = petRoom.flatMap { $0.start == start ? $0.width : nil }
                v.isHidden = w == nil
                width.constant = w ?? 0
            }
            placeHeader()
        }
    }
    private let petLead = UIView(), petTrail = UIView()
    private lazy var petLeadWidth = petLead.widthAnchor.constraint(equalToConstant: 0)
    private lazy var petTrailWidth = petTrail.widthAnchor.constraint(equalToConstant: 0)
    /// The words' row in the bar, the pet's room in it.
    var wordsFrame: CGRect { line.convert(line.bounds, to: self) }
    /// The width of the bar's end button (⌄): the toolbar's last button's, whose place it takes while there are words.
    var endSlot: CGFloat = 44 {
        didSet {
            guard endSlot != oldValue else { return }
            endWidth.constant = endSlot
            fitIcons()
        }
    }
    /// How large the theme has the bar's icons, the toolbar's too.
    var iconSizes = BarIconSizes(all: 100, own: [:], icon: nil, onIcon: nil) {
        didSet {
            guard iconSizes != oldValue else { return }
            fitIcons()
            tintIcons()
            iconsChanged()
        }
    }
    /// The toolbar's to lay out anew.
    var iconsChanged: () -> Void = {}
    /// The side of [name]'s icon ("" for one of no name) in a slot [cell] wide, [side] at 100%, [row] its height where not the
    /// candidates' line.
    func iconSide(_ name: String, cell: CGFloat, side: CGFloat = PanelIcon.side, row: CGFloat? = nil) -> CGFloat {
        CGFloat(barIconSide(side: Double(side), percent: iconSizes.own[name] ?? iconSizes.all, cell: Double(cell),
                            row: Double(row ?? rowHeight)))
    }
    private func tintIcons() {
        for b in [dropKey, expandKey] {
            b.tintColor = iconTint
            b.ground = ToolButton.Ground(theme.shell, lit: false, most: lineHeight)
        }
    }

    private var iconTint: UIColor { iconSizes.icon.map { UIColor(argb: $0) } ?? color("candidateText") ?? tintColor }

    /// [name]'s icon as the theme draws it.
    private func icon(_ name: String, side: CGFloat) -> UIImage? {
        theme.icon(name, side: side, tint: iconTint)
    }

    private func fitIcons() {
        dropKey.setImage(icon("predictions-close", side: iconSide("predictions-close", cell: Self.sideKey)), for: .normal)
        auxChip.font = .systemFont(ofSize: iconSide("", cell: Self.sideKey, side: 15))
        showExpandKey()
    }
    private static let sideKey: CGFloat = 36
    private lazy var endWidth = expandKey.widthAnchor.constraint(equalToConstant: endSlot)
    /// The room changed while there are words, when the toolbar is not laid out: [endSlot] for the buttons' new room.
    var endSlotIn: ((CGFloat) -> CGFloat)?
    private var room: CGFloat = 0
    private let list = UIStackView()
    private let scroll = RowScroll()
    // the code longer than its row is dragged, and follows the cursor
    private let codeScroll = RowScroll()
    private var revealing = false
    private let previousPage = UIButton(type: .system)
    private let nextPage = UIButton(type: .system)
    // the theme's colours by name (none yet: the system's) and its ground, bottom-aligned, reaching above the bar
    private var colors: [String: UInt32] = [:]
    private var lookedIn: UIUserInterfaceStyle?
    #if DEBUG
    /// How often the look was put on, for the tests.
    private(set) var looks = 0
    #endif
    private var ground: CALayer?
    private(set) var shown = Typing.Shown.empty

    override init(frame: CGRect) {
        super.init(frame: frame)
        #if DEBUG
        Self.alive += 1
        #endif
        preedit.font = .systemFont(ofSize: 13)
        preedit.textColor = .secondaryLabel
        preedit.accessibilityIdentifier = "preedit"
        preedit.isUserInteractionEnabled = true
        // the system makes a label with a tap on it a button to VoiceOver (and the UI tests), where a double tap does nothing
        preedit.accessibilityTraits = .staticText
        preedit.lineBreakMode = .byClipping
        preedit.translatesAutoresizingMaskIntoConstraints = false
        preedit.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(codeTap(_:))))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(codeHold(_:)))
        hold.allowableMovement = .greatestFiniteMagnitude
        preedit.addGestureRecognizer(hold)
        magnifier.font = .systemFont(ofSize: 26)
        magnifier.textAlignment = .center
        magnifier.layer.cornerRadius = 12
        magnifier.layer.masksToBounds = true
        magnifier.isAccessibilityElement = false
        magnifier.accessibilityIdentifier = "code-magnifier"
        list.axis = .horizontal
        list.spacing = 14
        scroll.laidOut = { [weak self] in
            self?.wordsLaidOut()
            self?.tellLive()
        }
        scroll.addSubview(list)
        codeScroll.laidOut = { [weak self] in self?.reveal() }
        codeScroll.addSubview(preedit)
        previousPage.setTitle("‹", for: .normal)
        nextPage.setTitle("›", for: .normal)
        previousPage.accessibilityIdentifier = "page-up"
        nextPage.accessibilityIdentifier = "page-down"
        for b in [previousPage, nextPage] {
            b.titleLabel?.font = .systemFont(ofSize: 24)
            b.widthAnchor.constraint(equalToConstant: 30).isActive = true
        }
        previousPage.addAction(UIAction { [weak self] _ in self?.paged?(false) }, for: .touchUpInside)
        nextPage.addAction(UIAction { [weak self] _ in self?.paged?(true) }, for: .touchUpInside)
        previousPage.accessibilityLabel = "上一页候选词"
        nextPage.accessibilityLabel = "更多候选词"
        dropKey.accessibilityIdentifier = "drop-predictions"
        dropKey.accessibilityLabel = "收起联想"
        dropKey.setImage(PanelIcon.named("predictions-close"), for: .normal)
        dropKey.widthAnchor.constraint(equalToConstant: Self.sideKey).isActive = true
        dropKey.addAction(UIAction { [weak self] _ in self?.dropPredictions?() }, for: .touchUpInside)
        auxKey.accessibilityIdentifier = "aux-code"
        // a function key's block, as 分词 and ⌫ (Android's ToolButton chip): a bare 形 at the words' end read as a word
        auxChip.text = "形"
        auxChip.font = .systemFont(ofSize: 15)
        auxChip.textAlignment = .center
        auxChip.layer.cornerRadius = 6
        auxChip.layer.masksToBounds = true
        auxChip.isUserInteractionEnabled = false
        auxChip.translatesAutoresizingMaskIntoConstraints = false
        auxKey.addSubview(auxChip)
        NSLayoutConstraint.activate([
            auxKey.widthAnchor.constraint(equalToConstant: Self.sideKey),
            auxChip.centerXAnchor.constraint(equalTo: auxKey.centerXAnchor),
            auxChip.centerYAnchor.constraint(equalTo: auxKey.centerYAnchor),
            auxChip.widthAnchor.constraint(equalToConstant: 30),
            auxChip.heightAnchor.constraint(equalToConstant: 28),
        ])
        auxKey.addAction(UIAction { [weak self] _ in self?.auxCode?() }, for: .touchUpInside)
        expandKey.accessibilityIdentifier = "expand"
        // the idle bar's 收起键盘, in the same place
        endWidth.isActive = true
        showExpandKey()
        expandKey.addAction(UIAction { [weak self] _ in self?.expand?() }, for: .touchUpInside)
        expandKey.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(heldExpand(_:))))
        expandKey.addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(swipedExpand(_:))))
        expandKey.accessibilityCustomActions = [UIAccessibilityCustomAction(name: "收起键盘") { [weak self] _ in
            self?.expandHeld?()
            return true
        }]
        // not a globe, which the keys' own switch has
        switchKey.setImage(UIImage(systemName: "keyboard"), for: .normal)
        switchKey.accessibilityIdentifier = "switch-keyboard"
        switchKey.accessibilityLabel = "下一个键盘"
        switchKey.widthAnchor.constraint(equalToConstant: 36).isActive = true
        switchKey.isHidden = true
        notices.spacing = 12
        notices.alignment = .center
        notices.isHidden = true
        notices.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(noticeTap)))
        for (v, width) in [(petLead, petLeadWidth), (petTrail, petTrailWidth)] {
            width.isActive = true
            v.isHidden = true
        }
        tonesSaid.isAccessibilityElement = true
        tonesSaid.accessibilityTraits = .staticText
        tonesSaid.accessibilityIdentifier = "tones-said"
        tonesSaid.accessibilityLabel = "在键上划声调筛选"
        tonesSaid.isHidden = true
        tonesSaid.translatesAutoresizingMaskIntoConstraints = false
        line.insertSubview(tonesSaid, at: 0)
        // 形 where × stands: 联想 has nothing typed to give a code to
        [petLead, previousPage, scroll, nextPage, dropKey, auxKey, petTrail].forEach(line.addArrangedSubview)
        line.spacing = 4
        // the code gives way, not the syllables
        preedit.setContentHuggingPriority(.defaultLow - 1, for: .horizontal)
        codeScroll.setContentHuggingPriority(.defaultLow - 1, for: .horizontal)
        [codeScroll, syllables].forEach(codeLine.addArrangedSubview)
        let rows = UIStackView(arrangedSubviews: [codeLine, line])
        rows.axis = .vertical
        // ⌄ is the last, so it stays where it is as the others come and go
        content.addArrangedSubview(rows)
        content.addArrangedSubview(expandKey)
        let all = UIStackView(arrangedSubviews: [content, switchKey])
        all.spacing = 4
        for v in [all, list, notices] { v.translatesAutoresizingMaskIntoConstraints = false }
        addSubview(all)
        addSubview(notices)
        let sides = (leading: all.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
                     trailing: all.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4))
        self.sides = sides
        shows = all
        NSLayoutConstraint.activate([
            tonesSaid.leadingAnchor.constraint(equalTo: line.leadingAnchor),
            tonesSaid.topAnchor.constraint(equalTo: line.topAnchor),
            tonesSaid.bottomAnchor.constraint(equalTo: line.bottomAnchor),
            tonesSaid.widthAnchor.constraint(equalToConstant: 16),
            preedit.leadingAnchor.constraint(equalTo: codeScroll.contentLayoutGuide.leadingAnchor),
            preedit.trailingAnchor.constraint(equalTo: codeScroll.contentLayoutGuide.trailingAnchor),
            preedit.topAnchor.constraint(equalTo: codeScroll.contentLayoutGuide.topAnchor),
            preedit.bottomAnchor.constraint(equalTo: codeScroll.contentLayoutGuide.bottomAnchor),
            preedit.heightAnchor.constraint(equalTo: codeScroll.frameLayoutGuide.heightAnchor),
            preedit.widthAnchor.constraint(greaterThanOrEqualTo: codeScroll.frameLayoutGuide.widthAnchor),
            notices.leadingAnchor.constraint(equalTo: codeScroll.leadingAnchor, constant: 6),
            notices.trailingAnchor.constraint(lessThanOrEqualTo: codeLine.trailingAnchor),
            notices.centerYAnchor.constraint(equalTo: codeScroll.centerYAnchor),
            sides.leading, sides.trailing,
            all.topAnchor.constraint(equalTo: topAnchor),
            all.bottomAnchor.constraint(equalTo: bottomAnchor),
            preeditHeight,
            syllablesMost,
            list.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            list.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            list.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            list.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
        placeEnds()
        show(.empty)
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    /// The theme's colours by name and the ground under the bar and the room above it.
    func look(colors: [String: UInt32], ground: CALayer) {
        self.ground?.removeFromSuperlayer()
        self.ground = ground
        layer.insertSublayer(ground, at: 0)
        setNeedsLayout()
        // told with each scene, at a word's first letter too, just after its candidates were made; a colour the theme
        // has not is the system's
        let system = traitCollection.userInterfaceStyle
        guard colors != self.colors || system != lookedIn else { return }
        (self.colors, lookedIn) = (colors, system)
        #if DEBUG
        looks += 1
        #endif
        colorCode()
        syllables.pressed = color("keyPressHighlight") ?? .systemGray4
        switchKey.tintColor = color("candidateText") ?? tintColor
        for b in [previousPage, nextPage] { b.setTitleColor(color("candidateText") ?? tintColor, for: .normal) }
        tintIcons()
        // an offer stays up while day turns to night
        if notice != nil { showNotice() }
        show(shown)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let now = bounds.width - beside.left - beside.right - 4 - (switchKey.isHidden ? 0 : 40)
        if now != room, let endSlotIn {
            room = now
            endSlot = endSlotIn(now)
        }
        guard let ground else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        ground.frame.origin = CGPoint(x: 0, y: bounds.height - ground.frame.height)
        CATransaction.commit()
    }

    private func color(_ name: String) -> UIColor? { colors[name].map { UIColor(argb: $0) } }

    private func showNotice() {
        notices.arrangedSubviews.forEach { $0.removeFromSuperview() }
        notices.isHidden = notice == nil
        preedit.alpha = notice == nil ? 1 : 0
        // in the words' line they are beside the notice, not under it
        syllables.alpha = notice == nil || syllablesInWords ? 1 : 0
        guard let notice else { return }
        let said = UILabel()
        said.text = notice.text
        said.font = .systemFont(ofSize: 14)
        said.textColor = color("candidateText") ?? .label
        said.accessibilityIdentifier = "notice"
        // too long, the words are drawn smaller and then cut, not a button
        said.adjustsFontSizeToFitWidth = true
        said.minimumScaleFactor = 0.65
        said.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        notices.addArrangedSubview(said)
        for t in notice.taps {
            let line = UIView()
            line.backgroundColor = said.textColor.withAlphaComponent(0.4)
            line.widthAnchor.constraint(equalToConstant: 1).isActive = true
            line.heightAnchor.constraint(equalToConstant: 14).isActive = true
            notices.addArrangedSubview(line)
            let b = RowButton(type: .system, primaryAction: UIAction { _ in t.act() })
            b.setTitle(t.title, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 14)
            b.setTitleColor(color("barAction") ?? .tintColor, for: .normal)
            b.accessibilityIdentifier = t.id
            if let said = t.said { b.accessibilityLabel = said }
            b.heightAnchor.constraint(equalToConstant: 19).isActive = true
            notices.addArrangedSubview(b)
        }
    }

    private func codeWidth(_ text: String) -> CGFloat {
        text.size(withAttributes: [.font: preedit.font ?? .systemFont(ofSize: 13)]).width
    }

    // the nearest character edge of the row to [x], in its text's points
    private func edge(at x: CGFloat) -> Int { codeEdge(preedit.text ?? "", at: x, width: codeWidth) }

    // the cursor in sight of the code just told, a status from its start; a drag since is left alone
    private func reveal() {
        guard revealing, codeScroll.bounds.width > 0 else { return }
        revealing = false
        let seen = codeScroll.bounds.width, most = max(0, preedit.intrinsicContentSize.width - seen)
        guard most > 0, !isEmpty else { return codeScroll.contentOffset = .zero }
        let before = String((preedit.text ?? "").utf16.prefix(shown.aux.utf16.count + max(0, shown.cursor))) ?? ""
        let x = shown.cursor < 0 ? preedit.intrinsicContentSize.width : codeWidth(before)
        let was = codeScroll.contentOffset.x
        let to = codeScrollFor(x: Double(x), scroll: Double(was), seen: Double(seen)).map { CGFloat($0) } ?? was
        codeScroll.contentOffset = CGPoint(x: min(to, most), y: 0)
    }

    private func revealCursor() {
        revealing = true
        codeScroll.setNeedsLayout()
    }

    private func toEnd() { codeTapped?(UInt32(shown.preedit.unicodeScalars.count)) }

    // plain, it would take the look of the first letter shown before it: a listed syllable's
    private func showStatus() {
        preedit.attributedText = status.map { NSAttributedString(string: $0, attributes: [.foregroundColor: codeColor]) }
    }

    // the row's text: the pieces read other than as typed paler, its cursor the theme's, the syllable listed marked
    private func marked(_ s: Typing.Shown) -> NSAttributedString {
        let own = codeColor
        let text = NSMutableAttributedString(string: s.aux + s.code, attributes: [.foregroundColor: own])
        let comment = theme.bar.map { UIColor(argb: $0.plain.commentColor) } ?? own
        for place in s.corrected {
            let at = drawn(place, in: s)
            guard at.upperBound <= text.length else { continue }
            // the code is in the comments' colour already where the theme gives it none
            text.addAttribute(.foregroundColor, value: comment == own ? own.withAlphaComponent(own.cgColor.alpha * Self.paler) : comment, range: NSRange(at))
        }
        if s.cursor >= 0, let cursor = theme.shell?.cursor {
            text.addAttribute(.foregroundColor, value: UIColor(argb: cursor), range: NSRange(location: s.aux.utf16.count + s.cursor, length: 1))
        }
        guard s.codeSyllables.indices.contains(s.syllableListed) else { return text }
        let at = drawn(s.codeSyllables[s.syllableListed], in: s)
        guard at.upperBound <= text.length else { return text }
        text.addAttributes([.foregroundColor: color("genericActiveForeground") ?? .white,
                            .backgroundColor: color("genericActiveBackground") ?? .tintColor], range: NSRange(at))
        return text
    }

    private static let paler: CGFloat = 0.6

    // a syllable's places in the row, past the aux text and the cursor drawn
    private func drawn(_ place: ClosedRange<Int>, in s: Typing.Shown) -> Range<Int> {
        let at = { (p: Int) in s.aux.utf16.count + p + (0...p ~= s.cursor ? 1 : 0) }
        return at(place.lowerBound)..<at(place.upperBound) + 1
    }

    /// Each syllable on its own to a screen reader, then the way back to the whole.
    func syllablesRead(_ s: Typing.Shown) -> [Any]? {
        guard !isEmpty, !s.codeSyllables.isEmpty else { return nil }
        let row = s.aux + s.code
        let before = { (n: Int) in self.codeWidth(String(row.utf16.prefix(n)) ?? "") }
        // the end: the place past the code, or with syllables beside it the last letter's right half ([tapCode])
        let ends = preedit.pastEnd > 0 ? preedit.bounds.width - preedit.pastEnd
            : (before(row.utf16.count - 1) + before(row.utf16.count)) / 2
        let toWhole = grown && (preedit.pastEnd > 0 || syllablesBeside)
        var all: [Any] = s.codeSyllables.enumerated().map { i, place in
            let said = String(s.preedit.utf16.prefix(place.upperBound + 1).dropFirst(place.lowerBound)) ?? ""
            let points = String(s.preedit.utf16.prefix(place.upperBound + 1))?.unicodeScalars.count ?? 0
            let one = CodeElement(accessibilityContainer: preedit)
            one.accessibilityLabel = "\(said)，第 \(i + 1) 个音节，共 \(s.codeSyllables.count) 个"
            one.accessibilityTraits = i == s.syllableListed ? [.button, .selected] : .button
            let at = drawn(place, in: s)
            let left = before(at.lowerBound)
            let right = toWhole ? min(ends, before(at.upperBound)) : before(at.upperBound)
            one.accessibilityFrameInContainerSpace = CGRect(x: left, y: 0, width: max(1, right - left),
                                                            height: preedit.bounds.height)
            one.act = { [weak self] in
                self?.touched = true
                self?.syllableTapped?(UInt32(points))
            }
            return one
        }
        if toWhole {
            let end = CodeElement(accessibilityContainer: preedit)
            end.accessibilityLabel = "整句"
            end.accessibilityTraits = .button
            end.accessibilityFrameInContainerSpace = CGRect(x: ends, y: 0, width: preedit.bounds.width - ends,
                                                            height: preedit.bounds.height)
            end.act = { [weak self] in
                self?.touched = true
                self?.toEnd()
            }
            all.append(end)
        }
        return all
    }

    private func codeAt(_ x: CGFloat) -> UInt32? {
        guard !shown.preedit.isEmpty, !isEmpty else { return nil }
        let aux = shown.aux.utf16.count
        return codeTapAt(offset: UInt32(edge(at: x)), cursor: Int32(shown.cursor < 0 ? -1 : aux + shown.cursor),
                         aux: UInt32(aux), preedit: shown.preedit)
    }

    @objc private func noticeTap() { tapNotice() }

    /// A tap on a notice that offers nothing puts it away, as Android's.
    func tapNotice() {
        if notice?.taps.isEmpty == true { noticeTapped?() }
    }

    @objc private func codeTap(_ g: UITapGestureRecognizer) { tapCode(atX: g.location(in: preedit).x) }

    @objc private func codeHold(_ g: UILongPressGestureRecognizer) { holdCode(g.state, atX: g.location(in: preedit).x) }

    /// A tap at [x] in the code row's points.
    func tapCode(atX x: CGFloat) {
        guard let at = codeAt(x) else { return }
        // with no room past the end, the last letter's right half is the end
        let past = x > codeWidth(preedit.text ?? "")
            || syllablesBeside && Int(at) == shown.preedit.unicodeScalars.count
        touched = true
        grow(true)
        if past { toEnd() } else { syllableTapped?(at) }
    }

    /// A finger held on the code row at [x], as a long press's [state] tells it.
    func holdCode(_ state: UIGestureRecognizer.State, atX x: CGFloat) {
        switch state {
        case .began:
            guard codeAt(0) != nil else { return }
            holding = true
            heldAt = nil
            grow(true)
            held(x)
        case .changed where holding: held(x)
        case .ended, .cancelled, .failed: lift()
        default: break
        }
    }

    // the cursor to the edge under the finger, each step felt; the magnifier follows
    private func held(_ x: CGFloat) {
        heldX = x - codeScroll.contentOffset.x
        guard let at = codeAt(x) else { return }
        if at != heldAt {
            if heldAt != nil { codeStepped?() }
            heldAt = at
            codeTapped?(at)
        }
        magnify()
    }

    private func lift() {
        holding = false
        magnifier.removeFromSuperview()
    }

    private func magnify() {
        guard holding, let host = magnifierHost else { return }
        let code = shown.preedit
        let units = shown.cursor < 0 ? code.utf16.count : shown.cursor
        let cursor = String(code.utf16.prefix(units)).map { $0.unicodeScalars.count } ?? 0
        let around = codeMagnified(code: code, cursor: UInt32(cursor))
        let text = NSMutableAttributedString(string: around.first ?? "")
        text.append(NSAttributedString(string: "|", attributes: [.foregroundColor: color("accentKey") ?? UIColor.tintColor]))
        text.append(NSAttributedString(string: around.last ?? ""))
        magnifier.attributedText = text
        magnifier.textColor = color("popupText") ?? .label
        magnifier.backgroundColor = color("popupBackground") ?? .secondarySystemBackground
        if magnifier.superview !== host { host.addSubview(magnifier) }
        host.bringSubviewToFront(magnifier)
        var size = magnifier.intrinsicContentSize
        size = CGSize(width: size.width + 24, height: size.height + 12)
        let row = codeScroll.convert(codeScroll.bounds, to: host)
        let x = row.minX + heldX
        let at = codeMagnifierAt(x: Double(x), own: [Double(size.width), Double(size.height)],
                                 row: [Double(row.minY), Double(row.maxY)], roomTop: 0,
                                 width: Double(host.bounds.width), gap: 8)
        magnifier.frame = CGRect(x: CGFloat(at[0]), y: CGFloat(at[1]), width: size.width, height: size.height)
    }

    private func grow(_ on: Bool) {
        guard on != grown else { return }
        grown = on
        let size = codeRowEnlargedSize()
        preedit.font = .systemFont(ofSize: on ? 13 * CGFloat(size[1]) : 13)
        spaceEnd()
        codeGrown?(on)
    }

    // room past the end to tap the whole input back: a long code would leave none. None before syllables beside it, which
    // it would push away
    private func spaceEnd() {
        preedit.pastEnd = grown && !syllablesBeside ? 48 : 0
        revealCursor()
    }

    private var syllablesBeside: Bool { !syllablesInWords && !syllables.isHidden }

    func candidate(_ i: Int) -> String? {
        shown.candidates.indices.contains(i) ? shown.candidates[i] : nil
    }

    func show(_ s: Typing.Shown) {
        shown = s
        // Unicode input waiting for its code has the hint alone
        isEmpty = s.preedit.isEmpty && s.candidates.isEmpty && s.aux.isEmpty
        if isEmpty { showStatus() } else { preedit.attributedText = marked(s) }
        syllables.show(holdsSyllables && !s.preedit.isEmpty ? s.syllables : [], id: s.syllablesId, said: s.syllablesSaid)
        spaceEnd()
        grow(codeRowEnlarged(was: grown, touched: touched || holding, empty: s.preedit.isEmpty, cursor: Int32(s.cursor)))
        touched = false
        if s.preedit.isEmpty, holding { lift() }
        magnify()
        preedit.read = { [weak self] in self.flatMap { $0.syllablesRead($0.shown) } }
        showPageKeys()
        lit = s.leadIn > 0 ? -1 : s.lead
        relight?.invalidate()
        relight = s.leadIn > 0 && s.lead >= 0 ? KeyClock.after(s.leadIn) { [weak self] in self?.light() } : nil
        showWords(room: wordsRoom)
        scroll.contentOffset = .zero
        changed?()
    }

    // 空格上屏联想词's first moments over: the one space now commits is drawn as the first
    private func light() {
        (shown.leadIn, lit) = (0, shown.lead)
        face(lit)?.relook(look(of: lit, in: shown))
    }

    private func look(of i: Int, in s: Typing.Shown, first: Bool? = nil) -> CandidateFace.Look {
        let labels = theme.bar?.labels ?? []
        var look = wordLook(first: first ?? (i == lit), label: labels.indices.contains(i) ? labels[i] : "")
        // the mark comes to words already there: its room from the start, so that none moves under a finger
        if i == s.lead { look.padding = wordLook(first: true).padding }
        if spaced, i < s.hints.count, !s.hints[i].isEmpty { look.padding[1] = 0 }
        return look
    }

    /// The words' room as the row will be laid out: what stands beside them is shown or hidden already.
    private var wordsRoom: CGFloat {
        guard bounds.width > 0 else { return 0 }
        let beside: [(UIView, CGFloat)] = [(petLead, petLeadWidth.constant), (previousPage, 30), (nextPage, 30), (dropKey, Self.sideKey),
                                           (auxKey, Self.sideKey), (petTrail, petTrailWidth.constant)]
        let taken = beside.reduce(0) { $0 + ($1.0.isHidden ? 0 : $1.1 + line.spacing) }
            + (syllablesInWords && !syllables.isHidden ? syllables.bounds.width + line.spacing : 0)
        let ends = (expandKey.isHidden ? 0 : endSlot) + (switchKey.isHidden ? 0 : 40)
        return max(0, bounds.width - self.beside.left - self.beside.right - 8 - ends - taken)
    }

    // laid out at another width than the words were cut and placed for
    private func wordsLaidOut() {
        let now = scroll.bounds.width, narrower = min(now, laidFor)
        guard abs(now - laidFor) > 0.5, !shown.candidates.isEmpty else { return }
        if english(shown) || longest > CGFloat(barWordRoom(bar: Double(narrower), aside: 0)) {
            showWords(room: now)
        } else {
            laidFor = now
        }
    }

    // the word cut where, longer than its share of the [room], it would push the rest off the bar
    private func cut(_ text: String, _ words: CandidateWords, beside: CGFloat, room: CGFloat) -> CandidateWords {
        let aside = Double(beside + words.labelWidth), room = Double(room)
        let own = words.wordWidth
        longest = max(longest, own + beside + words.labelWidth)
        guard room > 0, Double(own) > barWordRoom(bar: room, aside: aside) else { return words }
        var plain = words.look
        (plain.label, plain.padding) = ("", [0, 0])
        let dots = CandidateWords("…", readings: [], look: plain).width
        return barCutAt(word: text, bar: room, aside: aside, ellipsis: Double(dots), starts: words.starts).map { words.cut(Int($0)) } ?? words
    }

    private func showWords(room: CGFloat) {
        let s = shown
        (laidFor, longest) = (room, 0)
        list.arrangedSubviews.forEach { $0.removeFromSuperview() }
        list.spacing = spaced ? CGFloat(theme.bar?.gap ?? 0) : 14
        // 候选栏最多显示几个词: each candidate, with its hint, at least the bar's width over it less the gap after it,
        // as Auto Layout keeps it while the page keys and × come and go or the screen turns
        let count = barMost(stored: style.barCount), most = CGFloat(count), places = english(s)
        let share = { (from: NSLayoutXAxisAnchor, to: NSLayoutXAxisAnchor) in
            guard most > 0, !places else { return }
            from.anchorWithOffset(to: to).constraint(greaterThanOrEqualTo: self.scroll.frameLayoutGuide.widthAnchor,
                                                     multiplier: 1 / most, constant: -self.list.spacing).isActive = true
        }
        var faces: [CandidateFace] = []
        for (i, c) in s.candidates.enumerated() {
            let look = look(of: i, in: s)
            let hint = i < s.hints.count && !s.hints[i].isEmpty ? UILabel() : nil
            if let hint {
                hint.text = s.hints[i]
                hint.font = .systemFont(ofSize: Self.hintSize)
                hint.textColor = look.readingColor
                hint.accessibilityIdentifier = "hint-\(i)"
                // the candidate widens, the hint stays beside it
                hint.setContentHuggingPriority(.required, for: .horizontal)
            }
            let beside = hint.map { Self.hintGap + $0.intrinsicContentSize.width } ?? 0
            let whole = CandidateWords(c, readings: i < s.readings.count ? s.readings[i] : [], look: look)
            // the first, and the one space commits, whole: drawn smaller where the bar is too narrow
            let kept = i == 0 || i == s.lead
            let b = CandidateFace(kept ? whole : cut(c, whole, beside: beside, room: room), said: c)
            b.accessibilityIdentifier = "cand-\(i)"
            b.addAction(UIAction { [weak self] _ in self?.picked?(i, c) }, for: .touchUpInside)
            b.tag = i
            b.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(pressed(_:))))
            b.accessibilityCustomActions = [UIAccessibilityCustomAction(name: CandidateMenu.action) { [weak self] _ in
                self?.held?(i, c)
                return true
            }]
            list.addArrangedSubview(b)
            faces.append(b)
            if kept {
                let most = b.widthAnchor.constraint(lessThanOrEqualTo: scroll.frameLayoutGuide.widthAnchor, constant: -beside)
                // the row has no width before its first layout
                most.priority = .required - 1
                most.isActive = true
            }
            if i == s.lead, i != lit {
                // the marked word's font may be another
                let marked = CandidateWords(c, readings: i < s.readings.count ? s.readings[i] : [], look: self.look(of: i, in: s, first: true)).width
                let least = b.widthAnchor.constraint(greaterThanOrEqualToConstant: max(marked, whole.width))
                least.priority = .required - 2
                least.isActive = true
            }
            if let hint {
                list.addArrangedSubview(hint)
                list.setCustomSpacing(Self.hintGap, after: b)
                if spaced {
                    let past = wordLook(first: i == s.lead).padding[1]
                    b.reach = beside + past
                    list.setCustomSpacing(list.spacing + past, after: hint)
                }
                share(b.leadingAnchor, hint.trailingAnchor)
            } else {
                share(b.leadingAnchor, b.trailingAnchor)
            }
        }
        guard places, room > 0 else { return }
        let px = traitCollection.displayScale
        let widths = barEnglishWidths(width: Int32(room * px), gap: Int32((list.spacing * px).rounded(.up)), most: count,
                                      wanted: faces.map { Int32(($0.intrinsicContentSize.width * px).rounded(.up)) })
        for (face, w) in zip(faces, widths) {
            let own = face.widthAnchor.constraint(equalToConstant: CGFloat(w) / px)
            // till the row is laid out at the width it was placed for
            own.priority = .required - 1
            own.isActive = true
        }
    }

    /// What keeps candidates of variables current, and what the [index]th of the page says now.
    var live: (variables: LiveVariables, now: (_ index: Int) -> String?)?

    // those in sight said as they are now, each in its room
    private func tellLive() {
        guard let live else { return }
        let hidden = alone || header != nil
        let clock = LiveVariables.clock()
        // the scroll's layout comes before that of the faces in it, whose frames tell which are in sight
        if !hidden, !shown.live.isEmpty { list.layoutIfNeeded() }
        let words = hidden || shown.live.isEmpty ? [] : shown.live.filter { w in
            guard let f = face(Int(w.index)) else { return false }
            return f.frame.width > 0 && f.frame.maxX > scroll.contentOffset.x && f.frame.minX < scroll.contentOffset.x + scroll.bounds.width
        }
        for w in words {
            let i = Int(w.index)
            guard let f = face(i), let text = live.now(i), text != f.accessibilityLabel else { continue }
            let whole = CandidateWords(text, readings: [], look: f.look)
            let hint = i < shown.hints.count && !shown.hints[i].isEmpty ? shown.hints[i] : nil
            let beside = hint.map { Self.hintGap + ($0 as NSString).size(withAttributes: [.font: UIFont.systemFont(ofSize: Self.hintSize)]).width } ?? 0
            f.turn(i == 0 || i == shown.lead ? whole : cut(text, whole, beside: beside, room: laidFor), said: text)
        }
        live.variables.show("bar", words.map(\.template), clock: clock) { [weak self] in self?.tellLive() }
    }

    private func face(_ i: Int) -> CandidateFace? {
        list.arrangedSubviews.lazy.compactMap { $0 as? CandidateFace }.first { $0.tag == i }
    }

    private static let hintSize: CGFloat = 13, hintGap: CGFloat = 4

    private func english(_ s: Typing.Shown) -> Bool { inEnglish() && !s.quick }

    /// The first candidate of its page that ends past the words' edge, which ⌄'s list goes on from; the page's count where
    /// all are in view.
    var firstOutOfView: Int {
        layoutIfNeeded()
        let edge = scroll.contentOffset.x + scroll.bounds.width + 0.5
        let faces = list.arrangedSubviews.compactMap { $0 as? CandidateFace }
        // one wider than the bar is the bar's
        return max(1, faces.firstIndex { $0.frame.maxX > edge } ?? faces.count)
    }

    private func placeSyllables() {
        syllablesMost.isActive = false
        if syllablesInWords, let next = line.arrangedSubviews.firstIndex(of: nextPage) {
            line.insertArrangedSubview(syllables, at: next)
        } else {
            codeLine.addArrangedSubview(syllables)
        }
        let share = syllablesInWords ? SyllableStrip.mostShareOfWords : SyllableStrip.mostShare
        syllablesMost = syllables.widthAnchor.constraint(lessThanOrEqualTo: codeLine.widthAnchor, multiplier: share)
        syllablesMost.isActive = true
        spaceEnd()
    }

    private func showPageKeys() {
        previousPage.isHidden = !shown.hasPreviousPage || expanded
        nextPage.isHidden = !shown.hasNextPage || expanded
        dropKey.isHidden = !shown.predicting || shown.candidates.isEmpty || expanded
        auxKey.isHidden = !shown.auxCodeOffered || expanded
        showTonesSaid()
        auxChip.backgroundColor = shown.auxCodeOn ? color("accentKey") ?? .systemBlue : color("altKey") ?? .systemGray4
        auxChip.textColor = shown.auxCodeOn ? color("accentKeyText") ?? .white : color("altKeyText") ?? .label
        auxKey.accessibilityLabel = shown.auxCodeOn ? "辅助码，已开" : "辅助码"
        expandKey.isHidden = shown.candidates.isEmpty
        // its place kept with one page, so × and it do not move; the marks 1 offers are one page, maybe wider than the bar
        let marksPast = shown.predicting && !KeyboardViewController.barMarks.words.isEmpty && firstOutOfView < shown.candidates.count
        expandKey.alpha = shown.hasPreviousPage || shown.hasNextPage || expanded || marksPast ? 1 : 0
    }

    /// Again as 筛选方式 changes, nothing else on the bar changed.
    func showTonesSaid() {
        tonesSaid.isHidden = shown.preedit.isEmpty || shown.predicting || expanded || !tonesDrawn()
    }

    private func showExpandKey() {
        let icon = expanded ? "candidates-collapse" : "candidates-expand"
        let side = iconSide(icon, cell: endSlot)
        expandKey.setImage(self.icon(icon, side: side), for: .normal)
        expandKey.accessibilityLabel = expanded ? "隐藏候选词列表" : "展开候选词列表"
    }

    /// VoiceOver to the notice's 撤销, which says what it takes back.
    func focusUndo() {
        guard let b = notices.arrangedSubviews.last as? UIButton else { return }
        b.accessibilityLabel = [notice?.text, b.currentTitle].compactMap { $0 }.joined(separator: "，")
        UIAccessibility.post(notification: .layoutChanged, argument: b)
    }

    @objc private func heldExpand(_ g: UILongPressGestureRecognizer) {
        if g.state == .began { expandHeld?() }
    }

    // down by the bar's height and more down than across, as Android's and HarmonyOS's; the pan has taken the touch from the
    // button, so any other finger lifted on it is a tap that slipped
    @objc private func swipedExpand(_ g: UIPanGestureRecognizer) {
        guard g.state == .ended else { return }
        let moved = g.translation(in: self)
        if moved.y >= lineHeight, moved.y > abs(moved.x) {
            expandHeld?()
        } else if expandKey.bounds.contains(g.location(in: expandKey)) {
            expand?()
        }
    }

    @objc private func pressed(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let i = g.view?.tag, shown.candidates.indices.contains(i) else { return }
        held?(i, shown.candidates[i])
    }
}

/// A row wider than the bar, dragged along.
private final class RowScroll: UIScrollView {
    var laidOut: () -> Void = {}

    override init(frame: CGRect) {
        super.init(frame: frame)
        showsHorizontalScrollIndicator = false
        if #available(iOS 26, *) {
            // the edge blur of iOS 26 covers a bar this low whole
            for e in [topEdgeEffect, bottomEdgeEffect, leftEdgeEffect, rightEdgeEffect] { e.isHidden = true }
        }
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        laidOut()
    }
}

/// A button of the code row, lower than a finger: taken a little past its edges.
private final class RowButton: UIButton {
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        bounds.insetBy(dx: -7, dy: -6).contains(point)
    }
}

/// A notice's words and its button, whose touch reaches past the row: the toolbar's buttons are right under it.
private final class NoticeRow: UIStackView {
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        super.point(inside: point, with: event)
            || arrangedSubviews.contains { $0 is RowButton && $0.point(inside: convert(point, to: $0), with: event) }
    }
}

/// The code row: a screen reader's double tap is not a tap at its middle (that would move the cursor, go back to a
/// pick and grow the row); the space bar and the arrows move its cursor.
private final class CodeLabel: UILabel {
    /// Kept free after the text, for a tap past the end.
    var pastEnd: CGFloat = 0 { didSet { setNeedsDisplay() } }
    /// Its syllables for a screen reader, nil for the row as one.
    var read: () -> [Any]? = { nil }

    override func accessibilityActivate() -> Bool { true }

    override var accessibilityElements: [Any]? {
        get { UIAccessibility.isVoiceOverRunning ? read() : nil }
        set {}
    }

    override var isAccessibilityElement: Bool {
        get { accessibilityElements == nil && super.isAccessibilityElement }
        set { super.isAccessibilityElement = newValue }
    }

    override func drawText(in rect: CGRect) {
        super.drawText(in: rect.inset(by: UIEdgeInsets(top: 0, left: 0, bottom: 0, right: pastEnd)))
    }

    override var intrinsicContentSize: CGSize {
        let own = super.intrinsicContentSize
        return CGSize(width: own.width + pastEnd, height: own.height)
    }
}

private final class CodeElement: UIAccessibilityElement {
    var act: () -> Void = {}

    override func accessibilityActivate() -> Bool {
        act()
        return true
    }
}
