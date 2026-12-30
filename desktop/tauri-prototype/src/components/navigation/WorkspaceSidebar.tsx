import { Activity, Plus, Search, Settings2 } from "lucide-react";
import { memo, useMemo, useRef } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import type { ConversationRecord, TeammateRecord } from "../../runtime/contracts";
import { TeammateRow } from "./TeammateRow";
import { Sidebar, SidebarContent, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuItem, SidebarProvider } from "../../vendor/rakazo/ui-web";

export const WorkspaceSidebar = memo(function WorkspaceSidebar({
  selectedTeammateId,
  selectedConversationId,
  search,
  teammates,
  conversations,
  lastMessageByConversation,
  connection,
  onSetSearch,
  onSelectTeammate,
  onSelectConversation,
  onCreateTeammate,
  onCreateConversation,
  onOpenActivity,
  onOpenSettings,
}: {
  selectedTeammateId: string | null;
  selectedConversationId: string | null;
  search: string;
  teammates: readonly TeammateRecord[];
  conversations: readonly ConversationRecord[];
  lastMessageByConversation: ReadonlyMap<string, { text: string; at: string }>;
  connection: "connecting" | "connected" | "disconnected";
  onSetSearch: (query: string) => void;
  onSelectTeammate: (teammateId: string) => void;
  onSelectConversation: (conversationId: string) => void;
  onCreateTeammate: () => void;
  onCreateConversation: () => void;
  onOpenActivity: () => void;
  onOpenSettings: () => void;
}) {
  const rowsRef = useRef<Array<HTMLButtonElement | null>>([]);
  const activeTeammates = useMemo(() => {
    const query = search.trim().toLocaleLowerCase();
    return teammates.filter((item) => !item.archived && (!query || `${item.profile.name} ${item.profile.role} ${item.profile.description}`.toLocaleLowerCase().includes(query)));
  }, [search, teammates]);

  function handleRowKeyDown(event: ReactKeyboardEvent<HTMLButtonElement>, index: number) {
    let target: number | null = null;
    if (event.key === "ArrowDown") target = (index + 1) % activeTeammates.length;
    if (event.key === "ArrowUp") target = (index - 1 + activeTeammates.length) % activeTeammates.length;
    if (event.key === "Home") target = 0;
    if (event.key === "End") target = activeTeammates.length - 1;
    if (target === null || activeTeammates.length < 1) return;
    event.preventDefault();
    rowsRef.current[target]?.focus();
  }

  const selectedConversations = conversations.filter((conversation) => !conversation.archived && conversation.teammate_id === selectedTeammateId);
  return (
    <SidebarProvider className="sidebar-provider-shell">
    <Sidebar collapsible="none" className="sidebar" aria-label="Teammate navigation">
      <SidebarHeader className="tassel-sidebar-header">
      <header className="sidebar-topline">
        <span className="sidebar-hidden-title">Teammates</span>
        <button className="sidebar-create-control" type="button" onClick={onCreateTeammate} title="Create teammate" aria-label="Create teammate"><Plus size={21} strokeWidth={1.65} aria-hidden="true" /></button>
      </header>
      <label className="search-field"><Search size={17} strokeWidth={1.7} aria-hidden="true" /><span className="visually-hidden">Search teammates</span><input type="search" value={search} onChange={(event) => onSetSearch(event.currentTarget.value)} placeholder="Search" /></label>
      </SidebarHeader>
      <SidebarContent className="rakazo-sidebar-content">
      <nav className="roster-scroll" aria-label="Teammates and conversations">
        <SidebarMenu className="roster-list">
          {activeTeammates.map((teammate, index) => {
            const lastMessage = conversations.filter((item) => item.teammate_id === teammate.id).map((item) => lastMessageByConversation.get(item.id)).filter((value) => value !== undefined).sort((a, b) => b.at.localeCompare(a.at))[0];
            return (
              <SidebarMenuItem key={teammate.id} className="roster-group">
                <TeammateRow
                  rowRef={(node) => { rowsRef.current[index] = node; }}
                  teammate={teammate}
                  selected={teammate.id === selectedTeammateId}
                  preview={lastMessage?.text ?? ""}
                  updatedAt={lastMessage?.at}
                  onSelect={() => onSelectTeammate(teammate.id)}
                  onKeyDown={(event) => handleRowKeyDown(event, index)}
                />
                {teammate.id === selectedTeammateId ? (
                  <div className="conversation-roster" aria-label={`${teammate.profile.name} conversations`}>
                    {selectedConversations.map((conversation) => (
                      <button key={conversation.id} type="button" className="conversation-roster-row" aria-current={conversation.id === selectedConversationId ? "page" : undefined} onClick={() => onSelectConversation(conversation.id)}>
                        <span className="conversation-roster-marker" aria-hidden="true" />
                        <span>{conversation.title || "Untitled conversation"}</span>
                      </button>
                    ))}
                    <button type="button" className="conversation-roster-create" onClick={onCreateConversation}><Plus size={14} aria-hidden="true" /><span>New conversation</span></button>
                  </div>
                ) : null}
              </SidebarMenuItem>
            );
          })}
          {activeTeammates.length === 0 ? <li className="empty-search">{connection === "connected" ? "No teammates found" : connection === "connecting" ? "Connecting to runtime…" : "Runtime is disconnected"}</li> : null}
        </SidebarMenu>
      </nav>
      </SidebarContent>
      <SidebarFooter className="sidebar-footer">
        <button type="button" className="sidebar-tool-row" onClick={onOpenActivity}><span className="sidebar-tool-icon"><Activity size={17} strokeWidth={1.7} aria-hidden="true" /></span><span>Activity</span></button>
        <button type="button" className="sidebar-tool-row" onClick={onOpenSettings}><span className="sidebar-tool-icon"><Settings2 size={18} strokeWidth={1.7} aria-hidden="true" /></span><span>Settings</span></button>
        <div className="runtime-status" data-state={connection} role="status"><span className="runtime-status-indicator" aria-hidden="true" /><span>{connection === "connected" ? "Runtime connected" : connection === "connecting" ? "Connecting to runtime…" : "Runtime disconnected"}</span></div>
      </SidebarFooter>
    </Sidebar>
    </SidebarProvider>
  );
});
