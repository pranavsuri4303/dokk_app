import SwiftUI
import Testing

@testable import DokkDesignSystem

@Suite("DokkIconPath", .tags(.unit))
struct DokkIconPathTests {
    @Test
    func catalog_everyIconProducesANonEmptyPath() {
        for name in DokkIconName.allCases {
            let shape = DokkLucideShape(nodes: DokkIconCatalog.nodes(for: name))
            let path = shape.path(in: CGRect(x: 0, y: 0, width: 24, height: 24))
            #expect(!path.isEmpty, "\(name.rawValue) produced an empty path")
        }
    }

    @Test
    func svgPath_parsesRelativeMoveAndArc() {
        let path = DokkSVGPath.make(
            "M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719"
        )
        #expect(!path.isEmpty)
    }
}
