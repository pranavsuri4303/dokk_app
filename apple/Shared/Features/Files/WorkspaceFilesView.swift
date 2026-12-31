import DokkCore
import DokkDesignSystem
import SwiftUI

/// Read-only workspace file browser: a path header, one-level lazy listing,
/// reload + hidden-file toggle, bounded search, and a sheet preview for files.
public struct WorkspaceFilesView: View {
    @State private var model: WorkspaceFilesModel
    @State private var previewPath: String?
    private let workspaceId: String
    private let bridge: any DokkBridgeProtocol

    public init(workspaceId: String, bridge: any DokkBridgeProtocol) {
        self.workspaceId = workspaceId
        self.bridge = bridge
        _model = State(
            wrappedValue: WorkspaceFilesModel(workspaceId: workspaceId, bridge: bridge))
    }

    public var body: some View {
        @Bindable var model = model
        VStack(spacing: DokkTheme.Spacing.none) {
            header
            content
        }
        .navigationTitle("Files")
        .toolbar { toolbarContent }
        .searchable(text: $model.searchText, prompt: "Search files")
        .onSubmit(of: .search) { Task { await model.search() } }
        .task { await model.load() }
        .sheet(isPresented: previewBinding) {
            if let path = previewPath {
                NavigationStack {
                    FilePreviewView(workspaceId: workspaceId, path: path, bridge: bridge)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Chrome

    private var header: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            Button {
                Task { await model.load(path: "") }
            } label: {
                DokkIcon(.home, size: DokkTheme.IconSize.sm, color: DokkTheme.Palette.text)
            }
            .accessibilityLabel("Go to workspace root")
            Text(model.currentPath.isEmpty ? "/" : model.currentPath)
                .font(.dokkBodyStrong)
                .foregroundStyle(DokkTheme.Palette.text)
                .lineLimit(1)
            Spacer()
            if model.truncated {
                Text("Truncated")
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
            }
        }
        .padding(DokkTheme.Spacing.md)
        .overlay(alignment: .bottom) {
            Rectangle()
                .fill(DokkTheme.Palette.border)
                .frame(height: DokkTheme.BorderWidth.thin)
        }
    }

    @ToolbarContentBuilder
    private var toolbarContent: some ToolbarContent {
        ToolbarItem(placement: .automatic) {
            Button {
                Task { await model.reload() }
            } label: {
                DokkIcon(.refresh, size: DokkTheme.IconSize.sm, color: DokkTheme.Palette.text)
            }
            .accessibilityLabel("Reload files")
        }
        ToolbarItem(placement: .automatic) {
            Button {
                Task { await model.toggleHidden() }
            } label: {
                DokkIcon(
                    model.showHidden ? .eyeOff : .eye, size: DokkTheme.IconSize.sm,
                    color: DokkTheme.Palette.text)
            }
            .accessibilityLabel(model.showHidden ? "Hide dot-files" : "Show dot-files")
        }
    }

    // MARK: - Content

    @ViewBuilder
    private var content: some View {
        switch model.state {
        case .idle, .loading:
            ProgressView("Loading files\u{2026}")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .error(let message):
            DokkEmptyState(
                icon: .alertTriangle, title: "Could not load files", message: message,
                actionLabel: "Retry", action: { Task { await model.reload() } })
        case .ready:
            entryList
        }
    }

    @ViewBuilder
    private var entryList: some View {
        if model.isSearchActive {
            searchList
        } else if model.entries.isEmpty {
            DokkEmptyState(
                icon: .folder, title: "No files", message: "This directory is empty.")
        } else {
            List(model.entries, id: \.path) { entry in
                Button {
                    select(entry)
                } label: {
                    entryRow(entry)
                }
            }
            .listStyle(.inset)
        }
    }

    private var searchList: some View {
        Group {
            if model.searchMatches.isEmpty {
                DokkEmptyState(
                    icon: .search, title: "No matches",
                    message: "Type a name or path and press return.")
            } else {
                List(model.searchMatches, id: \.path) { match in
                    Button {
                        select(match)
                    } label: {
                        matchRow(match)
                    }
                }
                .listStyle(.inset)
            }
        }
    }

    // MARK: - Selection

    private func select(_ entry: DokkWorkspaceFileEntry) {
        if entry.kind == "directory" {
            Task { await model.select(entry) }
        } else {
            previewPath = entry.path
        }
    }

    private func select(_ match: DokkWorkspaceFileSearchMatch) {
        if match.kind == "directory" {
            Task { await model.load(path: match.path) }
        } else {
            previewPath = match.path
        }
    }

    private var previewBinding: Binding<Bool> {
        Binding(
            get: { previewPath != nil },
            set: { if !$0 { previewPath = nil } })
    }

}
