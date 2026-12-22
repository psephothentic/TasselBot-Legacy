import SwiftUI

struct ModelTarget: Codable, Hashable, Identifiable {
    let connection: String
    let model: String
    var reasoningEffort: String? = nil
    var id: String { "\(connection) · \(model)" }
}

struct ModelRoles: Codable, Equatable {
    var main: ModelTarget?
    var mainFallbacks: [ModelTarget]?
    var approval: ModelTarget?
    var approvalFallbacks: [ModelTarget]?
    var image: ModelTarget?
    var video: ModelTarget?
    var agentOverrides: [String: ModelTarget]?
}

struct Provider: Decodable, Identifiable {
    let id: String
    let displayName: String
    let defaultProtocol: String
    let defaultBaseUrl: String?
    let supportedProtocols: [String]
    let routingFields: [String]
    let authMethods: [String]
    let supportsDiscovery: Bool
    let supportsImages: Bool
    let supportsVideo: Bool
    let supportsFreeOnly: Bool
    let status: String
    let statusNote: String

    var blocked: Bool { status == "unsupported_or_blocked" }
    var editable: Bool { !blocked && (authMethods.contains("api_key") || authMethods.contains("keyless_loopback")) }
}

struct ModelConnection: Decodable, Identifiable {
    let id: String
    let provider: String?
    let displayName: String
    let status: String
    let freeOnly: Bool
    let modelIds: [String]
}

struct DiscoveredModel: Decodable, Identifiable {
    let id: String
    let contextTokens: Int?
    let maxOutputTokens: Int?
    let free: Bool
    let supportedParameters: [String]
}

struct InventoryPayload: Decodable { let providers: [Provider] }
struct ModelConnectionsPayload: Decodable { let connections: [ModelConnection]; let roles: ModelRoles }
struct ModelDiscoveryPayload: Decodable { let models: [DiscoveredModel] }

struct ProviderSettingsView: View {
    @ViewState private var providers: [Provider] = []
    @ViewState private var connections: [ModelConnection] = []
    @ViewState private var roles = ModelRoles()
    @ViewState private var savedRoles = ModelRoles()
    @ViewState private var search = ""
    @ViewState private var error: String?
    @ViewState private var loading = true
    @ViewState private var working = false
    @ViewState private var adding: Provider?
    @ViewState private var configuring: ModelConnection?
    @ViewState private var disconnecting: ModelConnection?
    @ViewState private var replacingCredential: ModelConnection?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Settings").font(.title2.weight(.semibold)).accessibilityAddTraits(.isHeader)
                .padding(DesktopLayout.inset)
            if let error { IssueBanner(message: error) { Task { await load() } } }
            if loading && providers.isEmpty {
                ProgressView("Loading providers").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                TabView {
                    providerInventory.tabItem { Text("Providers") }
                    routing.tabItem { Text("Model Routing") }
                }
                .padding(.horizontal, DesktopLayout.gap)
                .padding(.bottom, DesktopLayout.gap)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .task { await load() }
        .sheet(item: $adding) { provider in
            ConnectionEditor(provider: provider) {
                adding = nil
                Task { await load() }
            }
        }
        .sheet(item: $configuring) { connection in
            ModelCardEditor(connection: connection, provider: providers.first { $0.id == connection.provider }) {
                configuring = nil
                Task { await load() }
            }
        }
        .sheet(item: $replacingCredential) { connection in
            CredentialEditor(connection: connection) {
                replacingCredential = nil
                Task { await load() }
            }
        }
        .alert("Disconnect Provider?", isPresented: Binding(
            get: { disconnecting != nil }, set: { if !$0 { disconnecting = nil } }
        ), presenting: disconnecting) { connection in
            Button("Cancel", role: .cancel) { disconnecting = nil }
            Button("Disconnect", role: .destructive) {
                disconnecting = nil
                Task { await disconnect(connection) }
            }
        } message: { connection in
            Text("Disconnect \(connection.displayName) and remove its saved credentials and routes.")
        }
    }

    private var providerInventory: some View {
        VStack(alignment: .leading, spacing: 6) {
            TextField("Search providers", text: $search)
                .textFieldStyle(.roundedBorder)
                .padding(.horizontal, DesktopLayout.gap)
                .padding(.top, DesktopLayout.gap)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: DesktopLayout.gap) {
                    Text("Connections").font(.headline).accessibilityAddTraits(.isHeader)
                    Divider()
                    if connections.isEmpty {
                        Text("No configured connections").foregroundStyle(.secondary)
                    }
                    ForEach(connections) { connection in
                        HStack {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(connection.displayName).font(.body.weight(.medium))
                                Text("\(statusTitle(connection.status))\(connection.freeOnly ? " · Free only" : "") · \(connection.modelIds.count) models")
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Models") { configuring = connection }.buttonStyle(.borderless)
                            if providers.first(where: { $0.id == connection.provider })?.authMethods.contains("api_key") == true {
                                Button("API Key…") { replacingCredential = connection }.buttonStyle(.borderless)
                            }
                            Button("Disconnect") { disconnecting = connection }.buttonStyle(.borderless)
                        }
                        .disabled(working)
                    }
                    Text("Provider Inventory").font(.headline).accessibilityAddTraits(.isHeader)
                        .padding(.top, DesktopLayout.gap)
                    Divider()
                    ForEach(filteredProviders) { provider in
                        HStack(alignment: .top) {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(provider.displayName).font(.body.weight(.medium))
                                Text(provider.blocked ? "Unavailable" : statusTitle(provider.status))
                                    .font(.caption).foregroundStyle(.secondary)
                                let capabilities = [
                                    provider.supportsDiscovery ? "Model discovery" : nil,
                                    provider.supportsImages ? "Images" : nil,
                                    provider.supportsVideo ? "Video" : nil,
                                    provider.supportsFreeOnly ? "Free-only verification" : nil,
                                ].compactMap { $0 }.joined(separator: " · ")
                                if !capabilities.isEmpty {
                                    Text(capabilities).font(.caption).foregroundStyle(.secondary)
                                }
                                if !provider.editable {
                                    Text(provider.statusNote).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                            Spacer()
                            if provider.editable {
                                Button("Connect…") { adding = provider }.buttonStyle(.borderless)
                            }
                        }
                        .padding(.vertical, 4)
                    }
                }
                .padding(DesktopLayout.gap)
            }
        }
    }

    private var routing: some View {
        Form {
            Section("Conversation Models") {
                RoutePicker(title: "Main Model", selection: $roles.main, options: targets)
                FallbackEditor(fallbacks: $roles.mainFallbacks, options: targets)
            }
            Section("Approval Models") {
                RoutePicker(title: "Approval Model", selection: $roles.approval, options: targets)
                FallbackEditor(fallbacks: $roles.approvalFallbacks, options: targets)
                Text("Approval decisions use runtime rules and your approval. The configured model route has no inference consumer yet.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Section("Media Models") {
                RoutePicker(title: "Image Model", selection: $roles.image, options: mediaTargets(video: false))
                RoutePicker(title: "Video Model", selection: $roles.video, options: mediaTargets(video: true))
                Text("Image and video routes are saved for future generation workflows.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Button("Save Model Routing") { Task { await saveRouting() } }
                .buttonStyle(.borderedProminent)
                .disabled(working || roles == savedRoles)
        }
        .formStyle(.grouped)
    }

    private var filteredProviders: [Provider] {
        providers.filter {
            search.isEmpty || $0.displayName.localizedCaseInsensitiveContains(search) || $0.id.localizedCaseInsensitiveContains(search)
        }.sorted { $0.displayName.localizedStandardCompare($1.displayName) == .orderedAscending }
    }

    private var targets: [ModelTarget] { modelTargets(connections) }

    private func mediaTargets(video: Bool) -> [ModelTarget] {
        modelTargets(connections.filter { connection in
            guard let provider = providers.first(where: { $0.id == connection.provider }) else { return false }
            return video ? provider.supportsVideo : provider.supportsImages
        })
    }

    @MainActor
    private func load() async {
        defer { loading = false }
        do {
            let inventory: InventoryPayload = try await RuntimeClient.call("list_provider_inventory")
            providers = inventory.providers
            let result: ModelConnectionsPayload = try await RuntimeClient.call("list_model_connections")
            connections = result.connections
            roles = result.roles
            savedRoles = result.roles
            error = nil
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func saveRouting() async {
        working = true
        defer { working = false }
        do {
            let _: EmptyPayload = try await RuntimeClient.call("compare_and_set_model_role_routing", [
                "expected": try wireObject(savedRoles), "roles": try wireObject(roles),
            ])
            await load()
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func disconnect(_ connection: ModelConnection) async {
        working = true
        defer { working = false }
        do {
            let _: EmptyPayload = try await RuntimeClient.call("disconnect_model_connection", ["connection_id": connection.id])
            await load()
        } catch { self.error = error.localizedDescription }
    }
}

func modelTargets(_ connections: [ModelConnection]) -> [ModelTarget] {
    connections.filter { $0.status == "connected" }.flatMap { connection in
        connection.modelIds.map { ModelTarget(connection: connection.id, model: $0) }
    }
}

struct RoutePicker: View {
    let title: String
    @Binding var selection: ModelTarget?
    let options: [ModelTarget]
    var unset = "Unconfigured"

    var body: some View {
        Picker(title, selection: $selection) {
            Text(unset).tag(nil as ModelTarget?)
            if let selection, !options.contains(selection) {
                let available = options.contains { $0.id == selection.id }
                Text(selection.id + (available ? "" : " (unavailable)")).tag(Optional(selection))
            }
            ForEach(options) { target in
                Text(target.id).tag(Optional(target))
            }
        }
    }
}

private struct FallbackEditor: View {
    @Binding var fallbacks: [ModelTarget]?
    let options: [ModelTarget]
    @ViewState private var next: ModelTarget?

    var body: some View {
        let current = fallbacks ?? []
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(current.enumerated()), id: \.offset) { index, target in
                HStack {
                    Text(target.id).lineLimit(1)
                    Spacer()
                    Button {
                        var order = current
                        order.swapAt(index, index - 1)
                        fallbacks = order
                    } label: { Image(systemName: "arrow.up") }
                    .accessibilityLabel("Move \(target.model) earlier")
                    .disabled(index == 0)
                    Button {
                        var order = current
                        order.swapAt(index, index + 1)
                        fallbacks = order
                    } label: { Image(systemName: "arrow.down") }
                    .accessibilityLabel("Move \(target.model) later")
                    .disabled(index + 1 == current.count)
                    Button {
                        var order = current
                        order.remove(at: index)
                        fallbacks = order
                    } label: { Image(systemName: "minus.circle") }
                    .accessibilityLabel("Remove fallback \(target.model)")
                }
                .buttonStyle(.borderless)
            }
            if current.count < 3 {
                HStack {
                    RoutePicker(title: "Fallback", selection: $next, options: options.filter { !current.contains($0) })
                    Button("Add") {
                        guard let next else { return }
                        fallbacks = current + [next]
                        self.next = nil
                    }
                    .disabled(next == nil)
                }
            }
        }
    }
}

private struct ConnectionEditor: View {
    let provider: Provider
    let saved: () -> Void
    @Environment(\.dismiss) private var dismiss
    @ViewState private var identifier = ""
    @ViewState private var base = ""
    @ViewState private var transport = ""
    @ViewState private var apiKey = ""
    @ViewState private var freeOnly = true
    @ViewState private var routing: [String: String] = [:]
    @ViewState private var working = false
    @ViewState private var error: String?

    var body: some View {
        Form {
            Section("Connect \(provider.displayName)") {
                TextField("Connection Name", text: $identifier)
                Picker("Protocol", selection: $transport) {
                    ForEach(provider.supportedProtocols, id: \.self) { Text(statusTitle($0)).tag($0) }
                }
                TextField("Endpoint", text: $base, prompt: Text(provider.defaultBaseUrl ?? "Provider endpoint"))
                ForEach(provider.routingFields.filter { $0 != "base_url" }, id: \.self) { field in
                    TextField(statusTitle(field), text: Binding(
                        get: { routing[field, default: ""] }, set: { routing[field] = $0 }
                    ))
                }
                if provider.authMethods.contains("api_key") {
                    SecureField("API Key", text: $apiKey)
                        .accessibilityIdentifier("providers.apiKey")
                }
                if provider.supportsFreeOnly {
                    Toggle("Verify free-only pricing", isOn: $freeOnly)
                }
            }
            if let error { Text(error).foregroundStyle(.secondary) }
            HStack {
                Button("Cancel", role: .cancel) { dismiss() }
                Spacer()
                Button("Connect") { Task { await connect() } }
                    .keyboardShortcut(.defaultAction)
                    .disabled(working || identifier.isEmpty)
            }
        }
        .formStyle(.grouped)
        .frame(width: 510)
        .onAppear {
            identifier = provider.id
            transport = provider.defaultProtocol
        }
    }

    @MainActor
    private func connect() async {
        working = true
        defer { working = false }
        let loopback = provider.authMethods.contains("keyless_loopback") && (
            base.isEmpty || ["127.0.0.1", "::1", "[::1]"].contains(URL(string: base)?.host ?? "")
        )
        var connection: [String: Any] = [
            "id": identifier.trimmingCharacters(in: .whitespacesAndNewlines),
            "provider": provider.id, "protocol": transport, "loopback": loopback,
            "use_credential_store": !loopback || !apiKey.isEmpty,
            "free_only": provider.supportsFreeOnly && freeOnly, "models": [],
        ]
        if !base.isEmpty { connection["base_url"] = base }
        for (field, value) in routing where !value.isEmpty { connection[field] = value }
        var fields: [String: Any] = ["connection": connection]
        if !apiKey.isEmpty { fields["api_key"] = apiKey }
        apiKey = ""
        do {
            let _: EmptyPayload = try await RuntimeClient.call("upsert_model_connection", fields)
            saved()
        } catch { self.error = error.localizedDescription }
    }
}

private struct ModelCardEditor: View {
    let connection: ModelConnection
    let provider: Provider?
    let saved: () -> Void
    @Environment(\.dismiss) private var dismiss
    @ViewState private var catalog: [DiscoveredModel] = []
    @ViewState private var query = ""
    @ViewState private var model = ""
    @ViewState private var context = ""
    @ViewState private var output = ""
    @ViewState private var freeVerified = false
    @ViewState private var working = false
    @ViewState private var error: String?

    var body: some View {
        VStack(alignment: .leading, spacing: DesktopLayout.gap) {
            HStack {
                Text("\(connection.displayName) Models").font(.title3.weight(.semibold))
                Spacer()
                if provider?.supportsDiscovery ?? true {
                    Button("Discover Models") { Task { await discover() } }
                        .disabled(working || connection.status != "connected")
                }
            }
            if connection.status != "connected" {
                Label(statusTitle(connection.status), systemImage: "exclamationmark.circle")
            }
            if !catalog.isEmpty {
                TextField("Filter discovered models", text: $query).textFieldStyle(.roundedBorder)
                List(catalog.filter { query.isEmpty || $0.id.localizedCaseInsensitiveContains(query) }) { item in
                    Button {
                        model = item.id
                        context = item.contextTokens.map(String.init) ?? ""
                        output = item.maxOutputTokens.map(String.init) ?? ""
                        freeVerified = item.free
                    } label: {
                        HStack {
                            Text(item.id)
                            Spacer()
                            if item.free { Text("Free").foregroundStyle(.secondary) }
                        }
                    }
                    .buttonStyle(.borderless)
                }
                .frame(height: 160)
            }
            TextField("Model ID", text: $model).textFieldStyle(.roundedBorder)
            HStack {
                TextField("Context Tokens", text: $context)
                TextField("Maximum Output Tokens", text: $output)
            }
            .textFieldStyle(.roundedBorder)
            if connection.freeOnly {
                Text("Choose a discovered free model. TasselBot verifies current pricing again before inference.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            if let error { Text(error).font(.callout).foregroundStyle(.secondary) }
            HStack {
                Button("Cancel", role: .cancel) { dismiss() }
                Spacer()
                Button("Add Model") { Task { await save() } }
                    .keyboardShortcut(.defaultAction)
                    .disabled(working || model.isEmpty || Int(context) == nil || Int(output) == nil ||
                        (connection.freeOnly && !catalog.contains { $0.id == model && $0.free } ))
            }
        }
        .padding(DesktopLayout.inset)
        .frame(width: 540)
    }

    @MainActor
    private func discover() async {
        working = true
        defer { working = false }
        do {
            let response: ModelDiscoveryPayload = try await RuntimeClient.call("discover_models", ["connection_id": connection.id])
            catalog = connection.freeOnly ? response.models.filter(\.free) : response.models
            error = catalog.isEmpty ? "No eligible models were found in this catalog." : nil
        } catch { self.error = error.localizedDescription }
    }

    @MainActor
    private func save() async {
        guard let context = Int(context), let output = Int(output) else { return }
        working = true
        defer { working = false }
        do {
            var card: [String: Any] = ["id": model, "context_tokens": context, "output_tokens": output, "stream_usage": true]
            if connection.freeOnly && freeVerified {
                card["price"] = ["input_usd_micros_per_million": 0, "output_usd_micros_per_million": 0]
            }
            let _: EmptyPayload = try await RuntimeClient.call("save_model_card", ["connection_id": connection.id, "card": card])
            saved()
        } catch { self.error = error.localizedDescription }
    }
}

private struct CredentialEditor: View {
    let connection: ModelConnection
    let saved: () -> Void
    @Environment(\.dismiss) private var dismiss
    @ViewState private var secret = ""
    @ViewState private var error: String?
    @ViewState private var working = false

    var body: some View {
        Form {
            Section("\(connection.displayName) API Key") {
                SecureField("API Key", text: $secret)
                if let error { Text(error).foregroundStyle(.secondary) }
                HStack {
                    Button("Cancel", role: .cancel) { dismiss() }
                    Spacer()
                    Button("Save API Key") { Task { await submit() } }
                        .keyboardShortcut(.defaultAction)
                        .disabled(working || secret.isEmpty)
                }
            }
        }
        .formStyle(.grouped)
        .frame(width: 430)
    }

    @MainActor
    private func submit() async {
        let key = secret
        secret = ""
        working = true
        defer { working = false }
        do {
            let _: EmptyPayload = try await RuntimeClient.call("update_model_credential", [
                "connection_id": connection.id, "api_key": key,
            ])
            saved()
        } catch { self.error = error.localizedDescription }
    }
}
