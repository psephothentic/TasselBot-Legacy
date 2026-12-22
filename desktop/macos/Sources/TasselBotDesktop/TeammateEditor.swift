import SwiftUI

struct TeammateEditor: View {
    let teammate: Teammate?
    let saved: (Teammate) -> Void
    @Environment(\.dismiss) private var dismiss
    @ViewState private var profile = TeammateProfile()
    @ViewState private var selectedModel: ModelTarget?
    @ViewState private var savedModel: ModelTarget?
    @ViewState private var models: [ModelTarget] = []
    @ViewState private var error: String?
    @ViewState private var working = false

    private let avatars = [
        ("Person", "person.crop.circle"), ("Spark", "sparkle"), ("Leaf", "leaf"),
        ("Book", "book"), ("Terminal", "terminal"), ("Compass", "compass.drawing"), ("Idea", "lightbulb"),
    ]

    var body: some View {
        Form {
            Section(teammate == nil ? "New Teammate" : "Teammate Profile") {
                TextField("Name", text: $profile.name)
                TextField("Description", text: $profile.description)
                Picker("Avatar", selection: $profile.avatar) {
                    ForEach(avatars, id: \.1) { title, icon in
                        Label(title, systemImage: icon).tag(icon)
                    }
                }
                TextField("Role", text: $profile.role)
                TextField("Instructions", text: $profile.instructions, axis: .vertical)
                    .lineLimit(3...7)
                Toggle("Allow marker objectives", isOn: $profile.markerEnabled)
                Text("Marker writes require approval for each objective.")
                    .font(.caption).foregroundStyle(.secondary)
                Button(teammate == nil ? "Create Teammate" : "Save Profile") {
                    Task { await saveProfile() }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(working || profile.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            if let teammate {
                Section("Conversation Model") {
                    RoutePicker(title: "Model Override", selection: $selectedModel, options: models, unset: "Use Main Model")
                    Button("Save Model Override") { Task { await saveOverride(teammate) } }
                        .disabled(working || selectedModel == savedModel)
                }
                Button("Archive Teammate", role: .destructive) { Task { await archive(teammate) } }
                    .disabled(working)
            }
            if let error { Text(error).font(.callout).foregroundStyle(.secondary) }
            Button("Close", role: .cancel) { dismiss() }
        }
        .formStyle(.grouped)
        .frame(width: 520)
        .task {
            if let teammate {
                profile = teammate.profile
                await loadModels(teammate)
            }
        }
    }

    @MainActor
    private func loadModels(_ teammate: Teammate) async {
        do {
            let result: ModelConnectionsPayload = try await RuntimeClient.call("list_model_connections")
            models = modelTargets(result.connections)
            selectedModel = result.roles.agentOverrides?[teammate.id]
            savedModel = selectedModel
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func saveProfile() async {
        working = true
        defer { working = false }
        do {
            var fields = ["profile": try wireObject(profile)]
            fields["teammate_id"] = teammate?.id
            let result: TeammatePayload = try await RuntimeClient.call("save_teammate", fields)
            saved(result.teammate)
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func saveOverride(_ teammate: Teammate) async {
        working = true
        defer { working = false }
        do {
            var fields: [String: Any] = ["teammate_id": teammate.id]
            if let selectedModel { fields["target"] = try wireObject(selectedModel) }
            let _: EmptyPayload = try await RuntimeClient.call("set_teammate_model", fields)
            savedModel = selectedModel
            error = nil
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func archive(_ teammate: Teammate) async {
        working = true
        defer { working = false }
        do {
            let result: TeammatePayload = try await RuntimeClient.call("archive_teammate", ["teammate_id": teammate.id])
            saved(result.teammate)
        } catch { self.error = error.localizedDescription }
    }
}
