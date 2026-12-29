import SwiftUI

/// 每个键盘单独设置: Android's BoardStylesFragment, each letter keyboard's own 普通 or 分体, upright and turned, by Rust's
/// board_styles.
struct BoardStylesView: View {
    @State private var groups: [BoardStyleRow] = []
    @State private var boards = ""

    var body: some View {
        Form {
            ForEach(groups, id: \.board) { g in
                Section {
                    if g.splits {
                        row(g.board, landscape: false)
                        row(g.board, landscape: true)
                    } else {
                        Text("这个布局不分体").foregroundStyle(.secondary).accessibilityIdentifier("board-\(g.board)-never")
                    }
                } header: {
                    Text(g.name).accessibilityIdentifier("board-name-\(g.board)")
                }
            }
        }
        .navigationTitle("每个键盘单独设置")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear(perform: read)
    }

    private func read() {
        boards = Shared.settings?.string(forKey: SizeStyle.boardsKey) ?? ""
        do {
            groups = try LayoutModel.page().styleBoards(methods: InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey)))
        } catch {
            Shared.log.error("board styles: \(String(describing: error), privacy: .private)")
        }
    }

    private func row(_ board: String, landscape: Bool) -> some View {
        let general = KeyboardStyleRow.name(KeyboardStyleRow.shown(landscape: landscape))
        return Picker(landscape ? "横屏" : "竖屏", selection: Binding(
            get: { boardOwnStyle(boards: boards, landscape: landscape, board: board) },
            set: {
                boards = boardOwnStyled(boards: boards, landscape: landscape, board: board, to: $0)
                SettingValues.put(SizeStyle.boardsKey, .text(text: boards))
            })) {
            Text("跟着总的设置（\(general)）").tag("")
            ForEach(["NORMAL", "SPLIT"], id: \.self) { Text(KeyboardStyleRow.name($0)).tag($0) }
        }
        .pickedOnItsPage()
        .accessibilityIdentifier("board-\(board)-\(landscape ? "landscape" : "portrait")")
    }
}

/// 竖屏键盘样式, 横屏键盘样式: Android's KeyboardStyles but 悬浮, which an iOS keyboard cannot; a backup's shows what is
/// under it, and stays stored till one is picked.
struct KeyboardStyleRow: View {
    let title: String
    /// `keyboard_style_portrait` or `_landscape`.
    let key: String
    let put: ([LevelWrite]) -> Void

    private static let names = [("NORMAL", "普通"), ("SPLIT", "分体"), ("ONE_HANDED", "单手")]

    static func name(_ style: String) -> String { names.first { $0.0 == style }?.1 ?? names[0].1 }

    private static var screen: (short: Int32, long: Int32) { (Int32(ScreenRoom.size.width), Int32(ScreenRoom.size.height)) }

    static func shown(landscape: Bool) -> String {
        keyboardStyleRow(stored: SizeStyle.stored(Shared.settings, landscape: landscape), landscape: landscape, shorter: screen.short, longer: screen.long)
    }

    /// The settings' facts that go by these rows and 每个键盘单独设置.
    static var facts: [String] {
        let users = (try? LayoutModel.page().splitting()) ?? []
        let offered = splitDockOffered(portrait: SizeStyle.stored(Shared.settings, landscape: false),
                                       turned: SizeStyle.stored(Shared.settings, landscape: true), shorter: screen.short, longer: screen.long,
                                       boards: Shared.settings?.string(forKey: SizeStyle.boardsKey) ?? "", users: users)
        return offered ? ["split_dock_offered"] : []
    }

    private var landscape: Bool { key == SizeStyle.styleKey(landscape: true) }

    var body: some View {
        Picker(selection: Binding(get: { Self.shown(landscape: landscape) }, set: pick)) {
            ForEach(Self.names, id: \.0) { Text($0.1).tag($0.0) }
        } label: { SettingLabel(title: title, summary: "") }
            .pickedOnItsPage()
            .accessibilityIdentifier("setting-\(key)_list")
    }

    private func pick(_ to: String) {
        let s = keyboardStylePicked(stored: SizeStyle.stored(Shared.settings, landscape: landscape), landscape: landscape,
                                    shorter: Self.screen.short, longer: Self.screen.long, to: to)
        put([LevelWrite(key: key, value: .text(text: s.style)), LevelWrite(key: key + "_under", value: .text(text: s.under))])
    }
}
