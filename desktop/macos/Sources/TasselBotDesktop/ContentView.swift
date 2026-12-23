import SwiftUI

typealias ViewState<Value> = SwiftUI.State<Value>
typealias ViewFocus<Value: Hashable> = SwiftUI.FocusState<Value>

enum DesktopLayout {
    static let inset = DesignTokens.Spacing.large
    static let gap = DesignTokens.Spacing.medium
    static let corner = DesignTokens.Radius.surface
    static let readingWidth = DesignTokens.Layout.readingWidth
}

struct ContentView: View {
    @ViewState private var destination: WorkspaceDestination?
    @ViewState private var teammates: [Teammate] = []
    @ViewState private var editing = false
    @ViewState private var sync = WorkspaceSync()
    @ViewState private var refreshRequest = UUID()
    @ViewState private var explicitRefreshPending = false
    private var connected: Bool { sync.runtimeID != nil }
    @ViewState private var checking = true
    @ViewState private var problem: String?

    var body: some View {
        NavigationSplitView {
            WorkspaceSidebar(
                teammates: teammates,
                destination: $destination,
                connected: connected,
                checking: checking,
                onNewTeammate: { editing = true },
                onRefresh: { Task { await refresh(explicit: true) } }
            )
        } detail: {
            VStack(spacing: 0) {
                if let problem {
                    IssueBanner(message: problem) { Task { await refresh(explicit: true) } }
                }
                detailContent
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(DesignTokens.Surface.canvas)
        }
        .navigationSplitViewStyle(.balanced)
        .background(DesignTokens.Surface.canvas)
        .sheet(isPresented: $editing) {
            TeammateEditor(teammate: nil) { saved in
                editing = false
                Task {
                    await refresh()
                    destination = .teammate(saved.id)
                }
            }
        }
        .task {
            await refresh()
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(4))
                if !Task.isCancelled { await refresh() }
            }
        }
    }

    @ViewBuilder
    private var detailContent: some View {
        switch destination {
        case .activity:
            ActivityView(teammates: teammates)
        case .settings:
            ProviderSettingsView()
        case let .teammate(id):
            if let teammate = teammates.first(where: { $0.id == id }) {
                TeammateWorkspace(teammate: teammate, sync: sync) { await refresh(explicit: true) }
                    .id(id)
            } else {
                EmptyPane(title: "Choose a teammate", icon: "person.crop.circle",
                          detail: "Select a teammate in the sidebar to open their conversations.")
            }
        case nil:
            if checking {
                ProgressView("Connecting to TasselBot")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                EmptyPane(
                    title: teammates.isEmpty ? "Create a teammate" : "Choose a teammate",
                    icon: "person.crop.circle",
                    detail: teammates.isEmpty ? "Give your teammate a role, then start a conversation." : "Select a teammate in the sidebar to open their conversations."
                )
            }
        }
    }

    @MainActor
    private func refresh(explicit: Bool = false) async {
        let request = UUID()
        if explicit { explicitRefreshPending = true }
        refreshRequest = request
        do {
            let health: RuntimeHealth = try await RuntimeClient.call("health")
            var list: [Teammate] = []
            var after: String?
            repeat {
                let fields: [String: Any] = ["after": after.map { $0 as Any } ?? NSNull()]
                let page: TeammatesPayload = try await RuntimeClient.call("list_teammates", fields)
                guard !Task.isCancelled, refreshRequest == request else { return }
                list.append(contentsOf: page.teammates)
                after = page.teammates.count == 12 ? page.teammates.last?.id : nil
            } while after != nil
            teammates = list.sorted { $0.profile.name.localizedStandardCompare($1.profile.name) == .orderedAscending }
            if case let .teammate(id) = destination, !list.contains(where: { $0.id == id }) {
                destination = nil
            }
            sync.connected(to: health.runtimeInstanceId, explicit: explicitRefreshPending)
            explicitRefreshPending = false
            problem = nil
        } catch {
            guard !Task.isCancelled, refreshRequest == request else { return }
            sync.disconnected()
            problem = error.localizedDescription
        }
        checking = false
    }
}

struct EmptyPane: View {
    let title: String
    let icon: String
    let detail: String

    var body: some View {
        VStack(spacing: DesignTokens.Spacing.small) {
            Image(systemName: icon)
                .font(.system(size: 26, weight: .regular))
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .accessibilityHidden(true)
            Text(title)
                .font(DesignTokens.Typography.paneTitle)
                .accessibilityAddTraits(.isHeader)
            Text(detail)
                .font(.callout)
                .foregroundStyle(DesignTokens.Foreground.secondary)
                .multilineTextAlignment(.center)
        }
        .padding(DesignTokens.Spacing.large)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct IssueBanner: View {
    let message: String
    var retry: (() -> Void)?

    var body: some View {
        HStack(spacing: DesignTokens.Spacing.small) {
            Label(message, systemImage: "exclamationmark.circle")
                .font(.callout)
                .foregroundStyle(DesignTokens.Foreground.primary)
            Spacer(minLength: DesignTokens.Spacing.small)
            if let retry {
                Button("Retry", action: retry)
            }
        }
        .padding(.horizontal, DesignTokens.Spacing.regular)
        .padding(.vertical, DesignTokens.Spacing.small)
        .background(DesignTokens.Surface.controlGroup)
    }
}
