import { useState } from "react";
import { Dialog } from "../primitives/Dialog";
import { runtimeApi } from "../../runtime/client";

export function MarkerObjectiveDialog({ conversationId, onClose }: { conversationId: string; onClose: () => void }) {
  const [request, setRequest] = useState("");
  const [marker, setMarker] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [created, setCreated] = useState(false);
  return <Dialog title="New marker objective" description="Create a persistent, explicitly scoped runtime objective." onClose={onClose} className="marker-objective-dialog">{(requestClose) => <form className="marker-objective-form" onSubmit={(event) => {
    event.preventDefault();
    if (!request.trim() || !marker.trim() || saving || created) return;
    setSaving(true); setError(null);
    void runtimeApi.createMarkerObjective(conversationId, request.trim(), marker.trim()).then(() => setCreated(true)).catch((cause: unknown) => setError(cause instanceof Error ? cause.message : "The objective could not be created.")).finally(() => setSaving(false));
  }}>
    {created ? <p className="marker-objective-created" role="status">Objective created. Open Activity to review and start its marker-scoped run.</p> : <>
      <label className="teammate-editor-field"><span>Objective</span><textarea autoFocus data-dialog-initial-focus required maxLength={1000} rows={3} value={request} onChange={(event) => setRequest(event.currentTarget.value)} placeholder="Describe the marker task" /></label>
      <label className="teammate-editor-field"><span>Exact marker text</span><input required maxLength={500} value={marker} onChange={(event) => setMarker(event.currentTarget.value)} placeholder="Text to write and verify" /></label>
      <p className="marker-objective-boundary">This creates a marker-only objective. The runtime requires an explicit approval before writing its local marker artifact. It does not provide general computer execution.</p>
    </>}
    {error ? <p className="form-error" role="alert">{error}</p> : null}
    <div className="dialog-actions">{created ? <button type="button" className="primary-button" onClick={requestClose}>Done</button> : <><button type="button" className="secondary-button" onClick={requestClose} disabled={saving}>Cancel</button><button type="submit" className="primary-button" disabled={saving}>{saving ? "Creating…" : "Create objective"}</button></>}</div>
  </form>}</Dialog>;
}
