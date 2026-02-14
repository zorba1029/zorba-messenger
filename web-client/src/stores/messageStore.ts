import { create } from 'zustand';
import * as api from '../lib/api';
import type { StoreMessage, MessageStatus } from '../types/api';

interface MessageState {
  messagesByConversation: Record<string, StoreMessage[]>;
  messageStatus: Record<string, MessageStatus>;
  typingUsers: Record<string, Set<string>>;
  fetchMessages: (conversationId: string, beforeSeq?: number, limit?: number) => Promise<StoreMessage[]>;
  addMessage: (conversationId: string, message: StoreMessage) => void;
  updateMessageStatus: (eventId: string, status: MessageStatus) => void;
  setTyping: (conversationId: string, userId: string, isTyping: boolean) => void;
}

export const useMessageStore = create<MessageState>((set, get) => ({
  messagesByConversation: {},  // { [conversationId]: Message[] }
  messageStatus: {},           // { [eventId]: 'pending' | 'sent' | 'delivered' | 'read' }
  typingUsers: {},             // { [conversationId]: Set<userId> }

  fetchMessages: async (conversationId: string, beforeSeq?: number, limit: number = 50) => {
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

  addMessage: (conversationId: string, message: StoreMessage) => set(state => {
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

  updateMessageStatus: (eventId: string, status: MessageStatus) => set(state => ({
    messageStatus: { ...state.messageStatus, [eventId]: status },
  })),

  setTyping: (conversationId: string, userId: string, isTyping: boolean) => set(state => {
    const current = new Set(state.typingUsers[conversationId] || []);
    if (isTyping) current.add(userId); else current.delete(userId);
    return {
      typingUsers: { ...state.typingUsers, [conversationId]: current },
    };
  }),
}));
