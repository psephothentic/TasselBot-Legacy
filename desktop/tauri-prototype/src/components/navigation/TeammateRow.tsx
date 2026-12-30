import { memo } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import type { TeammateRecord } from "../../runtime/contracts";
import { Avatar } from "../teammates/Avatar";
import { SidebarMenuButton } from "../../vendor/rakazo/ui-web";

export const TeammateRow = memo(function TeammateRow({
  teammate,
  selected,
  preview,
  updatedAt,
  onSelect,
  onKeyDown,
  rowRef,
}: {
  teammate: TeammateRecord;
  selected: boolean;
  preview: string;
  updatedAt?: string;
  onSelect: () => void;
  onKeyDown: (event: ReactKeyboardEvent<HTMLButtonElement>) => void;
  rowRef: (node: HTMLButtonElement | null) => void;
}) {
  const activityLabel = teammate.archived ? "Archived" : teammate.generating ? "Responding" : teammate.active_objectives > 0 ? "Objective active" : "Available";
  const time = updatedAt ? new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(new Date(updatedAt)) : "";
  return (
    <SidebarMenuButton
      ref={rowRef}
      type="button"
      className="roster-row"
      isActive={selected}
      aria-pressed={selected}
      aria-label={`${teammate.profile.name}. ${teammate.profile.role}. ${activityLabel}.${preview ? ` Latest message: ${preview}.` : ""}`}
      onClick={onSelect}
      onKeyDown={onKeyDown}
    >
      <Avatar teammate={teammate} size="regular" />
      <span className="roster-copy">
        <span className="roster-name">{teammate.profile.name}</span>
        <span className="roster-preview">{preview || teammate.profile.role || activityLabel}</span>
      </span>
      <span className="roster-meta"><time>{time}</time>{teammate.generating ? <span className="roster-unread" aria-label="Generating response" /> : null}</span>
    </SidebarMenuButton>
  );
});
