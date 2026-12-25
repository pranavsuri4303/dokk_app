import SwiftUI

struct DokkLucideShape: Shape {
    let nodes: [DokkIconNode]

    func path(in rect: CGRect) -> Path {
        var combined = Path()
        for node in nodes {
            combined.addPath(nodePath(node))
        }
        let scale = min(rect.width, rect.height) / 24
        let transform = CGAffineTransform(translationX: rect.minX, y: rect.minY)
            .scaledBy(x: scale, y: scale)
        return combined.applying(transform)
    }

    private func nodePath(_ node: DokkIconNode) -> Path {
        switch node {
        case .path(let data):
            return DokkSVGPath.make(data)
        case .circle(let cx, let cy, let r):
            return Path(ellipseIn: CGRect(x: cx - r, y: cy - r, width: r * 2, height: r * 2))
        case .rect(let x, let y, let width, let height, let rx, let ry):
            let rect = CGRect(x: x, y: y, width: width, height: height)
            if rx > 0 || ry > 0 {
                return Path(roundedRect: rect, cornerSize: CGSize(width: rx, height: ry))
            }
            return Path(rect)
        case .line(let x1, let y1, let x2, let y2):
            var path = Path()
            path.move(to: CGPoint(x: x1, y: y1))
            path.addLine(to: CGPoint(x: x2, y: y2))
            return path
        case .ellipse(let cx, let cy, let rx, let ry):
            return Path(
                ellipseIn: CGRect(x: cx - rx, y: cy - ry, width: rx * 2, height: ry * 2)
            )
        }
    }
}
