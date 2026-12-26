/// The last few scenes built, as Android's SceneBoard: typing goes back and forth between two or three (something
/// typed or nothing, Shift). A scene is made of its theme, its layout and its env's text and of nothing else, the
/// sizes measured with them those of the theme's fonts: anything else drawn of has to be in the env.
struct KeptScenes<Theme: AnyObject, Layout: AnyObject, Made> {
    private static var most: Int { 4 }
    private var kept: [(theme: Theme, layout: Layout, env: String, scene: Made)] = []

    mutating func scene(_ theme: Theme, _ layout: Layout, _ env: String, make: () throws -> Made) rethrows -> Made {
        if let i = kept.firstIndex(where: { $0.theme === theme && $0.layout === layout && $0.env == env }) {
            kept.append(kept.remove(at: i))
        } else {
            let made = try make()
            if kept.count == Self.most { kept.removeFirst() }
            kept.append((theme, layout, env, made))
        }
        return kept[kept.count - 1].scene
    }
}
