import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Check, CircleAlert, Pause, Play, RefreshCw, X } from "lucide-react";
import { Dialog } from "../primitives/Dialog";
import { runtimeApi } from "../../runtime/client";
import type { ApprovalRecord, ArtifactRecord, ConversationObjectiveLink, ObjectiveRecord, RunEvent, RunRecord, TeammateRecord } from "../../runtime/contracts";

type ActivityState = { approvals: ApprovalRecord[]; artifacts: ArtifactRecord[] };
type EventDetail = { summary?: string; reason?: string; evidence?: string; outcome?: string; decision?: string; preview?: string };
const terminalStatuses = new Set(["completed", "failed", "cancelled"]);
const pausableStatuses = new Set(["running", "waiting_for_approval", "planning", "ready", "verifying", "blocked", "needs_review", "retry_wait"]);

function title(value: string): string { return value.replaceAll("_", " ").replace(/\b\w/g, (letter) => letter.toUpperCase()); }
function eventDetail(payload: Record<string, unknown>): string | null {
  const details = payload as EventDetail;
  return details.summary ?? details.evidence ?? details.reason ?? details.outcome ?? details.decision ?? null;
}

export function ActivityDialog({ onClose }: { onClose: () => void }) {
  const [objectives, setObjectives] = useState<ObjectiveRecord[]>([]);
  const [links, setLinks] = useState<ConversationObjectiveLink[]>([]);
  const [teammates, setTeammates] = useState<TeammateRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [run, setRun] = useState<RunRecord | null>(null);
  const [events, setEvents] = useState<RunEvent[]>([]);
  const [activity, setActivity] = useState<ActivityState>({ approvals: [], artifacts: [] });
  const [conversationTitle, setConversationTitle] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestEpoch = useRef(0);
  const selected = objectives.find((item) => item.id === selectedId) ?? null;
  const teammate = selected ? teammates.find((item) => item.id === selected.agent_id) : undefined;
  const conversationId = links.find((item) => item.objective_id === selectedId)?.conversation_id ?? null;

  const refreshObjectives = useCallback(async () => {
    setError(null);
    try {
      const [next, allTeammates] = await Promise.all([runtimeApi.listObjectives(100), runtimeApi.listTeammates()]);
      const related = await runtimeApi.listObjectiveLinks(next.map((item) => item.id));
      setObjectives(next);
      setTeammates(allTeammates);
      setLinks(related);
      setSelectedId((current) => current && next.some((item) => item.id === current) ? current : next.find((item) => item.status === "active")?.id ?? next[0]?.id ?? null);
    } catch (cause) { setError(cause instanceof Error ? cause.message : "Objective activity could not be loaded."); }
    finally { setLoading(false); }
  }, []);

  const refreshDetail = useCallback(async (objective: ObjectiveRecord) => {
    const requestId = ++requestEpoch.current;
    try {
      const [nextRun, nextEvents, nextActivity] = await Promise.all([
        runtimeApi.getRun(objective.current_run_id),
        runtimeApi.listEvents(objective.current_run_id, 0, 100),
        runtimeApi.getRunActivity(objective.current_run_id),
      ]);
      if (requestId !== requestEpoch.current) return;
      setRun(nextRun);
      setEvents(nextEvents.events);
      setActivity(nextActivity);
      if (conversationId) {
        const conversation = await runtimeApi.getConversation(conversationId);
        if (requestId === requestEpoch.current) setConversationTitle(conversation.title);
      } else setConversationTitle(null);
    } catch (cause) {
      if (requestId === requestEpoch.current) setError(cause instanceof Error ? cause.message : "Run activity could not be refreshed.");
    }
  }, [conversationId]);

  useEffect(() => { void refreshObjectives(); }, [refreshObjectives]);
  useEffect(() => {
    setRun(null); setEvents([]); setActivity({ approvals: [], artifacts: [] }); setConversationTitle(null);
    if (selected) void refreshDetail(selected);
    else requestEpoch.current += 1;
  }, [refreshDetail, selectedId]);
  useEffect(() => {
    if (!selected || terminalStatuses.has(run?.status ?? "")) return;
    const timer = window.setInterval(() => void refreshDetail(selected), 3000);
    return () => window.clearInterval(timer);
  }, [refreshDetail, run?.status, selected]);

  const controls = useMemo(() => {
    const status = run?.status;
    return {
      canStart: status === "queued",
      canResume: status === "paused",
      canPause: status ? pausableStatuses.has(status) : false,
      canCancel: status ? !terminalStatuses.has(status) : false,
    };
  }, [run?.status]);

  async function command(type: "start_run" | "pause_run" | "resume_run" | "cancel_run", runId: string) {
    setWorking(true); setError(null);
    try { await runtimeApi.runCommand(type, runId); if (selected) await refreshDetail(selected); await refreshObjectives(); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "The objective control failed."); }
    finally { setWorking(false); }
  }

  async function decide(approvalId: string, allow: boolean) {
    setWorking(true); setError(null);
    try { await runtimeApi.approve(approvalId, allow); if (selected) await refreshDetail(selected); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "The approval decision failed."); }
    finally { setWorking(false); }
  }

  return <Dialog title="Activity" description="Persisted marker objectives, run status, approvals and evidence." onClose={onClose} className="activity-dialog" size="xl">
    {() => <div className="activity-layout">
      <nav className="activity-list" aria-label="Objectives">
        <div className="activity-list-heading"><h2>Objectives</h2><button type="button" className="quiet-button" onClick={() => void refreshObjectives()} aria-label="Refresh objectives"><RefreshCw size={14} /></button></div>
        {loading ? <p className="activity-empty">Loading objective history…</p> : objectives.length === 0 ? <p className="activity-empty">No objectives yet. A marker objective can be created from a conversation when marker actions are enabled for its teammate.</p> : <>
          <h3>Active</h3>{objectives.filter((item) => item.status === "active").map((item) => <button key={item.id} type="button" className="activity-objective-row" aria-current={item.id === selectedId ? "true" : undefined} onClick={() => setSelectedId(item.id)}><strong>{item.request}</strong><small>{title(item.status)}</small></button>)}
          <h3>History</h3>{objectives.filter((item) => item.status !== "active").map((item) => <button key={item.id} type="button" className="activity-objective-row" aria-current={item.id === selectedId ? "true" : undefined} onClick={() => setSelectedId(item.id)}><strong>{item.request}</strong><small>{title(item.status)}</small></button>)}
        </>}
      </nav>
      <section className="activity-detail" aria-label="Objective details">
        {selected ? <>
          <header className="activity-detail-heading"><div><h2>{selected.request}</h2><p>{teammate?.profile.name ?? "Unknown teammate"}{conversationTitle ? ` · ${conversationTitle}` : conversationId ? ` · Conversation ${conversationId.slice(0, 8)}` : ""}</p></div><span className="activity-status">{title(run?.status ?? selected.status)}</span></header>
          {error ? <p className="provider-settings-error" role="alert">{error}</p> : null}
          {run?.error ? <section className="activity-detail-section"><h3>Failure</h3><p className="activity-failure">{run.error}</p></section> : null}
          {run?.outcome ? <section className="activity-detail-section"><h3>Outcome</h3><p>{run.outcome}</p></section> : null}
          {run ? <div className="activity-controls">
            {controls.canStart ? <button type="button" className="quiet-button" disabled={working} onClick={() => void command("start_run", run.id)}><Play size={14} /> Start</button> : null}
            {controls.canResume ? <button type="button" className="quiet-button" disabled={working} onClick={() => void command("resume_run", run.id)}><Play size={14} /> Resume</button> : null}
            {controls.canPause ? <button type="button" className="quiet-button" disabled={working} onClick={() => void command("pause_run", run.id)}><Pause size={14} /> Pause</button> : null}
            {controls.canCancel ? <button type="button" className="quiet-button destructive-text" disabled={working} onClick={() => void command("cancel_run", run.id)}><X size={14} /> Cancel</button> : null}
          </div> : null}
          {activity.approvals.length ? <section className="activity-detail-section"><h3>Approval requests</h3>{activity.approvals.map((approval) => <div className="activity-approval" key={approval.id}><div><strong>{title(approval.status)}</strong><p>{approval.target_resource}</p></div>{approval.status === "requested" ? <div className="activity-approval-actions"><button type="button" disabled={working} onClick={() => void decide(approval.id, true)}>Approve</button><button type="button" disabled={working} onClick={() => void decide(approval.id, false)}>Deny</button></div> : null}</div>)}</section> : null}
          {activity.artifacts.length ? <section className="activity-detail-section"><h3>Artifacts and evidence</h3>{activity.artifacts.map((artifact: ArtifactRecord) => <div className="activity-artifact" key={artifact.id}><Check size={14} /><span>{artifact.path ?? artifact.id}</span></div>)}</section> : null}
          {events.length ? <section className="activity-detail-section"><h3>Run events</h3><ol className="activity-event-list">{[...events].reverse().map((event) => <li key={event.sequence}><strong>{title(event.event_type)}</strong>{eventDetail(event.payload) ? <p>{eventDetail(event.payload)}</p> : null}<time dateTime={event.occurred_at}>{event.occurred_at}</time></li>)}</ol></section> : <p className="activity-empty">No persisted run events yet.</p>}
        </> : <div className="activity-empty activity-no-selection"><CircleAlert size={20} /><p>{loading ? "Loading objectives" : "Select an objective to review its runtime state."}</p></div>}
      </section>
    </div>}
  </Dialog>;
}
