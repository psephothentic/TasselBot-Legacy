import { Archive, ChevronLeft, Settings2, X } from "lucide-react";
import type { TeammateRecord } from "../../runtime/contracts";
import { Avatar } from "./Avatar";
import type { AvatarActivity } from "./Avatar";
import { IconButton } from "../primitives/IconButton";

export function TeammateInspector({
  teammate,
  activity,
  transitionState,
  onClose,
  onCustomize,
  onArchive,
}: {
  teammate: TeammateRecord;
  activity: AvatarActivity;
  transitionState: "open" | "closing";
  onClose: () => void;
  onCustomize: () => void;
  onArchive: () => void;
}) {
  const activityLabel = activity === "offline" ? "Archived" : activity === "thinking" || activity === "speaking" ? "Responding" : activity === "working" ? "Objective active" : "Available";
  return (
    <aside className="inspector" id="teammate-inspector" data-transition-state={transitionState} aria-hidden={transitionState === "closing"} inert={transitionState === "closing"} aria-label={`${teammate.profile.name} details`}>
      <header className="context-toolbar">
        <IconButton label="Hide teammate details" onClick={onClose}><ChevronLeft size={19} strokeWidth={1.65} aria-hidden="true" /></IconButton>
        <div className="context-toolbar-actions">
          <IconButton label="Teammate settings" onClick={onCustomize} title="Edit profile, instructions, and avatar"><Settings2 size={18} strokeWidth={1.6} aria-hidden="true" /></IconButton>
          <IconButton label="Archive teammate" onClick={onArchive} title="Archive teammate"><Archive size={17} strokeWidth={1.6} aria-hidden="true" /></IconButton>
          <IconButton label="Close teammate details" onClick={onClose}><X size={19} strokeWidth={1.65} aria-hidden="true" /></IconButton>
        </div>
      </header>
      <div className="context-panel-scroll">
        <section className="teammate-profile-heading">
          <Avatar teammate={teammate} size="large" activity={activity} />
          <h2>{teammate.profile.name}</h2>
          <p>{teammate.profile.role}</p>
          <span className="teammate-runtime-state" data-state={activity}><i aria-hidden="true" />{activityLabel}</span>
        </section>
        {teammate.profile.description ? <section className="inspector-section"><h3>About</h3><p>{teammate.profile.description}</p></section> : null}
        {teammate.profile.instructions ? <section className="inspector-section"><h3>Instructions</h3><p className="instructions-preview">{teammate.profile.instructions}</p></section> : null}
        <section className="inspector-section"><h3>Runtime status</h3><dl className="inspector-facts"><div><dt>Activity</dt><dd>{activityLabel}</dd></div><div><dt>Active objectives</dt><dd>{teammate.active_objectives}</dd></div></dl></section>
        <section className="inspector-section"><h3>Capabilities</h3><ul className="capability-list"><li><span>Marker objective actions</span><b data-enabled={teammate.profile.marker_enabled}>{teammate.profile.marker_enabled ? "Enabled" : "Off"}</b></li><li><span>Computer use</span><b>Not implemented</b></li><li><span>Routines</span><b>Not implemented</b></li><li><span>Integrations</span><b>Not implemented</b></li></ul></section>
      </div>
    </aside>
  );
}
