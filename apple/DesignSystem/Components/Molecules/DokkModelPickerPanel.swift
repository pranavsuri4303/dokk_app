import SwiftUI

struct DokkModelPickerPanel: View {
    let models: [DokkModelOption]
    let selectedId: String
    @Binding var query: String
    let onSelect: (String) -> Void

    @State private var providerOverride: String?
    @State private var highlightIndex = 0
    @FocusState private var searchFocused: Bool

    var body: some View {
        HStack(spacing: DokkTheme.Spacing.none) {
            if showSidebar {
                DokkModelPickerSidebar(
                    providers: providers,
                    selectedKey: selectedProvider,
                    onSelect: { key in
                        providerOverride = key
                        highlightIndex = 0
                        searchFocused = true
                    }
                )
                Rectangle()
                    .fill(DokkTheme.Palette.surfaceContainerHigh)
                    .frame(width: DokkTheme.BorderWidth.hairline)
            }
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                searchRow
                Rectangle()
                    .fill(DokkTheme.Palette.surfaceContainerHigh)
                    .frame(height: DokkTheme.BorderWidth.hairline)
                results
            }
        }
        .frame(
            minWidth: Component.Menu.maxWidth,
            maxWidth: Component.Menu.maxWidth,
            minHeight: Component.ModelPicker.maxHeight,
            maxHeight: Component.ModelPicker.maxHeight
        )
        .background(ComponentColors.menuBg)
        .foregroundStyle(ComponentColors.menuFg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.xl,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.xl,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.dialogBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .onAppear {
            searchFocused = true
            highlightIndex = max(visibleModels.firstIndex(where: { $0.id == selectedId }) ?? 0, 0)
        }
        .onKeyPress(.upArrow) {
            moveHighlight(-1)
            return .handled
        }
        .onKeyPress(.downArrow) {
            moveHighlight(1)
            return .handled
        }
        .onKeyPress(.return) {
            chooseHighlighted()
            return .handled
        }
    }

    private var providers: [DokkModelProvider] {
        DokkModelGrouping.providers(from: models)
    }

    private var isSearching: Bool {
        !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var showSidebar: Bool {
        !isSearching && providers.count > 1
    }

    private var selectedProvider: String {
        if let providerOverride, providers.contains(where: { $0.key == providerOverride }) {
            return providerOverride
        }
        let fromValue = DokkModelGrouping.providerKey(for: selectedId)
        if providers.contains(where: { $0.key == fromValue }) {
            return fromValue
        }
        return providers.first?.key ?? ""
    }

    private var visibleModels: [DokkModelOption] {
        if isSearching {
            return DokkModelGrouping.ranked(models, query: query)
        }
        return DokkModelGrouping.models(models, providerKey: selectedProvider)
    }

    private var searchRow: some View {
        HStack(spacing: DokkTheme.Spacing.xs) {
            DokkIcon(
                .search,
                size: Component.Menu.iconSize,
                color: DokkTheme.Palette.onSurfaceMuted
            )
            TextField("Search models", text: $query)
                .textFieldStyle(.plain)
                .font(.dokkSubhead)
                .foregroundStyle(DokkTheme.Palette.onSurface)
                .focused($searchFocused)
                .frame(minHeight: DokkTheme.Spacing.xxl)
                .accessibilityLabel("Filter models")
                .onChange(of: query) { _, _ in
                    highlightIndex = 0
                }
                .onSubmit(chooseHighlighted)
            if !query.isEmpty {
                Button {
                    query = ""
                    highlightIndex = 0
                    searchFocused = true
                } label: {
                    DokkIcon(
                        .x,
                        size: Component.Menu.iconSize,
                        color: DokkTheme.Palette.onSurfaceMuted
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, Component.Menu.itemPaddingX)
    }

    @ViewBuilder
    private var results: some View {
        if visibleModels.isEmpty {
            Text(emptyLabel)
                .font(.dokkSubhead)
                .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .padding(DokkTheme.Spacing.md)
        } else {
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: DokkTheme.Spacing.xxxs) {
                        ForEach(Array(visibleModels.enumerated()), id: \.element.id) { index, model in
                            DokkModelPickerRow(
                                model: model,
                                selected: model.id == selectedId,
                                highlighted: index == clampedHighlight,
                                showProvider: isSearching
                            ) {
                                onSelect(model.id)
                            }
                            .id(model.id)
                        }
                    }
                    .padding(DokkTheme.Spacing.xs)
                }
                .onChange(of: highlightIndex) { _, _ in
                    guard visibleModels.indices.contains(clampedHighlight) else { return }
                    proxy.scrollTo(visibleModels[clampedHighlight].id, anchor: .center)
                }
            }
        }
    }

    private var emptyLabel: String {
        if models.isEmpty { return "No models" }
        return isSearching ? "No models match your search." : "No models"
    }

    private var clampedHighlight: Int {
        guard !visibleModels.isEmpty else { return 0 }
        return min(max(highlightIndex, 0), visibleModels.count - 1)
    }

    private func moveHighlight(_ delta: Int) {
        guard !visibleModels.isEmpty else { return }
        let count = visibleModels.count
        highlightIndex = (clampedHighlight + delta + count) % count
    }

    private func chooseHighlighted() {
        guard visibleModels.indices.contains(clampedHighlight) else { return }
        onSelect(visibleModels[clampedHighlight].id)
    }
}
