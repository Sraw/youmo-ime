import UIKit

/// Cells put one after another by [start], which gives for a width what places each in turn; only as far down as is shown,
/// so a long list opens at once.
final class PlacedLayout: UICollectionViewLayout {
    typealias Place = (Int) -> CGRect
    var start: ((CGFloat) -> Place)?
    private var place: Place?
    private var width: CGFloat = 0
    private var frames: [CGRect] = []
    private var bottom: CGFloat = 0

    private var count: Int { collectionView.map { $0.numberOfSections == 0 ? 0 : $0.numberOfItems(inSection: 0) } ?? 0 }

    override func invalidateLayout(with context: UICollectionViewLayoutInvalidationContext) {
        if context.invalidateEverything || context.invalidateDataSourceCounts { place = nil }
        super.invalidateLayout(with: context)
    }

    override func prepare() {
        super.prepare()
        guard let v = collectionView, v.bounds.width > 0 else { return }
        if place == nil || width != v.bounds.width {
            width = v.bounds.width
            place = start?(width)
            frames = []
            bottom = 0
        }
        reach(v.contentOffset.y + 2 * v.bounds.height)
    }

    private func reach(_ y: CGFloat, item: Int = -1) {
        let count = count
        while let place, frames.count < count, bottom < y || frames.count <= item {
            let f = place(frames.count)
            frames.append(f)
            bottom = max(bottom, f.maxY)
        }
    }

    /// What is not placed yet is taken to be as tall as what is.
    override var collectionViewContentSize: CGSize {
        let all = frames.isEmpty ? 0 : bottom * CGFloat(count) / CGFloat(frames.count)
        return CGSize(width: width, height: all + 6)
    }

    override func shouldInvalidateLayout(forBoundsChange new: CGRect) -> Bool {
        new.width != width || (frames.count < count && new.maxY > bottom - new.height / 2)
    }

    override func invalidationContext(forBoundsChange new: CGRect) -> UICollectionViewLayoutInvalidationContext {
        let c = super.invalidationContext(forBoundsChange: new)
        c.contentSizeAdjustment = .zero
        return c
    }

    override func layoutAttributesForElements(in rect: CGRect) -> [UICollectionViewLayoutAttributes]? {
        reach(rect.maxY)
        return frames.indices.filter { frames[$0].intersects(rect) }.compactMap { layoutAttributesForItem(at: IndexPath(item: $0, section: 0)) }
    }

    override func layoutAttributesForItem(at path: IndexPath) -> UICollectionViewLayoutAttributes? {
        reach(0, item: path.item)
        guard frames.indices.contains(path.item) else { return nil }
        let a = UICollectionViewLayoutAttributes(forCellWith: path)
        a.frame = frames[path.item]
        return a
    }

    /// Two columns, each cell in the shorter one.
    static func columns(gap: CGFloat, height: @escaping (_ item: Int, _ width: CGFloat) -> CGFloat) -> (CGFloat) -> Place {
        { width in
            let w = (width - 3 * gap) / 2
            var ends = [gap, gap]
            return { i in
                let c = ends[1] < ends[0] ? 1 : 0
                let f = CGRect(x: gap + CGFloat(c) * (w + gap), y: ends[c], width: w, height: height(i, w))
                ends[c] = f.maxY + gap
                return f
            }
        }
    }

    /// Lines filled from the left.
    static func lines(gap: CGFloat, height: CGFloat, width wanted: @escaping (Int) -> CGFloat) -> (CGFloat) -> Place {
        { width in
            var at = CGPoint(x: gap, y: gap)
            return { i in
                let w = min(wanted(i), width - 2 * gap)
                if at.x > gap, at.x + w > width - gap { at = CGPoint(x: gap, y: at.y + height + gap) }
                defer { at.x += w + gap }
                return CGRect(x: at.x, y: at.y, width: w, height: height)
            }
        }
    }
}
