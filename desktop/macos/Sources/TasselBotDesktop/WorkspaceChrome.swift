import SwiftUI

struct WorkspaceSidebar: View {
    let teammates: [Teammate]
    @Binding var destination: WorkspaceDestination?
    let connected: Bool
    let checking: Bool
    let onNewTeammate: () -> Void
    let onRefresh: () -> Void

    @ViewFocus private var focusedDestination: WorkspaceDestination?
    @ViewState private var query = ""

    private var filteredTeammates: [Teammate] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !term.isEmpty else { return teammates }
        return teammates.filter {
            $0.profile.name.localizedCaseInsensitiveContains(term)
                || $0.profile.role.localizedCaseInsensitiveContains(term)
                || $0.profile.description.localizedCaseInsensitiveContains(term)
        }
    }

    private var navigableDestinations: [WorkspaceDestination] {
        filteredTeammates.map { .teammate($0.id) } + [.activity, .settings]
    }

    var body: some View {
        VStack(spacing: 0) {
            header

            searchField
                .padding(.horizontal, DesignTokens.Spacing.regular)
                .padding(.bottom, DesignTokens.Spacing.small)

            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 2) {
                        WorkspaceSectionHeading(title: "TEAMMATES")
                            .padding(.horizontal, DesignTokens.Spacing.regular)
                            .padding(.top, DesignTokens.Spacing.small)

                        ForEach(filteredTeammates.filter { !$0.archived }) { teammate in
                            WorkspaceRosterRow(
                                teammate: teammate,
                                selected: destination == .teammate(teammate.id),
                                focus: $focusedDestination
                            ) {
                                choose(.teammate(teammate.id), scroll: reader)
                            }
                            .id("teammate-\(teammate.id)")
                        }

                        let archived = filteredTeammates.filter(\.archived)
                        if !archived.isEmpty {
                            WorkspaceSectionHeading(title: "ARCHIVED")
                                .padding(.horizontal, DesignTokens.Spacing.regular)
                                .padding(.top, DesignTokens.Spacing.medium)
                            ForEach(archived) { teammate in
                                WorkspaceRosterRow(
                                    teammate: teammate,
                                    selected: destination == .teammate(teammate.id),
                                    focus: $focusedDestination
                                ) {
                                    choose(.teammate(teammate.id), scroll: reader)
                                }
                                .id("teammate-\(teammate.id)")
                            }
                        }

                        WorkspaceSectionHeading(title: "WORKSPACE")
                            .padding(.horizontal, DesignTokens.Spacing.regular)
                            .padding(.top, DesignTokens.Spacing.medium)
                        WorkspaceNavigationRow(
                            title: "Activity",
                            symbol: "waveform.path",
                            destination: .activity,
                            selected: destination == .activity,
                            focus: $focusedDestination
                        ) {
                            choose(.activity, scroll: reader)
                        }
                        WorkspaceNavigationRow(
                            title: "Settings",
                            symbol: "slider.horizontal.3",
                            destination: .settings,
                            selected: destination == .settings,
                            focus: $focusedDestination
                        ) {
                            choose(.settings, scroll: reader)
                        }
                    }
                    .padding(.horizontal, DesignTokens.Spacing.small)
                    .padding(.bottom, DesignTokens.Spacing.medium)
                }
                .scrollIndicators(.hidden)
                .onMoveCommand { direction in
                    moveSelection(direction, scroll: reader)
                }
            }
            .accessibilityLabel("Workspace navigation")

            Rectangle()
                .fill(DesignTokens.Border.separator)
                .frame(height: 0.5)
                .accessibilityHidden(true)

            footer
        }
        .background(DesignTokens.Surface.sidebar)
        .frame(minWidth: DesignTokens.Layout.sidebarMinimumWidth,
               idealWidth: DesignTokens.Layout.sidebarIdealWidth,
               maxWidth: DesignTokens.Layout.sidebarMaximumWidth)
    }

    private var header: some View {
        HStack(spacing: DesignTokens.Spacing.small) {
            Text("TasselBot")
                .font(DesignTokens.Typography.paneTitle)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: DesignTokens.Spacing.small)
            WorkspaceToolbarButton(
                symbol: "plus",
                label: "New teammate",
                disabled: !connected,
                shortcut: "n",
                modifiers: [.command, .shift],
                action: onNewTeammate
            )
        }
        .padding(.horizontal, DesignTokens.Spacing.regular)
        .frame(height: 48)
    }

    private var searchField: some View {
        HStack(spacing: DesignTokens.Spacing.small) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 13, weight: .regular))
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .accessibilityHidden(true)
            TextField("Search teammates", text: $query)
                .textFieldStyle(.plain)
                .font(.system(.body, design: .default))
                .accessibilityLabel("Search teammates")
                .onSubmit {
                    if let first = filteredTeammates.first {
                        choose(.teammate(first.id))
                    }
                }
            if !query.isEmpty {
                Button {
                    query = ""
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 13))
                        .foregroundStyle(DesignTokens.Foreground.tertiary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, DesignTokens.Spacing.small)
        .frame(height: 34)
        .background(DesignTokens.Surface.controlGroup, in: RoundedRectangle(cornerRadius: 9))
        .overlay {
            RoundedRectangle(cornerRadius: 9)
                .strokeBorder(DesignTokens.Border.control.opacity(0.65), lineWidth: 0.5)
                .allowsHitTesting(false)
        }
    }

    private var footer: some View {
        HStack(spacing: DesignTokens.Spacing.small) {
            Circle()
                .fill(connected ? DesignTokens.Foreground.secondary : DesignTokens.Foreground.tertiary)
                .frame(width: 6, height: 6)
                .accessibilityHidden(true)
            Text(checking ? "Connecting" : connected ? "Runtime connected" : "Runtime disconnected")
                .font(DesignTokens.Typography.metadata)
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .lineLimit(1)
                .accessibilityLabel(checking ? "Connecting to runtime" : connected ? "Runtime connected" : "Runtime disconnected")
            Spacer(minLength: DesignTokens.Spacing.xSmall)
            WorkspaceToolbarButton(
                symbol: "arrow.clockwise",
                label: "Refresh runtime",
                shortcut: "r",
                modifiers: .command,
                action: onRefresh
            )
        }
        .padding(.horizontal, DesignTokens.Spacing.regular)
        .frame(height: 44)
    }

    private func choose(_ item: WorkspaceDestination, scroll: ScrollViewProxy? = nil) {
        destination = item
        focusedDestination = item
        if case let .teammate(id) = item {
            scroll?.scrollTo("teammate-\(id)", anchor: .center)
        }
    }

    private func moveSelection(_ direction: MoveCommandDirection, scroll: ScrollViewProxy) {
        let items = navigableDestinations
        guard !items.isEmpty else { return }
        let currentIndex = destination.flatMap { items.firstIndex(of: $0) }
        let nextIndex: Int
        switch direction {
        case .up:
            nextIndex = max(0, (currentIndex ?? 0) - 1)
        case .down:
            nextIndex = min(items.count - 1, (currentIndex ?? -1) + 1)
        default:
            return
        }
        choose(items[nextIndex], scroll: scroll)
    }
}

private struct WorkspaceSectionHeading: View {
    let title: String

    var body: some View {
        Text(title)
            .font(.system(size: 10, weight: .semibold))
            .tracking(0.6)
            .foregroundStyle(DesignTokens.Foreground.tertiary)
            .padding(.top, 4)
            .padding(.bottom, 3)
            .accessibilityAddTraits(.isHeader)
    }
}

struct WorkspaceAvatar: View {
    let symbol: String
    let size: CGFloat

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.42, weight: .semibold))
            .foregroundStyle(DesignTokens.Avatar.iconColor(for: symbol))
            .frame(width: size, height: size)
            .background(
                DesignTokens.Avatar.color(for: symbol),
                in: RoundedRectangle(cornerRadius: min(DesignTokens.Radius.avatar, size * 0.32))
            )
            .accessibilityHidden(true)
    }
}

private struct WorkspaceRosterRow: View {
    let teammate: Teammate
    let selected: Bool
    let focus: FocusState<WorkspaceDestination?>.Binding
    let action: () -> Void
    @FocusState private var isFocused: Bool
    @ViewState private var hovering = false

    private var subtitle: String {
        teammate.generating || teammate.activeObjectives > 0
            ? teammate.status
            : (teammate.profile.role.isEmpty ? teammate.status : teammate.profile.role)
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: DesignTokens.Spacing.small) {
                WorkspaceAvatar(symbol: teammate.profile.avatar, size: 34)
                VStack(alignment: .leading, spacing: 2) {
                    Text(teammate.profile.name)
                        .font(DesignTokens.Typography.teammateTitle)
                        .foregroundStyle(DesignTokens.Foreground.primary)
                        .lineLimit(1)
                    Text(subtitle)
                        .font(DesignTokens.Typography.smallMetadata)
                        .foregroundStyle(DesignTokens.Foreground.secondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
                if teammate.generating {
                    Circle()
                        .fill(DesignTokens.Interaction.focus)
                        .frame(width: 6, height: 6)
                        .accessibilityHidden(true)
                }
            }
            .padding(.horizontal, DesignTokens.Spacing.small)
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                selected ? DesignTokens.Surface.selection : hovering ? DesignTokens.Surface.hover : .clear,
                in: RoundedRectangle(cornerRadius: DesignTokens.Radius.rosterRow)
            )
            .overlay {
                RoundedRectangle(cornerRadius: DesignTokens.Radius.rosterRow)
                    .strokeBorder(isFocused ? DesignTokens.Interaction.focus : .clear, lineWidth: 2)
            }
            .contentShape(RoundedRectangle(cornerRadius: DesignTokens.Radius.rosterRow))
        }
        .buttonStyle(.plain)
        .focused($isFocused)
        .focused(focus, equals: .teammate(teammate.id))
        .onHover { hovering = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(teammate.profile.name)
        .accessibilityValue(subtitle)
        .accessibilityAddTraits(selected ? .isSelected : [])
        .padding(.horizontal, 3)
    }
}

private struct WorkspaceNavigationRow: View {
    let title: String
    let symbol: String
    let destination: WorkspaceDestination
    let selected: Bool
    let focus: FocusState<WorkspaceDestination?>.Binding
    let action: () -> Void
    @FocusState private var isFocused: Bool
    @ViewState private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: DesignTokens.Spacing.small) {
                Image(systemName: symbol)
                    .font(.system(size: 15, weight: .medium))
                    .frame(width: 34, height: 34)
                    .foregroundStyle(DesignTokens.Foreground.secondary)
                Text(title)
                    .font(DesignTokens.Typography.teammateTitle)
                    .foregroundStyle(DesignTokens.Foreground.primary)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, DesignTokens.Spacing.small)
            .padding(.vertical, 5)
            .background(
                selected ? DesignTokens.Surface.selection : hovering ? DesignTokens.Surface.hover : .clear,
                in: RoundedRectangle(cornerRadius: DesignTokens.Radius.rosterRow)
            )
            .overlay {
                RoundedRectangle(cornerRadius: DesignTokens.Radius.rosterRow)
                    .strokeBorder(isFocused ? DesignTokens.Interaction.focus : .clear, lineWidth: 2)
            }
        }
        .buttonStyle(.plain)
        .focused($isFocused)
        .focused(focus, equals: destination)
        .onHover { hovering = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? .isSelected : [])
        .padding(.horizontal, 3)
    }
}

struct WorkspaceToolbarButton: View {
    let symbol: String
    let label: String
    var active = false
    var disabled = false
    var shortcut: KeyEquivalent?
    var modifiers: EventModifiers = []
    let action: () -> Void
    @ViewState private var hovering = false
    @FocusState private var focused: Bool

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .frame(width: 30, height: 30)
                .background(
                    active ? DesignTokens.Surface.selection : hovering ? DesignTokens.Surface.hover : .clear,
                    in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                )
                .overlay {
                    RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                        .strokeBorder(focused ? DesignTokens.Interaction.focus : .clear, lineWidth: 2)
                }
        }
        .buttonStyle(.plain)
        .focused($focused)
        .onHover { hovering = $0 }
        .accessibilityLabel(label)
        .help(label)
        .disabled(disabled)
        .applyShortcut(shortcut, modifiers: modifiers)
    }
}

private extension View {
    @ViewBuilder
    func applyShortcut(_ shortcut: KeyEquivalent?, modifiers: EventModifiers) -> some View {
        if let shortcut {
            keyboardShortcut(shortcut, modifiers: modifiers)
        } else {
            self
        }
    }
}

struct WorkspaceActionMenu<Content: View>: View {
    let label: String
    private let content: () -> Content

    init(label: String, @ViewBuilder content: @escaping () -> Content) {
        self.label = label
        self.content = content
    }

    var body: some View {
        Menu {
            content()
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .frame(width: 30, height: 30)
                .contentShape(RoundedRectangle(cornerRadius: DesignTokens.Radius.control))
        }
        .menuStyle(.borderlessButton)
        .accessibilityLabel(label)
        .help(label)
    }
}

struct WorkspaceConversationSwitcher: View {
    let selected: Conversation?
    let conversations: [Conversation]
    let selectedOutsidePage: Conversation?
    let canCreate: Bool
    let canLoadMore: Bool
    let loadingMore: Bool
    let onSelect: (Conversation) -> Void
    let onCreate: () -> Void
    let onLoadMore: () -> Void

    @ViewState private var presented = false

    private var entries: [Conversation] {
        guard let selectedOutsidePage,
              selectedOutsidePage.id == selected?.id,
              !conversations.contains(where: { $0.id == selectedOutsidePage.id }) else {
            return conversations
        }
        return [selectedOutsidePage] + conversations
    }

    var body: some View {
        Button {
            presented = true
        } label: {
            HStack(spacing: 6) {
                Text(selected?.title ?? "Choose conversation")
                    .font(DesignTokens.Typography.metadata.weight(.medium))
                    .foregroundStyle(DesignTokens.Foreground.secondary)
                    .lineLimit(1)
                Image(systemName: "chevron.down")
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(DesignTokens.Foreground.tertiary)
            }
            .padding(.horizontal, 8)
            .frame(height: 28)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Conversation: \(selected?.title ?? "Choose conversation")")
        .accessibilityHint("Choose a conversation")
        .popover(isPresented: $presented, arrowEdge: .bottom) {
            picker
                .frame(width: 300, height: min(430, max(220, CGFloat(entries.count) * 52 + 96)))
                .background(DesignTokens.Surface.popover)
        }
    }

    private var picker: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Conversations")
                    .font(DesignTokens.Typography.teammateTitle)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                WorkspaceToolbarButton(
                    symbol: "square.and.pencil",
                    label: "New conversation",
                    disabled: !canCreate
                ) {
                    presented = false
                    onCreate()
                }
            }
            .padding(.horizontal, DesignTokens.Spacing.regular)
            .frame(height: 44)

            Rectangle()
                .fill(DesignTokens.Border.separator)
                .frame(height: 0.5)
                .accessibilityHidden(true)

            ScrollView {
                LazyVStack(spacing: 2) {
                    if entries.isEmpty {
                        Text("No conversations yet")
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(DesignTokens.Foreground.secondary)
                            .frame(maxWidth: .infinity, minHeight: 72)
                    }
                    ForEach(entries) { conversation in
                        Button {
                            presented = false
                            onSelect(conversation)
                        } label: {
                            HStack(spacing: DesignTokens.Spacing.small) {
                                Image(systemName: conversation.archived ? "archivebox" : "text.bubble")
                                    .font(.system(size: 13, weight: .regular))
                                    .foregroundStyle(DesignTokens.Foreground.secondary)
                                    .frame(width: 24, height: 24)
                                Text(conversation.title)
                                    .font(DesignTokens.Typography.metadata)
                                    .foregroundStyle(DesignTokens.Foreground.primary)
                                    .lineLimit(1)
                                Spacer(minLength: 0)
                                if selected?.id == conversation.id {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 11, weight: .semibold))
                                        .foregroundStyle(DesignTokens.Foreground.secondary)
                                        .accessibilityHidden(true)
                                }
                            }
                            .padding(.horizontal, DesignTokens.Spacing.small)
                            .frame(height: 38)
                            .background(
                                selected?.id == conversation.id ? DesignTokens.Surface.selection : .clear,
                                in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                            )
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(selected?.id == conversation.id ? .isSelected : [])
                        .accessibilityValue(conversation.archived ? "Archived" : "")
                    }
                    if canLoadMore {
                        Button {
                            onLoadMore()
                        } label: {
                            HStack(spacing: 6) {
                                if loadingMore { ProgressView().controlSize(.small) }
                                Text(loadingMore ? "Loading conversations…" : "Load more conversations")
                                    .font(DesignTokens.Typography.metadata)
                            }
                            .frame(maxWidth: .infinity, minHeight: 36)
                        }
                        .buttonStyle(.plain)
                        .disabled(loadingMore)
                    }
                }
                .padding(6)
            }
            .scrollIndicators(.hidden)
        }
        .background(DesignTokens.Surface.popover, in: RoundedRectangle(cornerRadius: DesignTokens.Radius.surface))
        .overlay {
            RoundedRectangle(cornerRadius: DesignTokens.Radius.surface)
                .strokeBorder(DesignTokens.Border.control.opacity(0.5), lineWidth: 0.5)
                .allowsHitTesting(false)
        }
    }
}

