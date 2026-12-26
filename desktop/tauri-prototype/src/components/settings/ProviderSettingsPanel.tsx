import { useCallback, useEffect, useMemo, useState } from "react";
import { ChevronDown, ChevronUp, KeyRound, RefreshCw, Search, Unplug } from "lucide-react";
import { runtimeApi } from "../../runtime/client";
import type { DiscoveredModel, ModelConnection, ModelRoles, ModelTarget, ProviderRecord } from "../../runtime/contracts";

type ConnectDraft = { provider: ProviderRecord; id: string; protocol: string; baseUrl: string; apiKey: string; freeOnly: boolean; routing: Record<string, string> };

function targetId(target: ModelTarget): string { return `${target.connection}\u0000${target.model}`; }
function targetFromId(id: string, options: ModelTarget[]): ModelTarget | null { return options.find((item) => targetId(item) === id) ?? null; }
function rolesEqual(left: ModelRoles, right: ModelRoles): boolean {
  const targetEqual = (a?: ModelTarget | null, b?: ModelTarget | null) => a?.connection === b?.connection && a?.model === b?.model && a?.reasoning_effort === b?.reasoning_effort;
  const listEqual = (a?: ModelTarget[], b?: ModelTarget[]) => {
    const first = a ?? []; const second = b ?? [];
    return first.length === second.length && first.every((item, index) => targetEqual(item, second[index]));
  };
  const firstOverrides = left.agent_overrides ?? {}; const secondOverrides = right.agent_overrides ?? {};
  return targetEqual(left.main, right.main) && listEqual(left.main_fallbacks, right.main_fallbacks)
    && targetEqual(left.approval, right.approval) && listEqual(left.approval_fallbacks, right.approval_fallbacks)
    && targetEqual(left.image, right.image) && targetEqual(left.video, right.video)
    && Object.keys(firstOverrides).length === Object.keys(secondOverrides).length
    && Object.entries(firstOverrides).every(([id, value]) => targetEqual(value, secondOverrides[id]));
}
function loopbackAddress(value: string): boolean {
  if (!value.trim()) return true;
  try { const host = new URL(value).hostname; return host === "127.0.0.1" || host === "::1" || host === "localhost"; }
  catch { return false; }
}

export function ProviderSettingsPanel() {
  const [providers, setProviders] = useState<ProviderRecord[]>([]);
  const [connections, setConnections] = useState<ModelConnection[]>([]);
  const [roles, setRoles] = useState<ModelRoles>({});
  const [savedRoles, setSavedRoles] = useState<ModelRoles>({});
  const [search, setSearch] = useState("");
  const [connectDraft, setConnectDraft] = useState<ConnectDraft | null>(null);
  const [credentialConnection, setCredentialConnection] = useState<string | null>(null);
  const [credential, setCredential] = useState("");
  const [modelConnection, setModelConnection] = useState<string | null>(null);
  const [catalog, setCatalog] = useState<DiscoveredModel[]>([]);
  const [disconnectCandidate, setDisconnectCandidate] = useState<string | null>(null);
  const [modelId, setModelId] = useState("");
  const [contextTokens, setContextTokens] = useState("");
  const [outputTokens, setOutputTokens] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setError(null);
    try {
      const [inventory, configured] = await Promise.all([runtimeApi.listProviders(), runtimeApi.listModelConnections()]);
      setProviders(inventory);
      setConnections(configured.connections);
      setRoles(configured.roles);
      setSavedRoles(configured.roles);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Provider settings could not be loaded.");
    }
  }, []);

  useEffect(() => { void load(); }, [load]);
  const filteredProviders = providers.filter((provider) => `${provider.display_name} ${provider.id}`.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase()));
  const targets = useMemo(() => connections.filter((connection) => connection.status === "connected").flatMap((connection) => connection.model_ids.map((model) => ({ connection: connection.id, model }))), [connections]);

  function openConnect(provider: ProviderRecord) {
    setConnectDraft({ provider, id: `${provider.id}-main`, protocol: provider.default_protocol, baseUrl: provider.default_base_url ?? "", apiKey: "", freeOnly: provider.supports_free_only, routing: {} });
    setError(null);
  }

  async function connect() {
    const draft = connectDraft;
    if (!draft || !draft.id.trim()) return;
    setBusy(true);
    setError(null);
    const loopback = draft.provider.auth_methods.includes("keyless_loopback") && loopbackAddress(draft.baseUrl);
    const connection: Record<string, unknown> = {
      id: draft.id.trim(), provider: draft.provider.id, protocol: draft.protocol,
      loopback, use_credential_store: !loopback || Boolean(draft.apiKey),
      free_only: draft.provider.supports_free_only && draft.freeOnly, models: [],
    };
    if (draft.baseUrl.trim()) connection.base_url = draft.baseUrl.trim();
    for (const [key, value] of Object.entries(draft.routing)) if (value.trim()) connection[key] = value.trim();
    const secret = draft.apiKey;
    setConnectDraft({ ...draft, apiKey: "" });
    try {
      await runtimeApi.upsertModelConnection(connection, secret || undefined);
      setConnectDraft(null);
      await load();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Provider connection could not be saved.");
    } finally { setBusy(false); }
  }

  async function updateCredential() {
    const id = credentialConnection;
    const secret = credential;
    if (!id || !secret) return;
    setCredential("");
    setBusy(true);
    setError(null);
    try { await runtimeApi.updateCredential(id, secret); setCredentialConnection(null); await load(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "Credential could not be updated."); }
    finally { setBusy(false); }
  }

  async function disconnect(id: string) {
    setBusy(true);
    setError(null);
    try { await runtimeApi.disconnectModelConnection(id); await load(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "Provider could not be disconnected."); }
    finally { setBusy(false); }
  }

  async function discover(id: string) {
    setBusy(true);
    setError(null);
    setModelConnection(id);
    setCatalog([]);
    try {
      const models = await runtimeApi.discoverModels(id);
      const connection = connections.find((item) => item.id === id);
      setCatalog(connection?.free_only ? models.filter((item) => item.free) : models);
    } catch (cause) { setError(cause instanceof Error ? cause.message : "Model discovery failed."); }
    finally { setBusy(false); }
  }

  async function saveModelCard() {
    if (!modelConnection || !modelId.trim()) return;
    const connection = connections.find((item) => item.id === modelConnection);
    if (!connection) return;
    const context = Number(contextTokens);
    const output = Number(outputTokens);
    const discovered = catalog.find((item) => item.id === modelId && item.free);
    if (!Number.isInteger(context) || !Number.isInteger(output) || context <= 0 || output <= 0 || (connection.free_only && !discovered)) {
      setError(connection.free_only && !discovered ? "Select a model verified as free by provider discovery." : "Enter valid positive context and output token limits.");
      return;
    }
    const card: Record<string, unknown> = { id: modelId.trim(), context_tokens: context, output_tokens: output, stream_usage: true };
    if (connection.free_only && discovered) card.price = { input_usd_micros_per_million: 0, output_usd_micros_per_million: 0 };
    setBusy(true);
    setError(null);
    try { await runtimeApi.saveModelCard(modelConnection, card); setModelConnection(null); setCatalog([]); await load(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "Model card could not be saved."); }
    finally { setBusy(false); }
  }

  async function saveRouting() {
    setBusy(true);
    setError(null);
    try {
      const updated = await runtimeApi.saveModelRouting(savedRoles, roles);
      setRoles(updated.data.roles);
      setSavedRoles(updated.data.roles);
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : "Model routing changed elsewhere. Reload and review the current routes.";
      await load();
      setError(message);
    } finally { setBusy(false); }
  }

  const setRoute = (key: "main" | "approval" | "image" | "video", value: string) => setRoles((current) => ({ ...current, [key]: value ? targetFromId(value, targets) : null }));
  const routePicker = (label: string, key: "main" | "approval" | "image" | "video", notice?: string) => (
    <label className="route-setting"><span>{label}</span><select value={roles[key] ? targetId(roles[key]!) : ""} onChange={(event) => setRoute(key, event.currentTarget.value)}><option value="">Not selected</option>{targets.map((target) => <option key={targetId(target)} value={targetId(target)}>{target.connection} · {target.model}</option>)}</select>{notice ? <small>{notice}</small> : null}</label>
  );
  const setFallbacks = (key: "main_fallbacks" | "approval_fallbacks", value: ModelTarget[]) => setRoles((current) => ({ ...current, [key]: value }));
  const fallbacks = (key: "main_fallbacks" | "approval_fallbacks", label: string) => {
    const values = roles[key] ?? [];
    return <fieldset className="fallback-editor"><legend>{label} · ordered</legend>{values.map((target, index) => <div className="fallback-row" key={`${key}-${targetId(target)}`}><select aria-label={`${label} ${index + 1}`} value={targetId(target)} onChange={(event) => { const next = [...values]; const picked = targetFromId(event.currentTarget.value, targets); if (picked) next[index] = picked; setFallbacks(key, next); }}><option value="">Choose model</option>{targets.map((item) => <option key={targetId(item)} value={targetId(item)}>{item.connection} · {item.model}</option>)}</select><button type="button" aria-label={`Move ${label} ${index + 1} up`} disabled={index === 0} onClick={() => { const next = [...values]; [next[index - 1], next[index]] = [next[index]!, next[index - 1]!]; setFallbacks(key, next); }}><ChevronUp size={14} /></button><button type="button" aria-label={`Move ${label} ${index + 1} down`} disabled={index === values.length - 1} onClick={() => { const next = [...values]; [next[index], next[index + 1]] = [next[index + 1]!, next[index]!]; setFallbacks(key, next); }}><ChevronDown size={14} /></button><button type="button" aria-label={`Remove ${label} ${index + 1}`} onClick={() => setFallbacks(key, values.filter((_, itemIndex) => itemIndex !== index))}>Remove</button></div>)}<select aria-label={`Add ${label}`} value="" onChange={(event) => { const target = targetFromId(event.currentTarget.value, targets); if (target && !values.some((item) => targetId(item) === targetId(target))) setFallbacks(key, [...values, target]); }}><option value="">Add fallback model…</option>{targets.map((target) => <option key={targetId(target)} value={targetId(target)}>{target.connection} · {target.model}</option>)}</select></fieldset>;
  };

  return (
    <div className="provider-settings-panel">
      <div className="provider-settings-heading"><div><h2>Model providers</h2><p>Credentials stay in the runtime credential store. Model routes change only when saved here.</p></div><button type="button" className="quiet-button" onClick={() => void load()} disabled={busy} aria-label="Refresh providers"><RefreshCw size={15} /></button></div>
      {error ? <p className="provider-settings-error" role="alert">{error}</p> : null}
      <div className="provider-settings-columns">
        <section className="provider-settings-column" aria-label="Provider connections">
          <label className="provider-search"><Search size={14} aria-hidden="true" /><input value={search} onChange={(event) => setSearch(event.currentTarget.value)} placeholder="Search providers" aria-label="Search providers" /></label>
          <h3>Connections</h3>
          {connections.length ? connections.map((connection) => (
            <div className="provider-connection" key={connection.id}>
              <div className="provider-connection-main"><strong>{connection.display_name}</strong><small>{connection.status}{connection.free_only ? " · Free-only verification" : ""} · {connection.model_ids.length} models</small></div>
              {providers.find((provider) => provider.id === connection.provider)?.supports_discovery ? <button type="button" className="quiet-button" onClick={() => void discover(connection.id)} disabled={busy}>Discover</button> : null}
              <button type="button" className="quiet-button" onClick={() => setModelConnection(modelConnection === connection.id ? null : connection.id)}>Add model</button>
              {providers.find((provider) => provider.id === connection.provider)?.auth_methods.includes("api_key") ? <button type="button" className="quiet-button" onClick={() => { setCredentialConnection(connection.id); setCredential(""); }}>API key…</button> : null}
              {disconnectCandidate === connection.id ? <div className="provider-disconnect-confirm" role="group" aria-label={`Confirm disconnect ${connection.display_name}`}><span>Remove credentials and routes?</span><button type="button" onClick={() => { setDisconnectCandidate(null); void disconnect(connection.id); }} disabled={busy}>Confirm</button><button type="button" onClick={() => setDisconnectCandidate(null)}>Cancel</button></div> : <button type="button" className="quiet-button destructive-text" onClick={() => setDisconnectCandidate(connection.id)} disabled={busy} aria-label={`Disconnect ${connection.display_name}`}><Unplug size={14} /> Disconnect</button>}
              {credentialConnection === connection.id ? <div className="credential-entry"><KeyRound size={14} aria-hidden="true" /><input type="password" autoComplete="new-password" value={credential} onChange={(event) => setCredential(event.currentTarget.value)} placeholder="New API key" aria-label={`New API key for ${connection.display_name}`} /><button type="button" onClick={() => void updateCredential()} disabled={busy || !credential}>Save</button></div> : null}
              {modelConnection === connection.id ? <div className="model-card-entry">
                {catalog.length ? <label><span>Discovered model</span><select value={modelId} onChange={(event) => { setModelId(event.currentTarget.value); const model = catalog.find((item) => item.id === event.currentTarget.value); setContextTokens(model?.context_tokens?.toString() ?? ""); setOutputTokens(model?.max_output_tokens?.toString() ?? ""); }}><option value="">Choose a discovered model</option>{catalog.map((item) => <option key={item.id} value={item.id}>{item.id}{item.free ? " · Free" : ""}</option>)}</select></label> : <button type="button" className="quiet-button" onClick={() => void discover(connection.id)} disabled={busy}>Discover models</button>}
                <label><span>Model ID</span><input value={modelId} onChange={(event) => setModelId(event.currentTarget.value)} /></label><div className="model-token-limits"><label><span>Context tokens</span><input inputMode="numeric" value={contextTokens} onChange={(event) => setContextTokens(event.currentTarget.value)} /></label><label><span>Output tokens</span><input inputMode="numeric" value={outputTokens} onChange={(event) => setOutputTokens(event.currentTarget.value)} /></label></div>
                {connection.free_only ? <small className="provider-note">Free-only connections accept discovered models marked free. Runtime pricing is checked again before inference.</small> : null}
                <div className="provider-inline-actions"><button type="button" className="quiet-button" onClick={() => { setModelConnection(null); setCatalog([]); }}>Cancel</button><button type="button" className="primary-button" onClick={() => void saveModelCard()} disabled={busy || !modelId.trim()}>Save model</button></div>
              </div> : null}
            </div>
          )) : <p className="provider-empty">No provider connections configured.</p>}
          <h3 className="provider-inventory-title">Provider inventory</h3>
          <div className="provider-inventory-list">{filteredProviders.map((provider) => {
            const connected = connections.some((connection) => connection.provider === provider.id);
            const unavailable = provider.status === "unsupported_or_blocked" || !provider.auth_methods.some((method) => method === "api_key" || method === "keyless_loopback");
            return <div className="provider-inventory-row" key={provider.id}><div><strong>{provider.display_name}</strong><small>{unavailable ? "Unavailable" : provider.status.replaceAll("_", " ")}</small>{unavailable ? <small>{provider.status_note}</small> : null}</div>{unavailable ? <span className="provider-unavailable">Unavailable</span> : <button type="button" className="quiet-button" onClick={() => openConnect(provider)}>{connected ? "Add connection…" : "Connect…"}</button>}</div>;
          })}</div>
        </section>
        <section className="provider-settings-column provider-routing-column" aria-label="Model routing">
          <h3>Model routing</h3>
          {routePicker("Main model", "main")}
          {fallbacks("main_fallbacks", "Main fallbacks")}
          {routePicker("Approval model", "approval", "This route has no inference consumer yet; deterministic runtime authorization remains authoritative.")}
          {fallbacks("approval_fallbacks", "Approval fallbacks")}
          {routePicker("Image model", "image", "Saved for a future image workflow; no inference consumer is connected.")}
          {routePicker("Video model", "video", "Saved for a future video workflow; no inference consumer is connected.")}
          <button type="button" className="primary-button save-routing-button" onClick={() => void saveRouting()} disabled={busy || rolesEqual(roles, savedRoles)}>Save model routing</button>
          {connectDraft ? <div className="connection-editor" role="group" aria-label={`Connect ${connectDraft.provider.display_name}`}>
            <h3>Connect {connectDraft.provider.display_name}</h3>
            <label><span>Connection ID</span><input value={connectDraft.id} onChange={(event) => setConnectDraft({ ...connectDraft, id: event.currentTarget.value })} /></label>
            <label><span>Protocol</span><select value={connectDraft.protocol} onChange={(event) => setConnectDraft({ ...connectDraft, protocol: event.currentTarget.value })}>{connectDraft.provider.supported_protocols.map((protocol) => <option key={protocol} value={protocol}>{protocol}</option>)}</select></label>
            <label><span>Endpoint</span><input value={connectDraft.baseUrl} placeholder={connectDraft.provider.default_base_url ?? "Provider endpoint"} onChange={(event) => setConnectDraft({ ...connectDraft, baseUrl: event.currentTarget.value })} /></label>
            {connectDraft.provider.routing_fields.filter((field) => field !== "base_url").map((field) => <label key={field}><span>{field.replaceAll("_", " ")}</span><input value={connectDraft.routing[field] ?? ""} onChange={(event) => setConnectDraft({ ...connectDraft, routing: { ...connectDraft.routing, [field]: event.currentTarget.value } })} /></label>)}
            {connectDraft.provider.auth_methods.includes("api_key") ? <label><span>API key</span><input type="password" autoComplete="new-password" value={connectDraft.apiKey} onChange={(event) => setConnectDraft({ ...connectDraft, apiKey: event.currentTarget.value })} /></label> : null}
            {connectDraft.provider.supports_free_only ? <label className="free-only-toggle"><input type="checkbox" checked={connectDraft.freeOnly} onChange={(event) => setConnectDraft({ ...connectDraft, freeOnly: event.currentTarget.checked })} /><span>Verify free-only pricing</span></label> : null}
            <div className="provider-inline-actions"><button type="button" className="quiet-button" onClick={() => setConnectDraft(null)}>Cancel</button><button type="button" className="primary-button" disabled={busy} onClick={() => void connect()}>{busy ? "Connecting…" : "Connect"}</button></div>
          </div> : null}
          <p className="provider-note">No route is activated automatically. Fallback order is explicit. Credentials are passed to the Rust runtime and are not written to webview storage.</p>
        </section>
      </div>
    </div>
  );
}
