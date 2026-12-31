import DokkCore
import DokkDesignSystem
import SwiftUI

/// Row renderers for the workspace file browser (kept out of the view file to
/// stay within the file-length ratchet).
extension WorkspaceFilesView {
    func entryRow(_ entry: DokkWorkspaceFileEntry) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            DokkIcon(
                entry.kind == "directory" ? .folder : .file, size: DokkTheme.IconSize.sm,
                color: DokkTheme.Palette.textMuted)
            Text(entry.name)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
            Spacer()
            if let size = entry.size {
                Text(Self.byteCount(size))
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
            }
        }
    }

    func matchRow(_ match: DokkWorkspaceFileSearchMatch) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            DokkIcon(
                match.kind == "directory" ? .folder : .file, size: DokkTheme.IconSize.sm,
                color: DokkTheme.Palette.textMuted)
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                Text(match.name)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.text)
                Text(match.path)
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                    .lineLimit(1)
            }
            Spacer()
        }
    }

    static func byteCount(_ size: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: size, countStyle: .file)
    }
}
