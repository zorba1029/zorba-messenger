import { create } from 'zustand';
import * as api from '../lib/api';
import type { ConversationSummary } from '../types/api';

interface ConversationState {
  conversations: ConversationSummary[];
  selectedConversationId: string | null;
  fetchConversations: () => Promise<void>;
  selectConversation: (id: string) => void;
  addConversation: (conv: ConversationSummary) => void;
  updateLastMessage: (conversationId: string, timestamp: number) => void;
  removeConversation: (conversationId: string) => void;
  incrementUnread: (conversationId: string) => void;
  clearUnread: (conversationId: string) => void;
  // Server-backed actions
  pinConversation: (conversationId: string, pinned: boolean) => Promise<void>;
  muteConversation: (conversationId: string, mutedUntil: number) => Promise<void>;
  archiveConversation: (conversationId: string, archived: boolean) => Promise<void>;
  markRead: (conversationId: string, upToSequence: number) => Promise<void>;
}

export const useConversationStore = create<ConversationState>((set, get) => ({
  conversations: [],
  selectedConversationId: null,

  fetchConversations: async () => {
    const convs = await api.listConversations();
    const saved = sessionStorage.getItem('zorba_selected_conversation');
    const current = get().selectedConversationId;
    // Restore last selected conversation if none is selected and it exists in the list
    const shouldRestore = !current && saved && convs.some(c => c.conversation_id === saved);
    set({
      conversations: convs,
      ...(shouldRestore ? { selectedConversationId: saved } : {}),
    });
  },

  selectConversation: (id: string) => {
    sessionStorage.setItem('zorba_selected_conversation', id);
    set({ selectedConversationId: id });

    // Mark conversation as read (optimistic + server call)
    const conv = get().conversations.find(c => c.conversation_id === id);
    if (conv && conv.unread_count > 0) {
      // Optimistic update
      set(state => ({
        conversations: state.conversations.map(c =>
          c.conversation_id === id
            ? { ...c, unread_count: 0, last_read_seq: c.last_sequence }
            : c
        ),
      }));
      // Fire and forget server call
      api.markRead(id, conv.last_sequence).catch(() => {});
    }
  },

  addConversation: (conv: ConversationSummary) => set(state => ({
    conversations: [conv, ...state.conversations],
  })),

  updateLastMessage: (conversationId: string, timestamp: number) => set(state => ({
    conversations: state.conversations.map(c =>
      c.conversation_id === conversationId
        ? { ...c, last_message_at: timestamp }
        : c
    ).sort((a, b) => {
      // Pinned first, then by last_message_at
      if (a.is_pinned !== b.is_pinned) return a.is_pinned ? -1 : 1;
      return (b.last_message_at || 0) - (a.last_message_at || 0);
    }),
  })),

  removeConversation: (conversationId: string) => {
    // Optimistic update
    const prev = get().conversations;
    set(state => ({
      conversations: state.conversations.filter(c => c.conversation_id !== conversationId),
      selectedConversationId:
        state.selectedConversationId === conversationId ? null : state.selectedConversationId,
    }));
    // Server call — delete for all members
    api.deleteConversation(conversationId).catch(() => {
      // Revert on failure
      set({ conversations: prev });
    });
  },

  incrementUnread: (conversationId: string) => set(state => ({
    conversations: state.conversations.map(c =>
      c.conversation_id === conversationId
        ? { ...c, unread_count: c.unread_count + 1, last_sequence: c.last_sequence + 1 }
        : c
    ),
  })),

  clearUnread: (conversationId: string) => set(state => ({
    conversations: state.conversations.map(c =>
      c.conversation_id === conversationId
        ? { ...c, unread_count: 0, last_read_seq: c.last_sequence }
        : c
    ),
  })),

  // Server-backed actions

  pinConversation: async (conversationId: string, pinned: boolean) => {
    // Optimistic update
    set(state => ({
      conversations: state.conversations.map(c =>
        c.conversation_id === conversationId
          ? { ...c, is_pinned: pinned, pinned_at: pinned ? Date.now() : null }
          : c
      ),
    }));
    try {
      await api.pinConversation(conversationId, pinned);
    } catch {
      // Revert on failure
      set(state => ({
        conversations: state.conversations.map(c =>
          c.conversation_id === conversationId
            ? { ...c, is_pinned: !pinned, pinned_at: !pinned ? Date.now() : null }
            : c
        ),
      }));
    }
  },

  muteConversation: async (conversationId: string, mutedUntil: number) => {
    // Optimistic update
    set(state => ({
      conversations: state.conversations.map(c =>
        c.conversation_id === conversationId
          ? { ...c, muted_until: mutedUntil || null }
          : c
      ),
    }));
    try {
      await api.muteConversation(conversationId, mutedUntil);
    } catch {
      // Revert — refetch
      get().fetchConversations();
    }
  },

  archiveConversation: async (conversationId: string, archived: boolean) => {
    if (archived) {
      // Remove from list optimistically
      set(state => ({
        conversations: state.conversations.filter(c => c.conversation_id !== conversationId),
        selectedConversationId:
          state.selectedConversationId === conversationId ? null : state.selectedConversationId,
      }));
    }
    try {
      await api.archiveConversation(conversationId, archived);
      if (!archived) {
        // Unarchive — refetch to get it back
        get().fetchConversations();
      }
    } catch {
      get().fetchConversations();
    }
  },

  markRead: async (conversationId: string, upToSequence: number) => {
    // Optimistic update
    set(state => ({
      conversations: state.conversations.map(c =>
        c.conversation_id === conversationId
          ? { ...c, unread_count: 0, last_read_seq: upToSequence }
          : c
      ),
    }));
    try {
      await api.markRead(conversationId, upToSequence);
    } catch {
      // Silent failure — will be corrected on next fetch
    }
  },
}));
