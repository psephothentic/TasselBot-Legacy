import { MoreHorizontal, PanelRightOpen } from "lucide-react";
import type { ConversationRecord, TeammateRecord } from "../../runtime/contracts";
import type { AvatarActivity } from "../teammates/Avatar";
import { Avatar } from "../teammates/Avatar";
import { ActionMenu } from "../primitives/ActionMenu";
import { IconButton } from "../primitives/IconButton";

export function ConversationHeader({
  teammate,
  conversation,
  inspectorOpen,
  canEdit,
  activity,
  onToggleInspector,
  onCreateConversation,
  onRenameConversation,
  onArchiveConversation,
  onCreateMarkerObjective,
  onOpenSettings,
}: {
  teammate: TeammateRecord;
  conversation: ConversationRecord | null;
  inspectorOpen: boolean;
  canEdit: boolean;
  activity: AvatarActivity;
  onToggleInspector: () => void;
  onCreateConversation: () => void;
  onRenameConversation: () => void;
  onArchiveConversation: () => void;
  onCreateMarkerObjective: () => void;
  onOpenSettings: () => void;
}) {
  const actions = [
    { label: "New conversation", onSelect: onCreateConversation },
    ...(conversation && teammate.profile.marker_enabled ? [{ label: "New marker objective…", onSelect: onCreateMarkerObjective }] : []),
    ...(conversation && canEdit ? [{ label: "Rename conversation…", onSelect: onRenameConversation }, { label: "Archive conversation", onSelect: onArchiveConversation }] : []),
    { label: "Settings…", onSelect: onOpenSettings },
  ];
  return (
    <header className="conversation-header">
      <Avatar teammate={teammate} size="small" activity={activity} />
      <div className="conversation-header-copy"><span className="header-name">{teammate.profile.name}</span><span className="header-conversation-title">{conversation?.title ?? "No conversation selected"}</span></div>
      <div className="header-actions">
        <ActionMenu label="Conversation options" actions={actions}><MoreHorizontal size={20} strokeWidth={1.7} aria-hidden="true" /></ActionMenu>
        <IconButton id="inspector-toggle" className="screen-toggle" label={inspectorOpen ? "Hide teammate details" : "Show teammate details"} aria-expanded={inspectorOpen} aria-controls="teammate-inspector" onClick={onToggleInspector}><PanelRightOpen size={19} strokeWidth={1.65} aria-hidden="true" /></IconButton>
      </div>
    </header>
  );
}
