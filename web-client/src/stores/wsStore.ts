import { create } from 'zustand';
import { wsClient } from '../lib/ws';
import { useMessageStore } from './messageStore';
import { useConversationStore } from './conversationStore';
import type { EnvelopeFields } from '../types/ws';
import type { MessageStatus } from '../types/api';

interface WsState {
  isConnected: boolean;
  connect: (token: string, userId: string) => void;
  disconnect: () => void;
  setupHandlers: () => void;
}

let handlersRegistered = false;

export const useWsStore = create<WsState>((set, get) => ({
  isConnected: false,

  connect: (token: string, userId: string) => {
    wsClient.connect(token, userId);
    get().setupHandlers();
  },

  disconnect: () => {
    wsClient.disconnect();
    set({ isConnected: false });
  },

  setupHandlers: () => {
    if (handlersRegistered) return;
    handlersRegistered = true;

    wsClient.on('connected', () => {
      set({ isConnected: true });

      // Delta sync: send SYNC_REQUEST with last known sequences per conversation
      const conversations = useConversationStore.getState().conversations;
      if (conversations.length > 0) {
        const lastSequences: Record<string, number> = {};
        for (const conv of conversations) {
          if (conv.last_sequence > 0) {
            lastSequences[conv.conversation_id] = conv.last_sequence;
          }
        }
        if (Object.keys(lastSequences).length > 0) {
          try {
            wsClient.sendSyncRequest(lastSequences);
          } catch {
            // WebSocket may not be ready yet; sync will happen on next connect
          }
        }
      }
    });
    wsClient.on('disconnected', () => set({ isConnected: false }));

    // Incoming message from another user
    wsClient.on('SEND', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const msg = envelope.message || (envelope.payload as Record<string, unknown>)?.message as Record<string, unknown> | undefined;
      if (!msg || !conversationId) return;

      // If this conversation is unknown, fetch the full list so it appears in the sidebar
      const convStore = useConversationStore.getState();
      const known = convStore.conversations.some(c => c.conversation_id === conversationId);
      if (!known) {
        convStore.fetchConversations();
      }

      useMessageStore.getState().addMessage(conversationId, {
        event_id: envelope.eventId || envelope.event_id,
        message_id: (msg as Record<string, unknown>).messageId as string || (msg as Record<string, unknown>).message_id as string,
        sender_id: envelope.senderId || envelope.sender_id,
        text: (msg as Record<string, unknown>).text as string,
        content_type: (msg as Record<string, unknown>).contentType as string || (msg as Record<string, unknown>).content_type as string,
        sequence_num: (envelope.serverMeta?.sequenceNum || envelope.server_meta?.sequence_num) as number | undefined,
        server_timestamp: (envelope.serverMeta?.serverTimestamp || envelope.server_meta?.server_timestamp) as number | undefined,
        timestamp: envelope.timestamp,
      });

      convStore.updateLastMessage(
        conversationId,
        (envelope.serverMeta?.serverTimestamp || envelope.server_meta?.server_timestamp || envelope.timestamp) as number,
      );

      // Increment unread if this conversation is not currently selected
      if (convStore.selectedConversationId !== conversationId) {
        convStore.incrementUnread(conversationId);
      }
    });

    // ACK — server confirms our sent message
    wsClient.on('ACK', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const ack = envelope.ack || (envelope.payload as Record<string, unknown>)?.ack as Record<string, unknown> | undefined;
      if (ack) {
        const messageId = (ack as Record<string, unknown>).messageId as string || (ack as Record<string, unknown>).message_id as string;
        useMessageStore.getState().updateMessageStatus(messageId, 'sent' as MessageStatus);
      }
    });

    // Delivery acknowledgment
    wsClient.on('DELIVERY_ACK', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const dack = envelope.deliveryAck || envelope.delivery_ack || (envelope.payload as Record<string, unknown>)?.delivery_ack as Record<string, unknown> | undefined;
      if (dack) {
        const messageId = (dack as Record<string, unknown>).messageId as string || (dack as Record<string, unknown>).message_id as string;
        useMessageStore.getState().updateMessageStatus(messageId, 'delivered' as MessageStatus);
      }
    });

    // Read receipt
    wsClient.on('READ_RECEIPT', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const rr = envelope.readReceipt || envelope.read_receipt || (envelope.payload as Record<string, unknown>)?.read_receipt as Record<string, unknown> | undefined;
      if (rr) {
        const messageId = (rr as Record<string, unknown>).messageId as string || (rr as Record<string, unknown>).message_id as string;
        useMessageStore.getState().updateMessageStatus(messageId, 'read' as MessageStatus);
      }
    });

    // Typing indicators
    wsClient.on('TYPING_START', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const senderId = envelope.senderId || envelope.sender_id;
      if (conversationId && senderId) {
        useMessageStore.getState().setTyping(conversationId, senderId, true);
        // Auto-clear after 5 seconds
        setTimeout(() => {
          useMessageStore.getState().setTyping(conversationId, senderId, false);
        }, 5000);
      }
    });

    wsClient.on('TYPING_STOP', (data?: unknown) => {
      const envelope = data as EnvelopeFields;
      if (!envelope) return;
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const senderId = envelope.senderId || envelope.sender_id;
      if (conversationId && senderId) {
        useMessageStore.getState().setTyping(conversationId, senderId, false);
      }
    });

    // Group events (conversation deleted, etc.) — refetch conversation list
    wsClient.on('GROUP_EVENT', () => {
      useConversationStore.getState().fetchConversations();
    });
  },
}));
