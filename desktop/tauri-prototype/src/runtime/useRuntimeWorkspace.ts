import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { runtimeApi } from "./client";
import type { ConversationRecord, MessageRecord, RuntimeHealth, TeammateProfile, TeammateRecord } from "./contracts";
import { isCurrentSelection, mergeMessagesByRevision, reconcileConversationPage } from "./messageState";

type ConnectionState = "connecting" | "connected" | "disconnected";
type WorkspaceState = {
  connection: ConnectionState;
  health: RuntimeHealth | null;
  error: string | null;
  teammates: TeammateRecord[];
  selectedTeammateId: string | null;
  conversations: ConversationRecord[];
  selectedConversationId: string | null;
  messages: MessageRecord[];
  hasOlder: boolean;
  loadingConversation: boolean;
  loadingOlder: boolean;
};

const initialState: WorkspaceState = {
  connection: "connecting", health: null, error: null, teammates: [], selectedTeammateId: null,
  conversations: [], selectedConversationId: null, messages: [], hasOlder: false,
  loadingConversation: false, loadingOlder: false,
};

export function useRuntimeWorkspace() {
  const [state, setState] = useState(initialState);
  const [appearance, setAppearance] = useState<"light" | "dark">(() =>
    window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  const selectionEpoch = useRef(0);
  const pageEpoch = useRef(0);
  const refreshEpoch = useRef(0);
  const messageRevisions = useRef(new Map<string, number>());
  const runtimeInstanceId = useRef<string | null>(null);
  const selectionRef = useRef({ teammateId: null as string | null, conversationId: null as string | null });

  useEffect(() => {
    selectionRef.current = {
      teammateId: state.selectedTeammateId,
      conversationId: state.selectedConversationId,
    };
  }, [state.selectedTeammateId, state.selectedConversationId]);

  const loadPage = useCallback(async (conversationId: string, beforePosition?: number, preserveScroll = false) => {
    if (selectionRef.current.conversationId !== conversationId) return;
    if (!preserveScroll) setState((current) => ({ ...current, loadingConversation: true, error: null }));
    else setState((current) => ({ ...current, loadingOlder: true, error: null }));
    const epoch = ++pageEpoch.current;
    try {
      let page = await runtimeApi.readConversation(conversationId, beforePosition);
      if (!isCurrentSelection(epoch, pageEpoch.current, conversationId, selectionRef.current.conversationId)) return;
      const runtimeChanged = runtimeInstanceId.current !== null && runtimeInstanceId.current !== page.runtime_instance_id;
      if (runtimeChanged && preserveScroll) {
        page = await runtimeApi.readConversation(conversationId);
        if (!isCurrentSelection(epoch, pageEpoch.current, conversationId, selectionRef.current.conversationId)) return;
      }
      runtimeInstanceId.current = page.runtime_instance_id;
      if (runtimeChanged) {
        messageRevisions.current.clear();
      }
      setState((current) => {
        if (current.selectedConversationId !== conversationId) return current;
        const nextMessages = reconcileConversationPage(current.messages, page.messages, page.has_older, runtimeChanged, preserveScroll);
        for (const message of page.messages) {
          messageRevisions.current.set(message.id, Math.max(messageRevisions.current.get(message.id) ?? -1, message.revision));
        }
        return {
          ...current,
          messages: nextMessages,
          hasOlder: page.has_older,
          loadingConversation: false,
          loadingOlder: false,
          error: null,
        };
      });
    } catch (error) {
      if (epoch !== pageEpoch.current) return;
      setState((current) => ({
        ...current,
        loadingConversation: false,
        loadingOlder: false,
        error: error instanceof Error ? error.message : "Could not load this conversation.",
      }));
    }
  }, []);

  const refreshTeammates = useCallback(async () => {
    const refreshId = ++refreshEpoch.current;
    const selectionAtStart = selectionEpoch.current;
    setState((current) => ({ ...current, connection: "connecting", error: null }));
    try {
      const [health, teammates] = await Promise.all([runtimeApi.health(), runtimeApi.listTeammates()]);
      const retainedId = selectionRef.current.teammateId;
      const selected = teammates.find((item) => item.id === retainedId && !item.archived)
        ?? teammates.find((item) => !item.archived) ?? null;
      if (refreshId !== refreshEpoch.current) return;
      setState((current) => ({ ...current, connection: "connected", health, teammates, error: null }));
      if (selectionAtStart !== selectionEpoch.current) return;
      if (selected && selected.id !== retainedId) await selectTeammate(selected.id);
      else if (!selected) {
        selectionEpoch.current += 1;
        pageEpoch.current += 1;
        selectionRef.current = { teammateId: null, conversationId: null };
        setState((current) => ({ ...current, selectedTeammateId: null, conversations: [], selectedConversationId: null, messages: [], hasOlder: false, loadingConversation: false, loadingOlder: false }));
      } else {
        const conversations = await runtimeApi.listConversations(selected.id);
        if (refreshId !== refreshEpoch.current || selectionAtStart !== selectionEpoch.current) return;
        const available = conversations.filter((item) => !item.archived);
        const selectedConversation = available.find((item) => item.id === selectionRef.current.conversationId) ?? available[0] ?? null;
        selectionRef.current = { teammateId: selected.id, conversationId: selectedConversation?.id ?? null };
        setState((current) => ({
          ...current,
          conversations,
          selectedConversationId: selectedConversation?.id ?? null,
          messages: [],
          hasOlder: false,
          loadingConversation: Boolean(selectedConversation),
          loadingOlder: false,
        }));
        if (selectedConversation) await loadPage(selectedConversation.id);
        else setState((current) => ({ ...current, loadingConversation: false }));
      }
    } catch (error) {
      if (refreshId !== refreshEpoch.current) return;
      selectionEpoch.current += 1;
      pageEpoch.current += 1;
      selectionRef.current = { teammateId: null, conversationId: null };
      setState((current) => ({ ...current, connection: "disconnected", health: null, teammates: [], selectedTeammateId: null, conversations: [], selectedConversationId: null, messages: [], hasOlder: false, loadingConversation: false, loadingOlder: false, error: error instanceof Error ? error.message : "The local runtime is unavailable." }));
    }
  }, [loadPage]);

  const selectTeammate = useCallback(async (teammateId: string) => {
    const epoch = ++selectionEpoch.current;
    pageEpoch.current += 1;
    selectionRef.current = { teammateId, conversationId: null };
      setState((current) => ({ ...current, selectedTeammateId: teammateId, selectedConversationId: null, conversations: [], messages: [], hasOlder: false, loadingConversation: true, loadingOlder: false, error: null }));
    try {
      const conversations = await runtimeApi.listConversations(teammateId);
      if (epoch !== selectionEpoch.current || selectionRef.current.teammateId !== teammateId) return;
      const available = conversations.filter((conversation) => !conversation.archived);
      const selectedConversation = available[0] ?? null;
      selectionRef.current = { teammateId, conversationId: selectedConversation?.id ?? null };
      setState((current) => ({ ...current, conversations, selectedConversationId: selectedConversation?.id ?? null, messages: [], hasOlder: false, loadingConversation: Boolean(selectedConversation), loadingOlder: false }));
      if (selectedConversation) await loadPage(selectedConversation.id);
      else setState((current) => ({ ...current, loadingConversation: false }));
    } catch (error) {
      if (epoch !== selectionEpoch.current) return;
      setState((current) => ({ ...current, loadingConversation: false, error: error instanceof Error ? error.message : "Could not load teammate conversations." }));
    }
  }, [loadPage]);

  const selectConversation = useCallback(async (conversationId: string) => {
    const conversation = state.conversations.find((item) => item.id === conversationId && !item.archived);
    if (!conversation) return;
    selectionEpoch.current += 1;
    pageEpoch.current += 1;
    selectionRef.current = { teammateId: conversation.teammate_id, conversationId };
    setState((current) => ({ ...current, selectedConversationId: conversationId, messages: [], hasOlder: false, loadingConversation: true, loadingOlder: false, error: null }));
    await loadPage(conversationId);
  }, [loadPage, state.conversations]);

  const applyMessage = useCallback((message: MessageRecord) => {
    const previousRevision = messageRevisions.current.get(message.id) ?? -1;
    if (message.revision < previousRevision) return;
    messageRevisions.current.set(message.id, message.revision);
    setState((current) => current.selectedConversationId !== message.conversation_id
      ? current
      : { ...current, messages: mergeMessagesByRevision(current.messages, [message]) });
  }, []);

  const createConversation = useCallback(async (teammateId: string) => {
    const conversation = await runtimeApi.createConversation(teammateId, "New conversation");
    if (selectionRef.current.teammateId === teammateId) {
      setState((current) => ({ ...current, conversations: [conversation, ...current.conversations.filter((item) => item.id !== conversation.id)] }));
      selectionEpoch.current += 1;
      pageEpoch.current += 1;
      selectionRef.current = { teammateId, conversationId: conversation.id };
      setState((current) => ({ ...current, selectedConversationId: conversation.id, messages: [], hasOlder: false, loadingConversation: true, loadingOlder: false, error: null }));
      await loadPage(conversation.id);
    }
    return conversation;
  }, [loadPage]);

  const saveTeammate = useCallback(async (teammateId: string | null, profile: TeammateProfile) => {
    const teammate = await runtimeApi.saveTeammate(teammateId, profile);
    setState((current) => ({
      ...current,
      teammates: current.teammates.some((item) => item.id === teammate.id)
        ? current.teammates.map((item) => item.id === teammate.id ? teammate : item)
        : [...current.teammates, teammate],
    }));
    if (!teammateId) await selectTeammate(teammate.id);
    return teammate;
  }, [selectTeammate]);

  const archiveTeammate = useCallback(async (teammateId: string) => {
    await runtimeApi.archiveTeammate(teammateId);
    const teammates = await runtimeApi.listTeammates();
    setState((current) => ({ ...current, teammates }));
    if (selectionRef.current.teammateId === teammateId) {
      const next = teammates.find((item) => !item.archived);
      if (next) await selectTeammate(next.id);
      else {
        selectionRef.current = { teammateId: null, conversationId: null };
        setState((current) => ({ ...current, selectedTeammateId: null, selectedConversationId: null, conversations: [], messages: [], hasOlder: false, loadingConversation: false, loadingOlder: false }));
      }
    }
  }, [selectTeammate]);

  const renameConversation = useCallback(async (conversationId: string, title: string) => {
    const updated = await runtimeApi.renameConversation(conversationId, title);
    setState((current) => ({ ...current, conversations: current.conversations.map((item) => item.id === conversationId ? updated : item) }));
  }, []);

  const archiveConversation = useCallback(async (conversationId: string) => {
    const teammateId = selectionRef.current.teammateId;
    const wasSelected = selectionRef.current.conversationId === conversationId;
    await runtimeApi.archiveConversation(conversationId);
    if (!teammateId) return;
    const conversations = await runtimeApi.listConversations(teammateId);
    if (selectionRef.current.teammateId !== teammateId) return;
    const available = conversations.filter((item) => !item.archived);
    const next = wasSelected && selectionRef.current.conversationId === conversationId
      ? available[0] ?? null
      : available.find((item) => item.id === selectionRef.current.conversationId) ?? null;
    setState((current) => ({
      ...current,
      conversations,
      selectedConversationId: wasSelected ? next?.id ?? null : current.selectedConversationId,
      messages: wasSelected ? [] : current.messages,
      hasOlder: wasSelected ? false : current.hasOlder,
      loadingConversation: wasSelected && Boolean(next),
      loadingOlder: wasSelected ? false : current.loadingOlder,
    }));
    if (wasSelected) {
      selectionRef.current = { teammateId, conversationId: next?.id ?? null };
      pageEpoch.current += 1;
      if (next) await loadPage(next.id);
      else setState((current) => ({ ...current, loadingConversation: false }));
    }
  }, [loadPage]);

  const sendMessage = useCallback(async (conversationId: string, text: string) => {
    const messageId = crypto.randomUUID();
    const assistant = await runtimeApi.sendMessage(conversationId, messageId, [{ type: "text", text }]);
    await loadPage(conversationId);
    return assistant;
  }, [loadPage]);

  const repeatMessage = useCallback(async (message: MessageRecord, mode: "retry" | "regenerate") => {
    await runtimeApi.repeatMessage(message.id, crypto.randomUUID(), mode);
    await loadPage(message.conversation_id);
  }, [loadPage]);

  const stopMessage = useCallback(async (messageId: string) => {
    const message = await runtimeApi.stopMessage(messageId);
    applyMessage(message);
    const teammates = await runtimeApi.listTeammates();
    setState((current) => ({ ...current, teammates }));
  }, [applyMessage]);

  const loadOlder = useCallback(async () => {
    const firstPosition = state.messages[0]?.position;
    const conversationId = state.selectedConversationId;
    if (!conversationId || !state.hasOlder || state.loadingOlder || firstPosition === undefined) return;
    await loadPage(conversationId, firstPosition, true);
  }, [loadPage, state.hasOlder, state.loadingOlder, state.messages, state.selectedConversationId]);

  const streamingMessage = useMemo(
    () => [...state.messages].reverse().find((message) => message.role === "assistant" && message.status === "streaming") ?? null,
    [state.messages],
  );

  useEffect(() => {
    const current = streamingMessage;
    const conversationId = state.selectedConversationId;
    if (!current || !conversationId) return;
    let active = true;
    const selectionAtStart = selectionEpoch.current;
    void (async () => {
      while (active && selectionRef.current.conversationId === conversationId && selectionAtStart === selectionEpoch.current) {
        try {
          const message = await runtimeApi.watchMessage(current.id, messageRevisions.current.get(current.id) ?? current.revision);
          if (!active || selectionRef.current.conversationId !== conversationId || selectionAtStart !== selectionEpoch.current) return;
          applyMessage(message);
          if (message.status !== "streaming") {
            const teammates = await runtimeApi.listTeammates();
            if (active && selectionAtStart === selectionEpoch.current) setState((previous) => ({ ...previous, teammates }));
            return;
          }
        } catch (error) {
          if (!active) return;
          setState((previous) => ({ ...previous, error: error instanceof Error ? error.message : "Stream update was interrupted. Reconnect to refresh the conversation." }));
          return;
        }
      }
    })();
    return () => { active = false; };
  }, [applyMessage, state.selectedConversationId, streamingMessage?.id]);

  useEffect(() => { void refreshTeammates(); }, [refreshTeammates]);
  useEffect(() => {
    function onResume() { if (!document.hidden) void refreshTeammates(); }
    document.addEventListener("visibilitychange", onResume);
    return () => document.removeEventListener("visibilitychange", onResume);
  }, [refreshTeammates]);
  useEffect(() => { document.documentElement.dataset.theme = appearance; }, [appearance]);

  return {
    ...state,
    appearance,
    setAppearance,
    refresh: refreshTeammates,
    selectTeammate,
    selectConversation,
    createConversation,
    saveTeammate,
    archiveTeammate,
    renameConversation,
    archiveConversation,
    sendMessage,
    repeatMessage,
    stopMessage,
    loadOlder,
    refreshConversation: (conversationId: string) => loadPage(conversationId),
    streamingMessage,
  };
}
