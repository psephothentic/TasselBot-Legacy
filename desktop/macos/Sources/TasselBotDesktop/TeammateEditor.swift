import SwiftUI

struct TeammateEditor: View {
    let teammate: Teammate?
    var embedded = false
    var onClose: (() -> Void)?
    let saved: (Teammate) -> Void
    @Environment(\.dismiss) private var dismiss
    @ViewState private var profile = TeammateProfile()
    @ViewState private var savedProfile = TeammateProfile()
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
        VStack(spacing: 0) {
            HStack(spacing: DesignTokens.Spacing.small) {
                Text(teammate == nil ? "New teammate" : "Teammate settings")
                    .font(DesignTokens.Typography.paneTitle)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: DesignTokens.Spacing.small)
                if let teammate {
                    WorkspaceActionMenu(label: "Teammate actions") {
                        Button("Archive Teammate", role: .destructive) { Task { await archive(teammate) } }
                            .disabled(working || teammate.archived)
                    }
                }
                WorkspaceToolbarButton(symbol: "xmark", label: "Close settings", action: close)
            }
            .padding(.horizontal, DesignTokens.Spacing.regular)
            .frame(height: 48)

            Rectangle()
                .fill(DesignTokens.Border.separator)
                .frame(height: 0.5)
                .accessibilityHidden(true)

            ScrollView {
                VStack(alignment: .leading, spacing: DesignTokens.Spacing.large) {
                    avatarSection
                    editorSectionTitle("PROFILE")
                    field("Name") {
                        TextField("Name", text: $profile.name)
                            .textFieldStyle(.plain)
                            .accessibilityLabel("Teammate name")
                    }
                    field("Role") {
                        TextField("Role", text: $profile.role)
                            .textFieldStyle(.plain)
                            .accessibilityLabel("Teammate role")
                    }
                    field("Description") {
                        TextField("Description", text: $profile.description, axis: .vertical)
                            .textFieldStyle(.plain)
                            .lineLimit(2...4)
                            .accessibilityLabel("Teammate description")
                    }
                    field("Instructions") {
                        TextField("Instructions", text: $profile.instructions, axis: .vertical)
                            .textFieldStyle(.plain)
                            .lineLimit(4...8)
                            .accessibilityLabel("Teammate instructions")
                    }
                    VStack(alignment: .leading, spacing: 5) {
                        Toggle("Allow marker objectives", isOn: $profile.markerEnabled)
                        Text("Marker writes require approval for each objective.")
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(DesignTokens.Foreground.secondary)
                            .padding(.leading, 22)
                    }

                    if let teammate {
                        editorSectionTitle("CONVERSATION MODEL")
                        RoutePicker(title: "Model Override", selection: $selectedModel,
                                    options: models, unset: "Use Main Model")
                        Button("Save Model Override") { Task { await saveOverride(teammate) } }
                            .buttonStyle(.plain)
                            .font(DesignTokens.Typography.metadata.weight(.medium))
                            .foregroundStyle(DesignTokens.Foreground.primary)
                            .padding(.horizontal, 10)
                            .frame(height: 30)
                            .background(DesignTokens.Surface.selection,
                                        in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control))
                            .disabled(working || selectedModel == savedModel)
                    }

                    if let error {
                        Label(error, systemImage: "exclamationmark.circle")
                            .font(DesignTokens.Typography.metadata)
                            .foregroundStyle(DesignTokens.Foreground.primary)
                            .accessibilityAddTraits(.updatesFrequently)
                    }
                }
                .padding(DesignTokens.Spacing.regular)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollIndicators(.hidden)

            Rectangle()
                .fill(DesignTokens.Border.separator)
                .frame(height: 0.5)
                .accessibilityHidden(true)

            HStack {
                Button("Cancel", role: .cancel, action: close)
                    .keyboardShortcut(.cancelAction)
                Spacer()
                Button(teammate == nil ? "Create teammate" : "Save changes") {
                    Task { await saveProfile() }
                }
                .buttonStyle(.plain)
                .font(DesignTokens.Typography.metadata.weight(.semibold))
                .foregroundStyle(DesignTokens.Interaction.primaryActionForeground)
                .padding(.horizontal, 14)
                .frame(height: 32)
                .background(DesignTokens.Interaction.primaryAction,
                            in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control))
                .keyboardShortcut(.defaultAction)
                .disabled(working
                          || profile.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                          || (teammate != nil && profile == savedProfile))
            }
            .padding(.horizontal, DesignTokens.Spacing.regular)
            .frame(height: 52)
        }
        .frame(width: embedded ? nil : 460, height: embedded ? nil : 640)
        .frame(minWidth: embedded ? 0 : 420, minHeight: embedded ? 0 : 560)
        .background(DesignTokens.Surface.sidebar)
        .task {
            if let teammate {
                profile = teammate.profile
                savedProfile = teammate.profile
                await loadModels(teammate)
            }
        }
        .onChange(of: teammate?.profile) { updated in
            guard let updated, profile == savedProfile else { return }
            profile = updated
            savedProfile = updated
        }
    }

    private var avatarSection: some View {
        VStack(alignment: .leading, spacing: DesignTokens.Spacing.small) {
            HStack(spacing: DesignTokens.Spacing.small) {
                WorkspaceAvatar(symbol: profile.avatar, size: 48)
                VStack(alignment: .leading, spacing: 2) {
                    Text(profile.name.isEmpty ? "Your teammate" : profile.name)
                        .font(DesignTokens.Typography.teammateTitle)
                        .foregroundStyle(DesignTokens.Foreground.primary)
                        .lineLimit(1)
                    Text("Choose an avatar")
                        .font(DesignTokens.Typography.metadata)
                        .foregroundStyle(DesignTokens.Foreground.secondary)
                }
                Spacer(minLength: 0)
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), spacing: 6) {
                ForEach(avatars, id: \.1) { title, icon in
                    let selected = profile.avatar == icon
                    Button {
                        profile.avatar = icon
                    } label: {
                        VStack(spacing: 4) {
                            WorkspaceAvatar(symbol: icon, size: 30)
                            Text(title)
                                .font(.system(size: 10, weight: .medium))
                                .foregroundStyle(DesignTokens.Foreground.secondary)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity, minHeight: 54)
                        .background(
                            selected ? DesignTokens.Surface.selection : DesignTokens.Surface.sidebar,
                            in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                        )
                        .overlay {
                            RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                                .strokeBorder(selected ? DesignTokens.Border.control : .clear, lineWidth: 1)
                        }
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Avatar \(title)")
                    .accessibilityAddTraits(selected ? .isSelected : [])
                }
            }
        }
    }

    private func editorSectionTitle(_ title: String) -> some View {
        Text(title)
            .font(.system(size: 10, weight: .semibold))
            .tracking(0.6)
            .foregroundStyle(DesignTokens.Foreground.tertiary)
            .accessibilityAddTraits(.isHeader)
    }

    private func field<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(label)
                .font(DesignTokens.Typography.metadata.weight(.medium))
                .foregroundStyle(DesignTokens.Foreground.secondary)
            content()
                .font(DesignTokens.Typography.message)
                .foregroundStyle(DesignTokens.Foreground.primary)
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .background(DesignTokens.Surface.canvas,
                            in: RoundedRectangle(cornerRadius: DesignTokens.Radius.control))
                .overlay {
                    RoundedRectangle(cornerRadius: DesignTokens.Radius.control)
                        .strokeBorder(DesignTokens.Border.control, lineWidth: 0.5)
                        .allowsHitTesting(false)
                }
        }
    }

    private func close() {
        if let onClose {
            onClose()
        } else {
            dismiss()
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
            profile = result.teammate.profile
            savedProfile = result.teammate.profile
            error = nil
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
