import { create } from 'zustand';
import * as api from '../lib/api.js';

export const useMessageStore = create((set, get) => ({
  messagesByConversation: {},  // { [conversationId]: Message[] }
  messageStatus: {},           // { [eventId]: 'pending' | 'sent' | 'delivered' | 'read' }
  typingUsers: {},             // { [conversationId]: Set<userId> }

  fetchMessages: async (conversationId, beforeSeq, limit = 50) => {
    const messages = await api.getMessages(conversationId, beforeSeq, limit);
    set(state => {
      const existing = state.messagesByConversation[conversationId] || [];
      // Merge server messages with locally-added WS messages, dedup by message_id
      const serverIds = new Set(messages.map(m => m.message_id).filter(Boolean));
      const localOnly = existing.filter(m => m.message_id && !serverIds.has(m.message_id));
      return {
        messagesByConversation: {
          ...state.messagesByConversation,
          [conversationId]: [...messages, ...localOnly]
            .sort((a, b) => (a.sequence_num || a.timestamp || 0) - (b.sequence_num || b.timestamp || 0)),
        },
      };
    });
    return messages;
  },

  addMessage: (conversationId, message) => set(state => {
    const existing = state.messagesByConversation[conversationId] || [];
    // Avoid duplicates by event_id or message_id
    const isDuplicate = existing.some(m =>
      (m.event_id && m.event_id === message.event_id) ||
      (m.message_id && m.message_id === message.message_id)
    );
    if (isDuplicate) return state;
    return {
      messagesByConversation: {
        ...state.messagesByConversation,
        [conversationId]: [...existing, message],
      },
    };
  }),

  updateMessageStatus: (eventId, status) => set(state => ({
    messageStatus: { ...state.messageStatus, [eventId]: status },
  })),

  setTyping: (conversationId, userId, isTyping) => set(state => {
    const current = new Set(state.typingUsers[conversationId] || []);
    if (isTyping) current.add(userId); else current.delete(userId);
    return {
      typingUsers: { ...state.typingUsers, [conversationId]: current },
    };
  }),
}));
