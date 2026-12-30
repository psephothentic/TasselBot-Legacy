import { useCallback, useMemo, useState } from "react";
import { ConversationCanvas } from "../components/conversations/ConversationCanvas";
import { ConversationHeader } from "../components/conversations/ConversationHeader";
import { WorkspaceSidebar } from "../components/navigation/WorkspaceSidebar";
import { Dialog } from "../components/primitives/Dialog";
import { TeammateEditorDialog } from "../components/teammates/TeammateEditorDialog";
import { TeammateInspector } from "../components/teammates/TeammateInspector";
import { ProviderSettingsPanel } from "../components/settings/ProviderSettingsPanel";
import { ActivityDialog } from "../components/activity/ActivityDialog";
import { MarkerObjectiveDialog } from "../components/activity/MarkerObjectiveDialog";
import { useExitPresence } from "../hooks/useExitPresence";
import { useRuntimeWorkspace } from "../runtime/useRuntimeWorkspace";
import { teammateActivity } from "../runtime/contracts";
import type { TeammateProfile } from "../runtime/contracts";

type ConfirmAction = { kind: "archive-teammate"; id: string; label: string } | { kind: "archive-conversation"; id: string; label: string };

function AppSettingsDialog({
  appearance,
  onAppearance,
  connection,
  runtimeVersion,
  onClose,
}: {
  appearance: "light" | "dark";
  onAppearance: (next: "light" | "dark") => void;
  connection: "connecting" | "connected" | "disconnected";
  runtimeVersion?: string;
  onClose: () => void;
}) {
  const [tab, setTab] = useState<"general" | "models">("general");
  return (
    <Dialog title="Settings" description="Appearance and local runtime status." onClose={onClose} className="app-settings-dialog" size="xl">
      {() => <div className="app-settings-content">
        <div className="settings-tabs" role="tablist" aria-label="Settings sections">
          <button type="button" role="tab" aria-selected={tab === "general"} onClick={() => setTab("general")}>General</button>
          <button type="button" role="tab" aria-selected={tab === "models"} onClick={() => setTab("models")}>Models & providers</button>
        </div>
        {tab === "general" ? <>
          <fieldset className="appearance-options"><legend>Appearance</legend>
            {(["light", "dark"] as const).map((value) => <label key={value}><input type="radio" name="appearance" checked={appearance === value} onChange={() => onAppearance(value)} /><span>{value === "light" ? "Light" : "Dark"}</span></label>)}
          </fieldset>
          <section className="settings-runtime-section"><h3>Local runtime</h3><p>{connection === "connected" ? `Connected${runtimeVersion ? ` · ${runtimeVersion}` : ""}` : connection === "connecting" ? "Connecting to the authenticated local runtime…" : "Disconnected. Durable workspace state is unavailable until the runtime starts."}</p><small>Credentials and durable state remain in the Rust runtime. The webview receives only typed command results.</small></section>
        </> : <ProviderSettingsPanel />}
      </div>}
    </Dialog>
  );
}

function RenameConversationDialog({
  initialTitle,
  onSave,
  onClose,
}: {
  initialTitle: string;
  onSave: (title: string) => Promise<void>;
  onClose: () => void;
}) {
  const [title, setTitle] = useState(initialTitle);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  return <Dialog title="Rename conversation" onClose={onClose} className="rename-conversation-dialog">{(requestClose) => <form className="rename-conversation-form" onSubmit={(event) => {
    event.preventDefault();
    const trimmed = title.trim();
    if (!trimmed || saving) return;
    setSaving(true);
    void onSave(trimmed).then(requestClose).catch((cause: unknown) => setError(cause instanceof Error ? cause.message : "Could not rename conversation.")).finally(() => setSaving(false));
  }}><label className="teammate-editor-field"><span>Conversation title</span><input autoFocus data-dialog-initial-focus maxLength={200} required value={title} onChange={(event) => setTitle(event.currentTarget.value)} /></label>{error ? <p className="form-error" role="alert">{error}</p> : null}<div className="dialog-actions"><button type="button" className="secondary-button" onClick={requestClose} disabled={saving}>Cancel</button><button type="submit" className="primary-button" disabled={saving}>{saving ? "Saving…" : "Save"}</button></div></form>}</Dialog>;
}

export function App() {
  const workspace = useRuntimeWorkspace();
  const [search, setSearch] = useState("");
  const [inspectorOpen, setInspectorOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [activityOpen, setActivityOpen] = useState(false);
  const [objectiveConversationId, setObjectiveConversationId] = useState<string | null>(null);
  const [editorMode, setEditorMode] = useState<"create" | "edit" | null>(null);
  const [renameOpen, setRenameOpen] = useState(false);
  const [confirmAction, setConfirmAction] = useState<ConfirmAction | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const teammate = workspace.teammates.find((item) => item.id === workspace.selectedTeammateId && !item.archived) ?? null;
  const conversation = workspace.conversations.find((item) => item.id === workspace.selectedConversationId && !item.archived) ?? null;
  const inspectorMounted = useExitPresence(inspectorOpen, 180);
  const streamingText = workspace.streamingMessage?.parts.map((part) => part.type === "text" ? part.text : "").join("") ?? "";
  const hasSelectedStream = Boolean(teammate && conversation?.teammate_id === teammate.id && workspace.streamingMessage);
  const activity = teammate
    ? hasSelectedStream ? streamingText ? "speaking" : "thinking" : teammateActivity(teammate)
    : "idle";
  const lastMessageByConversation = useMemo(() => {
    const last = workspace.messages.at(-1);
    const text = last?.parts.map((part) => part.type === "text" ? part.text : "").join(" ").replace(/\s+/g, " ").trim();
    const entries = workspace.conversations.map((item) => [item.id, item.id === last?.conversation_id && text ? { text: text.slice(0, 86), at: last.created_at } : { text: item.title, at: item.updated_at }] as const);
    return new Map(entries);
  }, [workspace.conversations, workspace.messages]);

  const closeInspector = useCallback(() => {
    document.getElementById("inspector-toggle")?.focus();
    setInspectorOpen(false);
  }, []);

  const createConversation = useCallback(() => {
    setActionError(null);
    if (teammate) void workspace.createConversation(teammate.id).catch((cause: unknown) => setActionError(cause instanceof Error ? cause.message : "Could not create the conversation."));
  }, [teammate, workspace.createConversation]);

  async function saveTeammate(teammateId: string | null, profile: TeammateProfile) {
    return workspace.saveTeammate(teammateId, profile);
  }

  async function performConfirm() {
    if (!confirmAction) return;
    const action = confirmAction;
    setConfirmAction(null);
    setActionError(null);
    try {
      if (action.kind === "archive-teammate") await workspace.archiveTeammate(action.id);
      else await workspace.archiveConversation(action.id);
    } catch (cause) {
      setActionError(cause instanceof Error ? cause.message : "The archive operation failed.");
    }
  }

  return (
    <main className="app-shell" data-inspector-open={inspectorOpen} data-inspector-mounted={inspectorMounted}>
      <WorkspaceSidebar
        selectedTeammateId={teammate?.id ?? null}
        selectedConversationId={conversation?.id ?? null}
        search={search}
        teammates={workspace.teammates}
        conversations={workspace.conversations}
        lastMessageByConversation={lastMessageByConversation}
        connection={workspace.connection}
        onSetSearch={setSearch}
        onSelectTeammate={(id) => void workspace.selectTeammate(id)}
        onSelectConversation={(id) => void workspace.selectConversation(id)}
        onCreateTeammate={() => setEditorMode("create")}
        onCreateConversation={createConversation}
        onOpenActivity={() => setActivityOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
      />
      <section className="workspace" aria-label={teammate ? `Conversation with ${teammate.profile.name}` : "TasselBot workspace"}>
        {teammate ? <>
          <ConversationHeader
            teammate={teammate}
            conversation={conversation}
            inspectorOpen={inspectorOpen}
            canEdit={workspace.connection === "connected"}
            activity={activity}
            onToggleInspector={() => setInspectorOpen((open) => !open)}
            onCreateConversation={createConversation}
            onRenameConversation={() => setRenameOpen(true)}
            onArchiveConversation={() => conversation && setConfirmAction({ kind: "archive-conversation", id: conversation.id, label: conversation.title || "Untitled conversation" })}
            onCreateMarkerObjective={() => conversation && setObjectiveConversationId(conversation.id)}
            onOpenSettings={() => setSettingsOpen(true)}
          />
          <ConversationCanvas
            teammate={teammate}
            conversation={conversation}
            messages={workspace.messages}
            hasOlder={workspace.hasOlder}
            loading={workspace.loadingConversation}
            loadingOlder={workspace.loadingOlder}
            error={actionError ?? workspace.error}
            streamingMessage={workspace.streamingMessage}
            onSend={workspace.sendMessage}
            onStop={async (id) => { setActionError(null); try { return await workspace.stopMessage(id); } catch (cause) { setActionError(cause instanceof Error ? cause.message : "Could not stop generation."); throw cause; } }}
            onRepeat={async (message, mode) => { setActionError(null); try { return await workspace.repeatMessage(message, mode); } catch (cause) { setActionError(cause instanceof Error ? cause.message : "Could not repeat this response."); throw cause; } }}
            onLoadOlder={workspace.loadOlder}
          />
          {inspectorMounted ? <TeammateInspector
            teammate={teammate}
            activity={activity}
            transitionState={inspectorOpen ? "open" : "closing"}
            onClose={closeInspector}
            onCustomize={() => setEditorMode("edit")}
            onArchive={() => setConfirmAction({ kind: "archive-teammate", id: teammate.id, label: teammate.profile.name })}
          /> : null}
        </> : (
          <section className="workspace-unavailable" aria-live="polite">
            <div className="workspace-unavailable-mark" aria-hidden="true">T</div>
            <h1>{workspace.connection === "connected" ? "Your teammates" : workspace.connection === "connecting" ? "Connecting to TasselBot" : "TasselBot runtime unavailable"}</h1>
            <p>{workspace.connection === "connected" ? "Create a teammate to start a durable conversation." : workspace.connection === "connecting" ? "Starting or checking the authenticated local Rust runtime…" : "The local Rust runtime is unavailable. Your saved workspace remains on this device."}</p>
            {workspace.connection === "connected" ? <button className="primary-button" type="button" onClick={() => setEditorMode("create")}>Create teammate</button> : workspace.connection === "disconnected" ? <button className="primary-button" type="button" onClick={() => void workspace.refresh()}>Reconnect</button> : null}
            {workspace.error ? <p className="workspace-error" role="status">{workspace.error}</p> : null}
          </section>
        )}
      </section>

      {settingsOpen ? <AppSettingsDialog appearance={workspace.appearance} onAppearance={workspace.setAppearance} connection={workspace.connection} runtimeVersion={workspace.health?.runtime_version} onClose={() => setSettingsOpen(false)} /> : null}
      {activityOpen ? <ActivityDialog onClose={() => setActivityOpen(false)} /> : null}
      {objectiveConversationId ? <MarkerObjectiveDialog conversationId={objectiveConversationId} onClose={() => setObjectiveConversationId(null)} /> : null}
      {editorMode ? <TeammateEditorDialog teammate={editorMode === "edit" ? teammate ?? undefined : undefined} onSave={saveTeammate} onClose={() => setEditorMode(null)} /> : null}
      {renameOpen && conversation ? <RenameConversationDialog initialTitle={conversation.title} onSave={(title) => workspace.renameConversation(conversation.id, title)} onClose={() => setRenameOpen(false)} /> : null}
      {confirmAction ? <Dialog title={confirmAction.kind === "archive-teammate" ? "Archive teammate?" : "Archive conversation?"} description={`${confirmAction.label} will be archived by the local runtime. Existing message history remains stored.`} onClose={() => setConfirmAction(null)} className="confirm-dialog">{(requestClose) => <div className="dialog-actions"><button type="button" className="secondary-button" onClick={requestClose}>Cancel</button><button type="button" className="primary-button destructive-button" onClick={() => void performConfirm()}>Archive</button></div>}</Dialog> : null}
    </main>
  );
}
