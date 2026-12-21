import SwiftUI

// The Command Line Tools SDK can expose the State macro without its plugin.
private typealias ViewState<Value> = SwiftUI.State<Value>

private struct ObjectiveItem: Identifiable, Hashable {
    let id: String
    let request: String
    let runID: String
    let status: String
}

struct ContentView: View {
    @ViewState private var objectives: [ObjectiveItem] = []
    @ViewState private var selectedObjective: ObjectiveItem?
    @ViewState private var draft = ""
    @ViewState private var connectionMessage = "Checking runtime connection…"
    @ViewState private var isConnected = false
    @ViewState private var isWorking = false
    @ViewState private var errorMessage: String?
    @ViewState private var events: [[String: Any]] = []
    @ViewState private var selectedRunStatus: String?

    var body: some View {
        NavigationSplitView {
            VStack(spacing: 0) {
                HStack(spacing: 8) {
                    Circle().fill(isConnected ? .green : .orange).frame(width: 8, height: 8)
                    Text(connectionMessage).font(.caption).foregroundStyle(.secondary)
                    Spacer()
                    Button(action: refresh) { Image(systemName: "arrow.clockwise") }
                        .buttonStyle(.plain)
                        .help("Refresh runtime state")
                }
                .padding(14)

                List(selection: $selectedObjective) {
                    Section("Objectives") {
                        ForEach(objectives) { objective in
                            VStack(alignment: .leading, spacing: 4) {
                                Text(objective.request).lineLimit(2)
                                Text(objective.status.replacingOccurrences(of: "_", with: " ").capitalized)
                                    .font(.caption).foregroundStyle(.secondary)
                            }
            .tag(Optional(objective))
                        }
                    }
                }
                .listStyle(.sidebar)
            }
            .navigationSplitViewColumnWidth(min: 230, ideal: 280)
        } detail: {
            VStack(alignment: .leading, spacing: 20) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("TasselBot").font(.largeTitle.bold())
                        Text("A local AI teammate, ready for the next task.")
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    Image(systemName: "sparkle.magnifyingglass")
                        .font(.system(size: 28, weight: .medium))
                        .foregroundStyle(Color.accentColor)
                }

                HStack(alignment: .bottom, spacing: 10) {
                    TextField("Describe an objective…", text: $draft, axis: .vertical)
                        .lineLimit(1...4)
                        .textFieldStyle(.roundedBorder)
                        .onSubmit(createObjective)
                    Button(action: createObjective) {
                        Label("Create", systemImage: "arrow.up.circle.fill")
                    }
                    .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isWorking || !isConnected)
                }

                if let selectedObjective {
                    selectedDetail(selectedObjective)
                } else if objectives.isEmpty {
                    emptyState(
                        isConnected ? "No objectives yet" : "Runtime unavailable",
                        systemImage: isConnected ? "checklist" : "point.3.connected.trianglepath.dotted",
                        description: isConnected
                            ? "Create an objective to start a durable TasselBot run."
                            : "Start the local runtime, then refresh this window."
                    )
                } else {
                    emptyState("Choose an objective", systemImage: "sidebar.left", description: "Select a task to inspect its run and activity.")
                }
                Spacer(minLength: 0)
            }
            .padding(28)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .alert("TasselBot", isPresented: Binding(get: { errorMessage != nil }, set: { if !$0 { errorMessage = nil } })) {
            Button("OK", role: .cancel) { errorMessage = nil }
        } message: { Text(errorMessage ?? "") }
        .task { refresh() }
        .onChange(of: selectedObjective?.id) { _ in
            if let selectedObjective { loadEvents(selectedObjective.runID) }
        }
    }

    @ViewBuilder
    private func emptyState(_ title: String, systemImage: String, description: String) -> some View {
        if #available(macOS 14, *) {
            ContentUnavailableView(title, systemImage: systemImage, description: Text(description))
        } else {
            VStack(spacing: 8) {
                Label(title, systemImage: systemImage).font(.headline)
                Text(description).foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity)
        }
    }

    @ViewBuilder
    private func selectedDetail(_ objective: ObjectiveItem) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(objective.request).font(.title2.weight(.semibold))
            HStack(spacing: 8) {
                Label((selectedRunStatus ?? objective.status).replacingOccurrences(of: "_", with: " ").capitalized, systemImage: "circle.dotted")
                Text("Run \(objective.runID.prefix(8))")
            }
            .font(.subheadline).foregroundStyle(.secondary)

            HStack {
                runButton("Start", icon: "play.fill", runID: objective.runID, command: "start_run")
                runButton("Pause", icon: "pause.fill", runID: objective.runID, command: "pause_run")
                runButton("Resume", icon: "arrow.clockwise", runID: objective.runID, command: "resume_run")
                runButton("Cancel", icon: "xmark", runID: objective.runID, command: "cancel_run")
            }

            Text("Activity").font(.headline).padding(.top, 8)
            if events.isEmpty {
                Text("No recorded events.").foregroundStyle(.secondary)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 10) {
                        ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                            HStack(alignment: .top, spacing: 10) {
                                Image(systemName: "circle.fill").font(.system(size: 6)).padding(.top, 7).foregroundStyle(Color.accentColor)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text((event["event_type"] as? String ?? "event").replacingOccurrences(of: ".", with: " ").capitalized)
                                    Text(event["occurred_at"] as? String ?? "").font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
                .frame(maxHeight: 260)
            }
        }
        .padding(20)
        .background(.quaternary.opacity(0.35), in: RoundedRectangle(cornerRadius: 14))
    }

    private func runButton(_ title: String, icon: String, runID: String, command: String) -> some View {
        Button {
            perform(["type": command, "data": ["run_id": runID]]) { _ in
                refresh()
            }
        } label: { Label(title, systemImage: icon) }
            .disabled(isWorking || !isConnected)
    }

    private func createObjective() {
        let request = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !request.isEmpty else { return }
        perform([
            "type": "create_objective",
            "data": ["agent_id": "agent-default", "request": request,
                     "success_conditions": ["The objective is completed and verified"],
                     "background_authorized": false],
        ]) { _ in
            draft = ""
            refresh()
        }
    }

    private func refresh() {
        perform(["type": "runtime_status"]) { _ in
            perform(["type": "list_objectives", "data": ["limit": 100]]) { response in
                let records = response["data"] as? [String: Any]
                let items = (records?["objectives"] as? [[String: Any]] ?? []).compactMap { record -> ObjectiveItem? in
                    guard let id = record["id"] as? String,
                          let request = record["request"] as? String,
                          let runID = record["current_run_id"] as? String else { return nil }
                    return ObjectiveItem(id: id, request: request, runID: runID, status: record["status"] as? String ?? "active")
                }
                objectives = items
                let currentID = selectedObjective?.id
                selectedObjective = items.first(where: { $0.id == currentID }) ?? items.first
                if let selectedObjective, selectedObjective.id == currentID {
                    loadEvents(selectedObjective.runID)
                }
            }
        }
    }

    private func loadEvents(_ runID: String) {
        perform(["type": "get_run", "data": ["run_id": runID]]) { response in
            let run = (response["data"] as? [String: Any])?["run"] as? [String: Any]
            selectedRunStatus = run?["status"] as? String
            perform(["type": "list_events", "data": ["run_id": runID, "after_sequence": 0, "limit": 100]]) { eventResponse in
                events = (eventResponse["data"] as? [String: Any])?["events"] as? [[String: Any]] ?? []
            }
        }
    }

    private func perform(_ request: [String: Any], completion: @escaping ([String: Any]) -> Void) {
        isWorking = true
        DispatchQueue.global(qos: .userInitiated).async {
            do {
                let response = try RuntimeClient.request(request)
                DispatchQueue.main.async {
                    isConnected = true
                    connectionMessage = "Connected to local runtime"
                    isWorking = false
                    completion(response)
                }
            } catch {
                DispatchQueue.main.async {
                    isConnected = false
                    connectionMessage = "Runtime disconnected"
                    isWorking = false
                    errorMessage = error.localizedDescription
                }
            }
        }
    }
}
