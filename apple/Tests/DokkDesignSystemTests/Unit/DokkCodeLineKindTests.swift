import Testing

@testable import DokkDesignSystem

@Suite("DokkCodeLineKind")
struct DokkCodeLineKindTests {
    @Test
    func classifiesUnifiedDiffLines() {
        #expect(DokkCodeLineKind.classify("diff --git a/a b/a", diff: true) == .meta)
        #expect(DokkCodeLineKind.classify("@@ -1 +1 @@", diff: true) == .meta)
        #expect(DokkCodeLineKind.classify("+added", diff: true) == .add)
        #expect(DokkCodeLineKind.classify("-removed", diff: true) == .del)
        #expect(DokkCodeLineKind.classify(" context", diff: true) == .plain)
        #expect(DokkCodeLineKind.classify("+added", diff: false) == .plain)
    }
}
