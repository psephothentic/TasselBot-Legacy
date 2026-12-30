import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { Avatar } from "./Avatar";
import { Dialog } from "../primitives/Dialog";
import { avatarChoices, avatarPresentation } from "../../runtime/contracts";
import { runtimeApi } from "../../runtime/client";
import type { ModelTarget, TeammateProfile, TeammateRecord } from "../../runtime/contracts";

const blankProfile: TeammateProfile = {
  name: "", role: "General teammate", description: "", instructions: "", marker_enabled: false,
  avatar: "person.crop.circle",
};

export function TeammateEditorDialog({
  teammate,
  onSave,
  onClose,
}: {
  teammate?: TeammateRecord;
  onSave: (teammateId: string | null, profile: TeammateProfile) => Promise<TeammateRecord>;
  onClose: () => void;
}) {
  const [profile, setProfile] = useState<TeammateProfile>(() => teammate?.profile ?? blankProfile);
  const [activeTeammateId, setActiveTeammateId] = useState<string | null>(teammate?.id ?? null);
  const [avatarId, setAvatarId] = useState(() => avatarChoices.some((item) => item.id === teammate?.profile.avatar) ? teammate!.profile.avatar : blankProfile.avatar);
  const presentation = avatarPresentation(avatarId);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [modelTargets, setModelTargets] = useState<ModelTarget[]>([]);
  const [modelOverride, setModelOverride] = useState<ModelTarget | null>(null);
  const [savedOverride, setSavedOverride] = useState<ModelTarget | null>(null);
  const [overrideLoaded, setOverrideLoaded] = useState(false);
  const preview: TeammateRecord = {
    id: teammate?.id ?? "runtime-avatar-editor-preview", profile: { ...profile, avatar: avatarId },
    archived: false, generating: false, active_objectives: 0,
  };

  useEffect(() => {
    let active = true;
    void runtimeApi.listModelConnections().then((result) => {
      if (!active) return;
      setModelTargets(result.connections.filter((connection) => connection.status === "connected").flatMap((connection) => connection.model_ids.map((model) => ({ connection: connection.id, model }))));
      const selected = teammate ? result.roles.agent_overrides?.[teammate.id] ?? null : null;
      setModelOverride(selected);
      setSavedOverride(selected);
      setOverrideLoaded(true);
    }).catch((cause: unknown) => {
      if (active) setError(cause instanceof Error ? cause.message : "Teammate model settings could not be loaded.");
    });
    return () => { active = false; };
  }, [teammate?.id]);

  async function submit(event: FormEvent<HTMLFormElement>, requestClose: () => void) {
    event.preventDefault();
    const next = { ...profile, name: profile.name.trim(), role: profile.role.trim(), avatar: avatarId };
    if (!next.name || !next.role || saving) return;
    setSaving(true);
    setError(null);
    try {
      const savedTeammate = await onSave(activeTeammateId, next);
      setActiveTeammateId(savedTeammate.id);
      if (overrideLoaded && (modelOverride?.connection !== savedOverride?.connection || modelOverride?.model !== savedOverride?.model)) {
        try {
          const roles = await runtimeApi.setTeammateModel(savedTeammate.id, modelOverride);
          const updated = roles.agent_overrides?.[savedTeammate.id] ?? null;
          setModelOverride(updated);
          setSavedOverride(updated);
        } catch (cause) {
          throw new Error(`Profile was saved, but its model override was not: ${cause instanceof Error ? cause.message : "runtime error"}`);
        }
      }
      requestClose();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "The runtime could not save this teammate.");
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog
      title={activeTeammateId ? "Teammate settings" : "Create teammate"}
      description="Profile and avatar settings are saved by the local Rust runtime."
      onClose={onClose}
      className="teammate-editor-dialog"
      size="md"
    >
      {(requestClose) => (
        <form className="teammate-editor-form" onSubmit={(event) => void submit(event, requestClose)}>
          <div className="teammate-editor-layout">
            <section className="teammate-editor-preview" aria-label="Live avatar preview">
              <Avatar teammate={preview} size="large" previewAvatar={presentation} activitySource="preview" />
              <strong>{profile.name.trim() || "New teammate"}</strong>
              <span>{profile.role.trim() || "General teammate"}</span>
              <small>Preview · idle</small>
            </section>
            <div className="teammate-editor-fields">
              <label className="teammate-editor-field"><span>Name</span><input autoComplete="off" autoFocus data-dialog-initial-focus maxLength={48} required value={profile.name} onChange={(event) => {
                const name = event.currentTarget.value;
                setProfile((current) => ({ ...current, name }));
              }} /></label>
              <label className="teammate-editor-field"><span>Role</span><input autoComplete="off" maxLength={64} required value={profile.role} onChange={(event) => {
                const role = event.currentTarget.value;
                setProfile((current) => ({ ...current, role }));
              }} /></label>
              <label className="teammate-editor-field"><span>Description</span><textarea maxLength={500} rows={2} value={profile.description} onChange={(event) => {
                const description = event.currentTarget.value;
                setProfile((current) => ({ ...current, description }));
              }} /></label>
              <label className="teammate-editor-field"><span>Instructions</span><textarea maxLength={12000} rows={4} value={profile.instructions} onChange={(event) => {
                const instructions = event.currentTarget.value;
                setProfile((current) => ({ ...current, instructions }));
              }} /></label>
              <fieldset className="teammate-avatar-colors"><legend>Avatar</legend><div className="avatar-choice-grid" role="group" aria-label="Choose an avatar">
                {avatarChoices.map((item) => (
                  <button
                    className="teammate-color-choice"
                    type="button"
                    key={item.id}
                    aria-label={`${item.label} avatar`}
                    aria-pressed={avatarId === item.id}
                    onClick={() => setAvatarId(item.id)}
                  >
                    <Avatar teammate={{ ...preview, profile: { ...preview.profile, avatar: item.id } }} size="small" previewAvatar={avatarPresentation(item.id)} activitySource="preview" />
                    <span>{item.label}</span>
                  </button>
                ))}
              </div></fieldset>
              <label className="teammate-editor-field"><span>Model override</span><select value={modelOverride ? `${modelOverride.connection}\u0000${modelOverride.model}` : ""} disabled={!overrideLoaded} onChange={(event) => {
                const next = modelTargets.find((target) => `${target.connection}\u0000${target.model}` === event.currentTarget.value) ?? null;
                setModelOverride(next);
              }}><option value="">Use main model routing</option>{modelTargets.map((target) => <option key={`${target.connection}-${target.model}`} value={`${target.connection}\u0000${target.model}`}>{target.connection} · {target.model}</option>)}</select><small className="model-override-note">Conversation requests use this explicit model when selected. It will not fall back to another model.</small></label>
              <label className="teammate-marker-toggle"><input type="checkbox" checked={profile.marker_enabled} onChange={(event) => {
                const markerEnabled = event.currentTarget.checked;
                setProfile((current) => ({ ...current, marker_enabled: markerEnabled }));
              }} /><span>Enable marker-based objective actions</span></label>
            </div>
          </div>
          {error ? <p className="form-error" role="alert">{error}</p> : null}
          <div className="dialog-actions teammate-editor-actions"><button type="button" className="secondary-button" onClick={requestClose} disabled={saving}>Cancel</button><button type="submit" className="primary-button" disabled={saving}>{saving ? "Saving…" : activeTeammateId ? "Save changes" : "Create teammate"}</button></div>
        </form>
      )}
    </Dialog>
  );
}
