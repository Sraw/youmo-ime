import SwiftUI

/// 布局: Android's 外观 → 布局. Layouts are made on the web page.
struct LayoutsView: View {
    @ObservedObject private var model = LayoutModel.shared
    @Environment(\.colorScheme) private var scheme
    @State private var importing = false
    @State private var shown: LayoutCard?

    private static let maker = URL(string: "https://sraw.github.io/youmo-ime/theme-maker/layout/")!

    var body: some View {
        List {
            if let shown {
                Section(shown.name) {
                    LayoutPreview(board: shown.id, text: shown.text, dark: scheme == .dark)
                        .aspectRatio(ThemeDrawing.size.width / ThemeDrawing.size.height, contentMode: .fit)
                        // turned, a whole row's width would fill the screen
                        .frame(maxWidth: ThemeDrawing.size.width + 40)
                        .frame(maxWidth: .infinity)
                        .listRowInsets(EdgeInsets())
                        .accessibilityIdentifier("layoutPreview")
                }
            }
            Section {
                Button("导入布局文件") { importing = true }.accessibilityIdentifier("importLayout")
                Link("在网页上做布局", destination: Self.maker)
            }
            section("字母键盘", "")
            section("数字键盘", "number")
            section("符号面板", "symbols")
        }
        .navigationTitle("布局")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { model.refresh() }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
            if case let .success(url) = result { model.open(url) }
        }
        .modifier(LayoutQuestions(outside: false))
    }

    private func section(_ title: String, _ panel: String) -> some View {
        Section(title) { ForEach(model.cards.filter { $0.panel == panel }, id: \.id) { row($0) } }
    }

    private func row(_ c: LayoutCard) -> some View {
        HStack(spacing: 12) {
            Button { shown = shown?.id == c.id ? nil : c } label: {
                HStack(spacing: 12) {
                    LayoutThumbnail(cells: c.cells).frame(width: 78, height: 46)
                    SettingLabel(title: c.name, summary: c.used)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .disabled(c.cells.isEmpty)
            .accessibilityIdentifier("layout-\(c.id)")
            if !c.action.isEmpty {
                Button(c.action) { model.use(c) }.font(.footnote).foregroundStyle(.tint).accessibilityIdentifier("layout-use-\(c.id)")
            }
            if c.own {
                Menu {
                    Button("信息") { model.info(c.id) }
                    if c.text != nil { Button("导出") { model.export(c) } }
                    Button("删除", role: .destructive) {
                        shown = nil
                        model.askDelete(c.id)
                    }
                } label: {
                    Image(systemName: "ellipsis.circle").accessibilityLabel("更多")
                }
                .accessibilityIdentifier("layout-more-\(c.id)")
            }
        }
        .buttonStyle(.plain)
    }
}

/// The keys' places, small.
private struct LayoutThumbnail: View {
    let cells: [LayoutCell]

    var body: some View {
        Canvas { at, size in
            for c in cells {
                let box = CGRect(x: c.left * size.width, y: c.top * size.height, width: (c.right - c.left) * size.width,
                                 height: (c.bottom - c.top) * size.height).insetBy(dx: 0.75, dy: 0.75)
                guard box.width > 0, box.height > 0 else { continue }
                let strength = ["letter": 0.25, "space": 0.25, "enter": 0.8][c.kind] ?? 0.5
                at.fill(Path(roundedRect: box, cornerRadius: 1.5), with: .color(.accentColor.opacity(strength)))
            }
        }
        .accessibilityHidden(true)
    }
}

/// A layout in the theme shown now, as the keyboard draws it: the user's own [text], or the app's [board].
private struct LayoutPreview: UIViewRepresentable {
    let board: String
    let text: String?
    let dark: Bool

    final class Keys: UIView {
        let keys = CALayer()

        override func layoutSubviews() {
            super.layoutSubviews()
            let k = bounds.width / ThemeDrawing.size.width
            keys.setAffineTransform(CGAffineTransform(scaleX: k, y: k))
        }
    }

    func makeUIView(context: Context) -> Keys {
        let v = Keys()
        v.keys.anchorPoint = .zero
        v.keys.bounds = CGRect(origin: .zero, size: ThemeDrawing.size)
        v.layer.addSublayer(v.keys)
        v.isUserInteractionEnabled = false
        v.clipsToBounds = true
        return v
    }

    func updateUIView(_ view: Keys, context: Context) {
        view.keys.sublayers = nil
        guard let source = ThemeSource.shown(systemDark: dark, packs: ThemeDrawing.packs) else { return }
        do {
            let drawing = ThemeDrawing(source)
            if let text {
                try drawing.draw(userSceneLayout(text: text), to: view.keys)
            } else {
                try drawing.draw(board, to: view.keys)
            }
        } catch {
            Shared.log.error("layout preview: \(String(describing: error), privacy: .private)")
        }
    }
}

/// What is asked and said of a layout (an import's questions, 用在…, the deletion's, what was done): on 布局, or [outside] on the first page, where another app's file comes to.
struct LayoutQuestions: ViewModifier {
    let outside: Bool
    @ObservedObject private var model = LayoutModel.shared

    func body(content: Content) -> some View {
        content
            .sheet(item: Binding(get: { here ? model.opened.map(Asked.init) : nil }, set: { _ in }), onDismiss: {
                // the next question only once this one's sheet has gone: two at a time are not shown
                if let o = model.taken { model.save(o) }
            }) { LayoutImportSheet(opened: $0.opened) }
            .alert("布局", isPresented: Binding(get: { yesOrNo != nil && here }, set: { _ in }), presenting: yesOrNo) { a in
                Button("用") {
                    model.asking = nil
                    if a.ask.one { model.ticked(a, Set(a.ask.slots.map(\.id))) } else { model.usePanel(a.ask.panel, a.id) }
                }
                Button("先不用", role: .cancel) { model.asking = nil }
            } message: { Text($0.ask.title) }
            .sheet(isPresented: Binding(get: { model.asking != nil && yesOrNo == nil && here }, set: { if !$0 { model.asking = nil } })) {
                if let a = model.asking { LayoutUses(asking: a) }
            }
            .alert("删除布局", isPresented: Binding(get: { model.deleting != nil && here }, set: { _ in })) {
                Button("删除", role: .destructive) {
                    if let d = model.deleting { model.delete(d.id) }
                    model.deleting = nil
                }
                Button("取消", role: .cancel) { model.deleting = nil }
            } message: { Text(model.deleting?.said ?? "") }
            .alert(model.message?.title ?? "", isPresented: Binding(get: { model.message != nil && here }, set: { if !$0 { model.message = nil } })) {
                Button("好") {}
            } message: { Text(model.message?.said ?? "") }
            .sheet(isPresented: Binding(get: { model.exported != nil && here }, set: { if !$0 { model.exported = nil } })) {
                if let url = model.exported { ShareSheet(url: url) }
            }
            .onAppear { model.pages += outside ? 0 : 1 }
            .onDisappear { model.pages -= outside ? 0 : 1 }
    }

    private struct Asked: Identifiable {
        let opened: (bytes: Data, said: LayoutOpened)
        var id: Data { opened.bytes }
    }

    // both are there while the page is over the first one: the page alone asks then
    private var here: Bool { outside == (model.pages == 0) }

    private var yesOrNo: LayoutModel.Asking? { model.asking.flatMap { $0.ask.one || !$0.ask.panel.isEmpty ? $0 : nil } }
}

/// The question of an import, with the layout's picture as Android's.
private struct LayoutImportSheet: View {
    let opened: (bytes: Data, said: LayoutOpened)
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Pages {
            Form {
                Section {
                    LayoutPreview(board: opened.said.id, text: String(decoding: opened.bytes, as: UTF8.self), dark: scheme == .dark)
                        .aspectRatio(ThemeDrawing.size.width / ThemeDrawing.size.height, contentMode: .fit)
                        .clipShape(RoundedRectangle(cornerRadius: 8))
                        .frame(maxWidth: ThemeDrawing.size.width)
                        .frame(maxWidth: .infinity)
                        .accessibilityElement()
                        .accessibilityLabel("键盘预览")
                        .accessibilityIdentifier("layoutPicture")
                }
                Section {
                    // here whole: a title is one line
                    Text(opened.said.title).font(.headline)
                    if !opened.said.said.isEmpty { Text(opened.said.said).accessibilityIdentifier("layoutSaid") }
                }
            }
            .navigationTitle("导入布局")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { LayoutModel.shared.opened = nil } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("导入") {
                        LayoutModel.shared.taken = opened
                        LayoutModel.shared.opened = nil
                    }
                    .accessibilityIdentifier("layoutImport")
                }
            }
        }
        // its buttons alone answer it
        .interactiveDismissDisabled()
    }
}

private struct LayoutUses: View {
    let asking: LayoutModel.Asking
    @State private var on: Set<String>
    @Environment(\.dismiss) private var dismiss

    init(asking: LayoutModel.Asking) {
        self.asking = asking
        _on = State(initialValue: Set(asking.ask.slots.filter(\.on).map(\.id)))
    }

    var body: some View {
        Pages {
            List(asking.ask.slots, id: \.id) { s in
                Toggle(isOn: Binding(get: { on.contains(s.id) }, set: { if $0 { on.insert(s.id) } else { on.remove(s.id) } })) {
                    Text(s.name)
                    if !s.refused.isEmpty { Text(s.refused).font(.footnote).foregroundStyle(.secondary) }
                }
                    .disabled(!s.refused.isEmpty)
                    .accessibilityIdentifier("layout-slot-\(s.id)")
            }
            .navigationTitle(asking.ask.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(asking.imported ? "先不用" : "取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(asking.imported ? "用" : "确定") {
                        LayoutModel.shared.ticked(asking, on)
                        dismiss()
                    }
                    .accessibilityIdentifier("layout-slots-done")
                }
            }
        }
        .halfSheet()
    }
}

/// An input method's 键盘, its user's layouts too; nothing where there is nothing to choose.
struct KeyboardChoice: ViewModifier {
    let im: String
    @Binding var state: Choices

    enum Choices {
        case nothing, these(LayoutChoices), failed(String)
    }

    /// The section, in the page's form; the page reads for it, as a section not there never appears.
    struct Row: View {
        let im: String
        @Binding var state: Choices
        private static let searched = [InputMethod.pinyin: "pinyin_keyboard", InputMethod.shuangpin: "shuangpin_keyboard",
                                       InputMethod.english: "english_keyboard"]

        var body: some View {
            switch state {
            case .nothing: EmptyView()
            case .failed(let problem): Section { SettingLabel(title: "键盘", summary: problem) }
            case .these(let all):
                Section {
                    Picker(selection: Binding(get: { all.now }, set: { read(im, choose: $0, into: $state) })) {
                        ForEach(all.choices, id: \.value) { Text($0.name).tag($0.value) }
                    } label: {
                        SettingLabel(title: "键盘", summary: im == InputMethod.pinyin ? "屏幕上打拼音用的键盘" : "")
                    }
                    .pickedOnItsPage()
                    .accessibilityIdentifier(im == InputMethod.pinyin ? "setting-\(Shared.pinyinKeyboardKey)" : "keyboard-\(im)")
                    .searched(Self.searched[im] ?? "table_keyboard_layout")
                }
            }
        }
    }

    func body(content: Content) -> some View {
        content.onAppear { read(im, into: $state) }
    }
}

private func read(_ im: String, choose value: String? = nil, into state: Binding<KeyboardChoice.Choices>) {
    LayoutModel.shared.keyboards(im, choose: value) { r in
        switch r {
        case .success(let all): state.wrappedValue = all.map(KeyboardChoice.Choices.these) ?? .nothing
        case .failure(let e): state.wrappedValue = .failed(PackImport.said(e))
        }
    }
}

/// On the app's first page: a layout that crashed the keyboard, said once.
struct LayoutNotices: ViewModifier {
    @ObservedObject private var model = LayoutModel.shared
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content
            .onAppear {
                model.lookForEnded()
                #if DEBUG
                // the tests' path past the picker: `-importLayout <file>`, asked about on 布局's page
                if let path = UserDefaults.standard.string(forKey: "importLayout") { model.open(URL(fileURLWithPath: path)) }
                #endif
            }
            .changed(phase) { p in if p == .active { model.lookForEnded() } }
            .alert("布局", isPresented: Binding(get: { model.ended != nil }, set: { _ in })) {
                Button("好") { model.settleEnded() }
            } message: { Text(model.ended?.said ?? "") }
    }
}
