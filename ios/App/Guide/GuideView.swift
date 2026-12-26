import SwiftUI

/// The first-run guide and the versions' intros over the first page.
struct GuideView: View {
    let tried: Bool
    @ObservedObject private var model = GuideModel.shared
    @ObservedObject private var backup = BackupModel.shared
    @State private var never = Shared.settings?.bool(forKey: GuideKeys.never) ?? false

    var body: some View {
        let pages = model.pages
        GuidePager(pages: pages, page: model.page, skip: skip, busy: model.restoring, go: { model.go(to: $0) }, skipped: { model.skip() }, end: { model.end() }) {
            switch model.page {
            case "welcome": welcome
            case "enable": GuideEnable(tried: tried)
            default: GuideMethods()
            }
        } above: {
            if let version = model.version { Text("\(version) 新功能").font(.footnote).foregroundStyle(.secondary) }
        } below: {
            if model.restoring { ProgressView().accessibilityIdentifier("guide-restoring") }
            if model.shown != .full {
                Toggle("以后不再显示", isOn: $never)
                    .changed(never) { Shared.settings?.set($0, forKey: GuideKeys.never) }
                    .accessibilityIdentifier("guide-never")
            } else if model.page == pages.last, !tried {
                Text("没添加键盘的话，现在还用不了").font(.footnote).foregroundStyle(.red).accessibilityIdentifier("guide-not-ready")
            }
        }
        .onAppear { if backup.busy { model.restore(running: true) } }
        .changed(backup.busy) { model.restore(running: $0) }
    }

    private var skip: String? {
        switch model.page {
        case "welcome": return "跳过引导"
        case "enable": return tried ? nil : "跳过"
        case "ims": return "跳过"
        default: return "跳过介绍"
        }
    }

    private var welcome: some View {
        VStack(alignment: .leading, spacing: 16) {
            if let icon = UIImage(named: "AppIcon60x60") {
                Image(uiImage: icon).resizable().frame(width: 72, height: 72)
                    .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .accessibilityHidden(true)
            }
            GuideTitle(GuidePages.title("welcome"))
            Text("离线使用，不联网。\n词典和模型都在 App 里，不用另外下载。\n接下来两步：添加键盘、选中文输入法。")
        }
    }
}

enum GuidePages {
    static func title(_ page: String) -> String {
        switch page {
        case "welcome": return "欢迎使用幽默输入法"
        case "enable": return "添加键盘"
        case "ims": return "选中文输入法"
        default: return said(page)?.title ?? ""
        }
    }

    static func said(_ page: String) -> GuideSaid? {
        guard page.hasPrefix(GuideModel.feature) else { return nil }
        return guideSaid(ids: [String(page.dropFirst(GuideModel.feature.count))], english: false).first
    }
}

struct GuideTitle: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View { Text(text).font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader) }
}

/// Pages turned by the buttons at the foot or a finger across: a feature page of [pages] by itself, any other [own].
struct GuidePager<Own: View, Above: View, Below: View>: View {
    let pages: [String]
    let page: String
    /// What leaves out this page or the rest; nil where there is nothing to.
    let skip: String?
    var busy = false
    let go: (String) -> Void
    var skipped: () -> Void = {}
    let end: () -> Void
    @ViewBuilder let own: () -> Own
    @ViewBuilder let above: () -> Above
    @ViewBuilder let below: () -> Below

    private var at: Int { pages.firstIndex(of: page) ?? 0 }
    private var last: Bool { at >= pages.count - 1 }

    var body: some View {
        VStack(spacing: 8) {
            above()
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .contentShape(Rectangle())
                .simultaneousGesture(DragGesture(minimumDistance: 40).onEnded { d in
                    guard abs(d.translation.width) > 2 * abs(d.translation.height) else { return }
                    if d.translation.width < 0 { if !last { go(pages[at + 1]) } } else if at > 0 { go(pages[at - 1]) }
                })
            VStack(spacing: 8) {
                below()
                Text(pages.indices.map { $0 == at ? "●" : "○" }.joined(separator: " "))
                    .font(.caption2).foregroundStyle(.secondary).accessibilityHidden(true)
                bar
            }
            // three buttons in a row, their words not cut
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            .padding(.horizontal, 20)
        }
        .padding(.vertical, 8)
        .background(Color(.systemBackground).ignoresSafeArea())
        .onAppear(perform: tell)
        .changed(page) { _ in tell() }
    }

    @ViewBuilder
    private var content: some View {
        if let said = GuidePages.said(page) {
            GuideFeature(said: said).id(page)
        } else {
            ScrollView { own().frame(maxWidth: 600, alignment: .leading).padding(20).frame(maxWidth: .infinity) }.id(page)
        }
    }

    private var bar: some View {
        HStack {
            if at > 0 {
                Button("上一步") { go(pages[at - 1]) }.accessibilityIdentifier("guide-back")
            } else {
                // its place kept, so 跳过 does not move
                Text("上一步").hidden()
            }
            Spacer()
            if let skip { Button(skip, action: skipped).accessibilityIdentifier("guide-skip") }
            Spacer()
            Button(last ? "完成" : page == "welcome" ? "开始" : "下一步") { if last { end() } else { go(pages[at + 1]) } }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("guide-next")
        }
        .frame(minHeight: 44)
        .disabled(busy)
    }

    private func tell() {
        UIAccessibility.post(notification: .screenChanged, argument: "第 \(at + 1) 页，共 \(pages.count) 页，\(GuidePages.title(page))")
    }
}

/// A picture of the keyboard and what it shows: above the words, beside them on a screen wider than high.
private struct GuideFeature: View {
    let said: GuideSaid
    @Environment(\.colorScheme) private var look

    var body: some View {
        GeometryReader { g in
            if g.size.width > g.size.height {
                HStack(spacing: 20) {
                    picture.frame(maxWidth: g.size.width * 0.45, maxHeight: .infinity)
                    ScrollView { words }
                }
            } else {
                VStack(spacing: 0) {
                    picture.frame(maxHeight: g.size.height * 0.45)
                    ScrollView { words.padding(.top, 20) }
                }
            }
        }
        .padding(.horizontal, 20)
    }

    @ViewBuilder
    private var picture: some View {
        if let image = Self.image(said.picture, dark: look == .dark) {
            Image(uiImage: image).resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .accessibilityLabel(said.alt).accessibilityIdentifier("guide-picture")
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 12) {
            GuideTitle(said.title)
            Text(said.body).accessibilityIdentifier("guide-body")
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    static func image(_ name: String, dark: Bool) -> UIImage? {
        Bundle.main.path(forResource: name + (dark ? "_night" : ""), ofType: "webp").flatMap(UIImage.init(contentsOfFile:))
    }
}

/// The guide's 添加键盘: the first page's steps, with a field for the last of them, and the way back from a backup.
private struct GuideEnable: View {
    let tried: Bool
    @State private var text = ""
    @State private var picking = false
    @State private var refused = false

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            GuideTitle(GuidePages.title("enable"))
            if tried { Label("已经可以用了", systemImage: "checkmark").foregroundStyle(.green).accessibilityIdentifier("guide-ready") }
            SetupSteps(tried: tried)
            GrowingField("在这里打字", text: $text)
                .textFieldStyle(.roundedBorder)
                .accessibilityIdentifier("guide-field")
            Button("以前用过？从备份恢复") {
                #if DEBUG
                // the tests' path past the picker, as on 备份与恢复
                if let path = UserDefaults.standard.string(forKey: "testBackup") { return restore(URL(fileURLWithPath: path)) }
                #endif
                picking = true
            }.accessibilityIdentifier("guide-restore")
        }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { if case .success(let url) = $0 { restore(url) } }
        .alert("不是本输入法的备份", isPresented: $refused) { Button("好") {} }
    }

    /// 备份全部's file is asked about as on its page; what was learned, exported on any phone, as 导入词库 does.
    private func restore(_ url: URL) {
        DispatchQueue.global(qos: .userInitiated).async {
            let kind = (try? PickedFile.with(url) { OpenedFiles.kind(of: $0) }) ?? .other
            DispatchQueue.main.async {
                if kind == .backup {
                    BackupModel.shared.open(url)
                } else if kind == .dictionary, url.pathExtension.lowercased() == "fxlb" {
                    OpenedModel.shared.show(.init(url: url))
                } else {
                    refused = true
                }
            }
        }
    }
}

/// The guide's 选中文输入法: ticked in the order typed with, 拼音 with its keyboard and 双拼 with its scheme.
private struct GuideMethods: View {
    @ObservedObject private var model = GuideModel.shared
    @State private var schemes: [SchemeRow] = []

    private static let abouts = [
        InputMethod.pinyin: "全拼，也能打简拼",
        InputMethod.shuangpin: "一个字按两下",
        InputMethod.wubi: "86 版五笔，设置里可换 98 版；按字根打，一个字最多四码",
        "engine-cangjie": "按日月金木水火土等字根打，码表只有单字",
        "engine-erbi": "按笔画和部件取码，一个字最多四码",
        InputMethod.wubiPinyin: "五笔和拼音混打，不用切换",
        "engine-ziranma": "自然码的音形码表（不是双拼的自然码方案）",
        InputMethod.stroke: "不会拼音的人，按笔顺点横竖撇点折",
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            GuideTitle(GuidePages.title("ims"))
            Text("勾上你会用的，按勾的先后排，第一个最先用。")
            ForEach(guideMethods(), id: \.self) { im in
                let n = model.picks.ims.firstIndex(of: im).map { $0 + 1 }
                method(im, n)
                if n != nil, im == InputMethod.pinyin { keyboards }
                if n != nil, im == InputMethod.shuangpin { schemeChoice }
            }
            if model.picks.ims.isEmpty {
                Text("没有选：保持现在的输入法").foregroundStyle(.secondary).accessibilityIdentifier("guide-none")
            }
            Text("英文一直在列表最后，按键盘上的切换键切换").font(.footnote).foregroundStyle(.secondary)
        }
        .onAppear {
            // 小鹤, the default, first; the user's own too, as a restore may have brought
            let all = schemeRows(userDir: Schemes.dir, stored: Schemes.stored).filter(\.reads)
            schemes = all.filter { $0.stored == Schemes.xiaohe } + all.filter { $0.stored != Schemes.xiaohe }
        }
    }

    private func method(_ im: String, _ n: Int?) -> some View {
        Button { model.toggle(im) } label: {
            HStack(spacing: 12) {
                Image(systemName: n == nil ? "square" : "checkmark.square.fill").foregroundStyle(n == nil ? Color.secondary : Color.accentColor)
                SettingLabel(title: InputMethod.name(im), summary: Self.abouts[im] ?? "").foregroundStyle(Color.primary)
                Spacer()
                if let n { Image(systemName: "\(n).circle").foregroundStyle(Color.accentColor) }
            }
            .frame(minHeight: 44)
            .multilineTextAlignment(.leading)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(InputMethod.name(im))，\(Self.abouts[im] ?? "")")
        .accessibilityValue(n.map { "已选，第 \($0) 个" } ?? "")
        .accessibilityAddTraits(n == nil ? .isButton : [.isButton, .isSelected])
        .accessibilityAction { model.toggle(im) }
        .accessibilityIdentifier("guide-\(im)")
    }

    private var keyboards: some View {
        options("键盘") {
            ForEach(model.keyboards, id: \.value) { k in
                option(k.name, on: model.picks.keyboard == k.value, id: k.value) { model.pick(keyboard: k.value) }
            }
            // a layout of the user's in use is kept, never picked anew
            if model.now.keyboard == "Custom" {
                option("自定义（保持不变）", on: model.picks.keyboard == "Custom", id: "Custom") {}.disabled(true)
            }
        }
    }

    private var schemeChoice: some View {
        options("方案") {
            ForEach(schemes, id: \.stored) { s in
                option(s.name, on: model.picks.scheme == s.stored, id: s.stored) { model.pick(scheme: s.stored) }
            }
            if model.picks.scheme == "Luan17" { Text("用它自己的 17 键键盘").font(.footnote).foregroundStyle(.secondary) }
        }
    }

    private func options<Rows: View>(_ title: String, @ViewBuilder _ rows: () -> Rows) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).font(.footnote).foregroundStyle(.secondary)
            rows()
        }
        .padding(.leading, 36)
    }

    private func option(_ name: String, on: Bool, id: String, _ tapped: @escaping () -> Void) -> some View {
        Button(action: tapped) {
            HStack(spacing: 10) {
                Image(systemName: on ? "largecircle.fill.circle" : "circle").foregroundStyle(on ? Color.accentColor : Color.secondary)
                Text(name).foregroundStyle(Color.primary).multilineTextAlignment(.leading)
            }
            .frame(minHeight: 44)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction(.default, tapped)
        .accessibilityIdentifier("guide-option-\(id)")
    }
}

/// 关于 → 版本介绍: each version's intro, newest first, opened whole.
struct IntroListView: View {
    var body: some View {
        List(introVersions().reversed(), id: \.self) { version in
            NavigationLink { VersionIntroView(version: version) } label: {
                SettingLabel(title: version, summary: versionIntro(version: version, english: false).map(\.title).joined(separator: "、"))
            }
            .accessibilityIdentifier("intro-\(version)")
        }
        .navigationTitle("版本介绍")
        .navigationBarTitleDisplayMode(.inline)
    }
}

private struct VersionIntroView: View {
    let version: String
    @State private var page = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let pages = versionIntro(version: version, english: false).map { GuideModel.feature + $0.id }
        GuidePager(pages: pages, page: page.isEmpty ? pages.first ?? "" : page, skip: nil, go: { page = $0 }, end: { dismiss() }) {
        } above: {} below: {}
        .navigationTitle(version)
        .navigationBarTitleDisplayMode(.inline)
    }
}
