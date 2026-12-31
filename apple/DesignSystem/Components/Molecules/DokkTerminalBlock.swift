import SwiftUI

#if canImport(UIKit)
    import UIKit
#elseif canImport(AppKit)
    import AppKit
#endif

public enum DokkTerminalBlockVariant: Sendable, Hashable {
    case block
    case tool
}

public struct DokkTerminalBlock: View {
    private let command: String
    private let cwd: String?
    private let home: String?
    private let output: String
    private let exitCode: Int?
    private let exitCodeMissing: Bool
    private let signal: String?
    private let running: Bool
    private let background: Bool
    private let maxLines: Int?
    private let copyText: String?
    private let runStateDot: Bool
    private let variant: DokkTerminalBlockVariant

    @State private var expanded = false
    @State private var copied = false

    public init(
        command: String,
        cwd: String? = nil,
        home: String? = nil,
        output: String = "",
        exitCode: Int? = nil,
        exitCodeMissing: Bool = false,
        signal: String? = nil,
        running: Bool = false,
        background: Bool = false,
        maxLines: Int? = nil,
        copyText: String? = nil,
        runStateDot: Bool = true,
        variant: DokkTerminalBlockVariant = .block
    ) {
        self.command = command
        self.cwd = cwd
        self.home = home
        self.output = output
        self.exitCode = exitCode
        self.exitCodeMissing = exitCodeMissing
        self.signal = signal
        self.running = running
        self.background = background
        self.maxLines = maxLines
        self.copyText = copyText
        self.runStateDot = runStateDot
        self.variant = variant
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            DokkTerminalBanner(
                commandLines: commandLines,
                cwd: cwd,
                home: home,
                statusText: statusText,
                showsCopy: showsCopy,
                showsDot: showsDot,
                runState: runState,
                runStateLabel: runStateLabel,
                showsBody: showsBody,
                variant: variant,
                copied: copied,
                onCopy: copyOutput
            )
            if showsBody {
                DokkTerminalOutput(
                    lines: parsedLines,
                    empty: outputEmpty,
                    variant: variant,
                    cap: cap,
                    expanded: $expanded
                )
            }
        }
        .padding(.leading, Component.TerminalBlock.gutter)
        .background(DokkTheme.Palette.codeSurface)
        .clipShape(cardShape)
        .overlay {
            if variant == .tool {
                cardShape.strokeBorder(
                    DokkTheme.Palette.outlineVariant,
                    lineWidth: ComponentTokenResolver.borderWidth(Component.TerminalCard.border)
                )
            }
        }
        .padding(.vertical, verticalMargin)
        .padding(.leading, variant == .tool ? Component.TerminalCard.margin : DokkTheme.Spacing.none)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Terminal \(commandLines.first ?? command)")
    }

    private var cardShape: RoundedRectangle {
        RoundedRectangle(
            cornerRadius: ComponentTokenResolver.radius(Component.TerminalBlock.radius),
            style: ComponentTokenResolver.surfaceCornerStyle
        )
    }

    private var verticalMargin: CGFloat {
        variant == .tool ? Component.TerminalCard.margin : Component.TerminalBlock.marginY
    }

    private var commandLines: [String] {
        let body = command.hasSuffix("\n") ? String(command.dropLast()) : command
        return body.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    }

    private var parsedLines: [[DokkTerminalAnsiSpan]] {
        DokkTerminalAnsi.lines(from: output)
    }

    private var outputEmpty: Bool {
        parsedLines.allSatisfy { line in
            line.allSatisfy { $0.text.trimmingCharacters(in: .whitespaces).isEmpty }
        }
    }

    private var showsBody: Bool {
        !background && (!running || !outputEmpty)
    }

    private var showsDot: Bool {
        runStateDot && (!background || running)
    }

    private var showsCopy: Bool {
        copyText != nil || (!background && !running && !outputEmpty)
    }

    private var cap: Int {
        if let maxLines { return maxLines }
        if variant == .tool { return Int.max }
        return Int(Component.TerminalBlock.maxLines)
    }

    private var statusText: String? {
        if background || running { return nil }
        if let signal { return "signal \(signal)" }
        if exitCodeMissing { return "no exit code" }
        if let exitCode, exitCode != 0 { return "exit code \(exitCode)" }
        return nil
    }

    private var runState: DokkStateDotState {
        if running { return .ongoing }
        if statusText != nil { return .error }
        return .done
    }

    private var runStateLabel: String {
        if running { return "Running" }
        if statusText != nil { return "Failed" }
        return "Done"
    }

    private func copyOutput() {
        let text = copyText ?? output
        #if canImport(UIKit)
            UIPasteboard.general.string = text
        #elseif canImport(AppKit)
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
        #endif
        copied = true
    }
}
