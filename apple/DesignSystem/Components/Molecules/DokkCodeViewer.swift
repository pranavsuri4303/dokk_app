import SwiftUI

#if canImport(UIKit)
    import UIKit
#elseif canImport(AppKit)
    import AppKit
#endif

public struct DokkCodeViewer: View {
    private let lines: [String]
    private let startLine: Int
    private let diff: Bool
    private let highlightLine: Int?
    private let eof: Bool
    private let loadingMore: Bool
    private let onLoadMore: (() -> Void)?

    @State private var wrap = false
    @State private var findQuery = ""
    @State private var activeMatch = 0
    @State private var copied = false

    public init(
        lines: [String],
        startLine: Int = 1,
        diff: Bool = false,
        highlightLine: Int? = nil,
        eof: Bool = true,
        loadingMore: Bool = false,
        onLoadMore: (() -> Void)? = nil
    ) {
        self.lines = lines
        self.startLine = startLine
        self.diff = diff
        self.highlightLine = highlightLine
        self.eof = eof
        self.loadingMore = loadingMore
        self.onLoadMore = onLoadMore
    }

    public var body: some View {
        VStack(spacing: DokkTheme.Spacing.none) {
            DokkCodeViewerToolbar(
                findQuery: $findQuery,
                matchLabel: matchLabel,
                canStep: !matches.isEmpty,
                wrap: wrap,
                copied: copied,
                onPrevious: { stepMatch(-1) },
                onNext: { stepMatch(1) },
                onCopy: copyAll,
                onToggleWrap: { wrap.toggle() }
            )
            ScrollViewReader { proxy in
                ScrollView {
                    lineStack
                }
                .onChange(of: findQuery) { _, _ in
                    activeMatch = 0
                    scrollToActive(proxy)
                }
                .onChange(of: activeMatch) { _, _ in
                    scrollToActive(proxy)
                }
            }
            if !eof {
                loadMoreBar
            }
        }
        .background(DokkTheme.Palette.codeSurface)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(
                    Component.CodeViewer.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Code")
        .onChange(of: findQuery) { _, _ in
            copied = false
        }
    }

    @ViewBuilder
    private var lineStack: some View {
        if lines.isEmpty {
            Text("File is empty.")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(DokkTheme.Spacing.md)
        } else {
            LazyVStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                    let number = startLine + index
                    DokkCodeViewerLine(
                        number: number,
                        text: line,
                        kind: DokkCodeLineKind.classify(line, diff: diff),
                        wrap: wrap,
                        findQuery: findQuery,
                        isFindActive: matches.indices.contains(activeMatch)
                            && matches[activeMatch] == index,
                        isHighlighted: highlightLine == number
                    )
                    .id(number)
                }
            }
            .padding(.vertical, DokkTheme.Spacing.xs)
        }
    }

    private var loadMoreBar: some View {
        Group {
            if loadingMore {
                DokkSpinner()
                    .padding(DokkTheme.Spacing.sm)
                    .accessibilityLabel("Loading more")
            } else {
                DokkButton(
                    "Load more",
                    variant: .secondary,
                    action: {
                        onLoadMore?()
                    }
                )
                .padding(DokkTheme.Spacing.sm)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private var matches: [Int] {
        let needle = findQuery.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased()
        guard !needle.isEmpty else { return [] }
        return lines.indices.filter { lines[$0].lowercased().contains(needle) }
    }

    private var matchLabel: String {
        let needle = findQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !needle.isEmpty else { return "" }
        if matches.isEmpty { return "0/0" }
        return "\(activeMatch + 1)/\(matches.count)"
    }

    private func stepMatch(_ delta: Int) {
        guard !matches.isEmpty else { return }
        activeMatch = (activeMatch + delta + matches.count) % matches.count
    }

    private func scrollToActive(_ proxy: ScrollViewProxy) {
        guard matches.indices.contains(activeMatch) else { return }
        let number = startLine + matches[activeMatch]
        proxy.scrollTo(number, anchor: .center)
    }

    private func copyAll() {
        let text = lines.joined(separator: "\n")
        #if canImport(UIKit)
            UIPasteboard.general.string = text
        #elseif canImport(AppKit)
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
        #endif
        copied = true
    }
}
