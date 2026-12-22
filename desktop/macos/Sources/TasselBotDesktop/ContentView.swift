import SwiftUI

typealias ViewState<Value> = SwiftUI.State<Value>
typealias ViewFocus<Value: Hashable> = SwiftUI.FocusState<Value>

enum DesktopLayout {
    static let inset: CGFloat = 24
    static let gap: CGFloat = 12
    static let corner: CGFloat = 10
    static let readingWidth: CGFloat = 760
}

struct ContentView: View {
    @ViewState private var destination: WorkspaceDestination?
    @ViewState private var teammates: [Teammate] = []
    @ViewState private var editing = false
    @ViewState private var connected = false
    @ViewState private var checking = true
    @ViewState private var problem: String?

    var body: some View {
        NavigationSplitView {
            List(selection: $destination) {
                Section("Teammates") {
                    ForEach(teammates.filter { !$0.archived }) { teammate in
                        teammateRow(teammate)
                    }
                }
                if teammates.contains(where: \.archived) {
                    Section("Archived") {
                        ForEach(teammates.filter(\.archived)) { teammate in
                            teammateRow(teammate)
                        }
                    }
                }
                Section {
                    Label("Activity", systemImage: "list.bullet.rectangle")
                        .tag(WorkspaceDestination.activity)
                    Label("Settings", systemImage: "gearshape")
                        .tag(WorkspaceDestination.settings)
                }
            }
            .listStyle(.sidebar)
            .safeAreaInset(edge: .top, spacing: 0) {
                Button {
                    editing = true
                } label: {
                    Label("New Teammate", systemImage: "plus")
                }
                .buttonStyle(.borderless)
                .keyboardShortcut("n", modifiers: [.command, .shift])
                .disabled(!connected)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 14)
                .padding(.vertical, 9)
                .background(.bar)
            }
            .safeAreaInset(edge: .bottom) {
                HStack {
                    Label(checking ? "Connecting" : connected ? "Runtime connected" : "Runtime disconnected",
                          systemImage: connected ? "checkmark.circle" : "circle.dotted")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button {
                        Task { await refresh() }
                    } label: {
                        Image(systemName: "arrow.clockwise")
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Refresh runtime")
                    .keyboardShortcut("r", modifiers: .command)
                }
                .padding(12)
                .background(.bar)
            }
            .navigationSplitViewColumnWidth(min: 190, ideal: 230, max: 320)
        } detail: {
            VStack(spacing: 0) {
                if let problem {
                    IssueBanner(message: problem) { Task { await refresh() } }
                }
                switch destination {
                case .activity:
                    ActivityView(teammates: teammates)
                case .settings:
                    ProviderSettingsView()
                case let .teammate(id):
                    if let teammate = teammates.first(where: { $0.id == id }) {
                        TeammateWorkspace(teammate: teammate, refresh: refresh)
                            .id(id)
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
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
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

    private func teammateRow(_ teammate: Teammate) -> some View {
        Label {
            VStack(alignment: .leading, spacing: 2) {
                Text(teammate.profile.name).lineLimit(1)
                if teammate.generating || teammate.activeObjectives > 0 {
                    Text(teammate.status).font(.caption2).foregroundStyle(.secondary)
                }
            }
        } icon: {
            Image(systemName: teammate.profile.avatar)
        }
        .tag(WorkspaceDestination.teammate(teammate.id))
    }

    @MainActor
    private func refresh() async {
        do {
            var list: [Teammate] = []
            var after: String?
            repeat {
                let fields: [String: Any] = ["after": after.map { $0 as Any } ?? NSNull()]
                let page: TeammatesPayload = try await RuntimeClient.call("list_teammates", fields)
                list.append(contentsOf: page.teammates)
                after = page.teammates.count == 12 ? page.teammates.last?.id : nil
            } while after != nil && !Task.isCancelled
            teammates = list.sorted { $0.profile.name.localizedStandardCompare($1.profile.name) == .orderedAscending }
            connected = true
            problem = nil
        } catch {
            connected = false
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
        VStack(spacing: 10) {
            Image(systemName: icon)
                .font(.system(size: 28, weight: .light))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            Text(title).font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
            Text(detail).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .padding(DesktopLayout.inset)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

struct IssueBanner: View {
    let message: String
    var retry: (() -> Void)?

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Label(message, systemImage: "exclamationmark.circle").font(.callout)
            Spacer()
            if let retry {
                Button("Retry", action: retry)
            }
        }
        .padding(.horizontal, DesktopLayout.inset)
        .padding(.vertical, 9)
        .background(.quaternary)
    }
}
