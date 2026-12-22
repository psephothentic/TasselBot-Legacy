import AppKit
import SwiftUI

private struct Objective: Decodable, Identifiable {
    let id: String
    let agentId: String
    let request: String
    let successConditions: [String]
    let currentRunId: String
    let status: String

    var marker: String? {
        guard successConditions.count == 1, let limit = successConditions.first,
              limit.hasPrefix("marker:") else { return nil }
        return String(limit.dropFirst("marker:".count)).trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

private struct ObjectiveRun: Decodable {
    let status: String
    let outcome: String?
    let error: String?

    var terminal: Bool { ["cancelled", "completed", "failed"].contains(status) }
}

private struct ObjectiveEvent: Decodable, Identifiable {
    struct Detail: Decodable {
        let summary: String?
        let reason: String?
        let evidence: String?
        let preview: String?
        let approvalId: String?
        let outcome: String?
        let decision: String?
    }

    let sequence: UInt64
    let eventType: String
    let occurredAt: String
    let payload: Detail
    var id: UInt64 { sequence }
}

private struct Approval: Decodable, Identifiable {
    let id: String
    let targetResource: String
    let status: String
}

private struct Artifact: Decodable, Identifiable {
    let id: String
    let path: String?
}

private struct ObjectiveLink: Decodable {
    let objectiveId: String
    let conversationId: String
}

private struct ObjectivesPayload: Decodable { let objectives: [Objective] }
private struct RunPayload: Decodable { let run: ObjectiveRun? }
private struct EventsPayload: Decodable { let events: [ObjectiveEvent]; let nextSequence: UInt64 }
private struct ActivityPayload: Decodable { let approvals: [Approval]; let artifacts: [Artifact] }
private struct ObjectiveLinksPayload: Decodable { let links: [ObjectiveLink] }
private struct CreatedObjective: Decodable { let objective: Objective }

struct ActivityView: View {
    let teammates: [Teammate]
    @ViewState private var objectives: [Objective] = []
    @ViewState private var links: [String: String] = [:]
    @ViewState private var selected: String?
    @ViewState private var error: String?
    @ViewState private var loading = true

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Activity").font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader)
                .padding(DesktopLayout.inset)
            if let error { IssueBanner(message: error) { Task { await refresh() } } }
            if loading && objectives.isEmpty {
                ProgressView("Loading objectives").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if objectives.isEmpty {
                EmptyPane(title: "No objectives yet", icon: "flag",
                          detail: "Create a marker objective from a conversation with marker objectives enabled.")
            } else {
                HSplitView {
                    List(selection: $selected) {
                        Section("Active") {
                            ForEach(objectives.filter { $0.status == "active" }) { row($0) }
                        }
                        Section("History") {
                            ForEach(objectives.filter { $0.status != "active" }) { row($0) }
                        }
                    }
                    .frame(minWidth: 185, idealWidth: 220, maxWidth: 300)
                    if let item = objectives.first(where: { $0.id == selected }) {
                        RunDetail(objective: item, teammate: teammates.first { $0.id == item.agentId },
                                  conversationId: links[item.id])
                            .id(item.currentRunId)
                    } else {
                        EmptyPane(title: "Select an objective", icon: "flag", detail: "Review work, approvals and verification.")
                    }
                }
            }
        }
        .task {
            await refresh()
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(3))
                if !Task.isCancelled { await refresh() }
            }
        }
    }

    private func row(_ item: Objective) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(item.request).lineLimit(2)
            Text(statusTitle(item.status)).font(.caption).foregroundStyle(.secondary)
        }
        .tag(item.id)
    }

    @MainActor
    private func refresh() async {
        defer { loading = false }
        do {
            let response: ObjectivesPayload = try await RuntimeClient.call("list_objectives", ["limit": 50])
            objectives = response.objectives
            if selected == nil { selected = objectives.first?.id }
            let related: ObjectiveLinksPayload = try await RuntimeClient.call("list_conversation_objective_links",
                ["objective_ids": objectives.map(\.id)])
            links = Dictionary(uniqueKeysWithValues: related.links.map { ($0.objectiveId, $0.conversationId) })
            error = nil
        } catch { self.error = error.localizedDescription }
    }
}

private struct RunDetail: View {
    let objective: Objective
    let teammate: Teammate?
    let conversationId: String?
    @ViewState private var run: ObjectiveRun?
    @ViewState private var events: [ObjectiveEvent] = []
    @ViewState private var approvals: [Approval] = []
    @ViewState private var artifacts: [Artifact] = []
    @ViewState private var sequence: UInt64 = 0
    @ViewState private var title: String?
    @ViewState private var error: String?
    @ViewState private var working = false
    private var runId: String { objective.currentRunId }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 16) {
                Text(objective.request).font(.title3.weight(.semibold)).accessibilityAddTraits(.isHeader)
                    .textSelection(.enabled)
                Label(statusTitle(run?.status ?? objective.status), systemImage: "circle.dotted")
                    .foregroundStyle(.secondary)
                if let teammate {
                    Label(teammate.profile.name, systemImage: teammate.profile.avatar)
                }
                if let title {
                    Label(title, systemImage: "bubble")
                } else if let conversationId {
                    Label("Conversation \(conversationId.prefix(8))", systemImage: "bubble")
                }
                if let error { IssueBanner(message: error) { Task { await refresh() } } }
                controls
                if let reason = run?.error {
                    Label(reason, systemImage: "exclamationmark.circle").textSelection(.enabled)
                }
                if let outcome = run?.outcome {
                    Text(outcome).textSelection(.enabled)
                }
                if !approvals.isEmpty {
                    Text("Approvals").font(.headline).accessibilityAddTraits(.isHeader)
                    ForEach(approvals) { approval in approvalRow(approval) }
                }
                if !artifacts.isEmpty {
                    Text("Artifacts").font(.headline).accessibilityAddTraits(.isHeader)
                    ForEach(artifacts) { artifact in
                        if let path = artifact.path {
                            HStack {
                                Label(URL(fileURLWithPath: path).lastPathComponent, systemImage: "doc")
                                    .font(.callout).textSelection(.enabled)
                                Spacer()
                                Button("Show in Finder") {
                                    NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
                                }
                            }
                        }
                    }
                }
                if !events.isEmpty {
                    Text("Run Events").font(.headline).accessibilityAddTraits(.isHeader)
                    ForEach(events.reversed()) { event in
                        VStack(alignment: .leading, spacing: 4) {
                            Text(statusTitle(event.eventType)).font(.callout.weight(.medium))
                            if let detail = event.payload.summary ?? event.payload.evidence ?? event.payload.reason
                                ?? event.payload.outcome ?? event.payload.decision {
                                Text(detail).font(.callout).textSelection(.enabled)
                            }
                            Text(event.occurredAt).font(.caption2).foregroundStyle(.secondary)
                        }
                    }
                }
            }
            .padding(DesktopLayout.inset)
        }
        .frame(minWidth: 320, maxWidth: .infinity)
        .task(id: conversationId) {
            if let conversationId {
                let record: ConversationPayload? = try? await RuntimeClient.call("get_conversation", ["conversation_id": conversationId])
                title = record?.conversation.title
            }
            await refresh()
            while !Task.isCancelled && run?.terminal != true {
                try? await Task.sleep(for: .seconds(1))
                if !Task.isCancelled { await refresh() }
            }
        }
    }

    @ViewBuilder
    private var controls: some View {
        if let run, !run.terminal {
            HStack {
                if run.status == "queued" {
                    Button("Start") { Task { await command("start_run") } }
                } else if run.status == "paused" {
                    Button("Resume") { Task { await command("resume_run") } }
                } else if ["running", "waiting_for_approval", "planning", "ready", "verifying", "blocked", "needs_review", "retry_wait"].contains(run.status) {
                    Button("Pause") { Task { await command("pause_run") } }
                }
                Button("Cancel", role: .destructive) { Task { await command("cancel_run") } }
            }
            .disabled(working)
            if let marker = objective.marker, conversationId != nil, !["paused", "blocked"].contains(run.status) {
                HStack {
                    if run.status == "running" || (run.status == "waiting_for_approval" &&
                        !approvals.contains { $0.status == "requested" }) {
                        Button(approvals.contains { $0.status == "allowed" } ? "Write Approved Marker" : "Request Marker Approval") {
                            Task { await writeMarker(marker) }
                        }
                        .disabled(working)
                    }
                    if run.status == "running", !artifacts.isEmpty {
                        Button("Verify and Complete") { Task { await command("complete_run") } }
                            .disabled(working)
                    }
                }
            }
        }
    }

    private func approvalRow(_ approval: Approval) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Label("Marker write · \(statusTitle(approval.status))", systemImage: "checkmark.shield")
            if let preview = events.last(where: { $0.payload.approvalId == approval.id && $0.payload.preview != nil })?.payload.preview {
                Text(preview).textSelection(.enabled).font(.callout)
            }
            if approval.status == "requested" {
                HStack {
                    Button("Approve") { Task { await decide(approval.id, allow: true) } }
                    Button("Deny") { Task { await decide(approval.id, allow: false) } }
                }
                .disabled(working)
            }
        }
    }

    @MainActor
    private func refresh() async {
        do {
            let latest: RunPayload = try await RuntimeClient.call("get_run", ["run_id": runId])
            run = latest.run
            let records: EventsPayload = try await RuntimeClient.call("list_events", [
                "run_id": runId, "limit": 100, "after_sequence": sequence,
            ])
            if records.nextSequence > sequence {
                events.append(contentsOf: records.events.filter { $0.sequence > sequence })
                sequence = records.nextSequence
            }
            let result: ActivityPayload = try await RuntimeClient.call("get_run_activity", ["run_id": runId])
            approvals = result.approvals
            artifacts = result.artifacts
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func command(_ type: String, fields: [String: Any] = [:]) async {
        working = true
        defer { working = false }
        do {
            let _: EmptyPayload = try await RuntimeClient.call(type, fields.isEmpty ? ["run_id": runId] : fields)
            error = nil
            await refresh()
        } catch { self.error = error.localizedDescription }
    }

    private func decide(_ id: String, allow: Bool) async {
        await command("approve", fields: ["approval_id": id, "allow": allow])
    }

    private func writeMarker(_ marker: String) async {
        await command("execute_demo_action", fields: [
            "run_id": runId, "step_id": "conversation-marker", "call_id": "conversation-marker", "message": marker,
        ])
    }
}

struct MarkerObjectiveEditor: View {
    let conversation: Conversation
    @Environment(\.dismiss) private var dismiss
    @ViewState private var summary = ""
    @ViewState private var marker = ""
    @ViewState private var error: String?
    @ViewState private var working = false
    @ViewState private var requestID = UUID().uuidString.lowercased()
    @ViewState private var created = false

    var body: some View {
        Form {
            Section("New Marker Objective") {
                TextField("Objective", text: $summary)
                TextField("Exact Marker Text", text: $marker)
                Text("This objective writes and verifies a local marker artifact after you approve the write.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            if created {
                Label("Objective created. Open Activity to start it.", systemImage: "checkmark.circle")
            }
            if let error { Text(error).foregroundStyle(.secondary) }
            HStack {
                Button(created ? "Done" : "Cancel") { dismiss() }
                Spacer()
                if !created {
                    Button("Create Objective") { Task { await create() } }
                        .keyboardShortcut(.defaultAction)
                        .disabled(working || summary.isEmpty || marker.isEmpty)
                }
            }
        }
        .formStyle(.grouped)
        .frame(width: 480)
    }

    @MainActor
    private func create() async {
        working = true
        defer { working = false }
        do {
            let _: CreatedObjective = try await RuntimeClient.call("create_conversation_objective", [
                "conversation_id": conversation.id, "request": summary, "success_conditions": ["marker:\(marker)"],
            ], requestID: requestID)
            created = true
            error = nil
        } catch { self.error = error.localizedDescription }
    }
}
