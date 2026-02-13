import { create } from 'zustand';
import * as api from '../lib/api.js';

export const useConversationStore = create((set, get) => ({
  conversations: [],
  selectedConversationId: null,

  fetchConversations: async () => {
    const convs = await api.listConversations();
    set({ conversations: convs });
  },

  selectConversation: (id) => set({ selectedConversationId: id }),

  addConversation: (conv) => set(state => ({
    conversations: [conv, ...state.conversations],
  })),

  updateLastMessage: (conversationId, timestamp) => set(state => ({
    conversations: state.conversations.map(c =>
      c.conversation_id === conversationId
        ? { ...c, last_message_at: timestamp }
        : c
    ).sort((a, b) => (b.last_message_at || 0) - (a.last_message_at || 0)),
  })),
}));
