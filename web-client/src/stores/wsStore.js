import { create } from 'zustand';
import { wsClient } from '../lib/ws.js';
import { useMessageStore } from './messageStore.js';
import { useConversationStore } from './conversationStore.js';

export const useWsStore = create((set, get) => ({
  isConnected: false,
  _handlersRegistered: false,

  connect: (token, userId) => {
    if (!get()._handlersRegistered) {
      get().setupHandlers();
      set({ _handlersRegistered: true });
    }
    wsClient.connect(token, userId);
  },

  disconnect: () => {
    wsClient.disconnect();
    set({ isConnected: false });
  },

  setupHandlers: () => {
    wsClient.on('connected', () => set({ isConnected: true }));
    wsClient.on('disconnected', () => set({ isConnected: false }));

    // Incoming message from another user
    wsClient.on('SEND', (envelope) => {
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const msg = envelope.message || envelope.payload?.message;
      if (!msg) return;

      // If this conversation is unknown, fetch the full list so it appears in the sidebar
      const convStore = useConversationStore.getState();
      const known = convStore.conversations.some(c => c.conversation_id === conversationId);
      if (!known) {
        convStore.fetchConversations();
      }

      useMessageStore.getState().addMessage(conversationId, {
        event_id: envelope.eventId || envelope.event_id,
        message_id: msg.messageId || msg.message_id,
        sender_id: envelope.senderId || envelope.sender_id,
        text: msg.text,
        content_type: msg.contentType || msg.content_type,
        sequence_num: envelope.serverMeta?.sequenceNum || envelope.server_meta?.sequence_num,
        server_timestamp: envelope.serverMeta?.serverTimestamp || envelope.server_meta?.server_timestamp,
        timestamp: envelope.timestamp,
      });

      convStore.updateLastMessage(
        conversationId,
        envelope.serverMeta?.serverTimestamp || envelope.server_meta?.server_timestamp || envelope.timestamp
      );
    });

    // ACK — server confirms our sent message
    wsClient.on('ACK', (envelope) => {
      const ack = envelope.ack || envelope.payload?.ack;
      if (ack) {
        useMessageStore.getState().updateMessageStatus(ack.messageId || ack.message_id, 'sent');
      }
    });

    // Delivery acknowledgment
    wsClient.on('DELIVERY_ACK', (envelope) => {
      const dack = envelope.deliveryAck || envelope.delivery_ack || envelope.payload?.delivery_ack;
      if (dack) {
        useMessageStore.getState().updateMessageStatus(dack.messageId || dack.message_id, 'delivered');
      }
    });

    // Read receipt
    wsClient.on('READ_RECEIPT', (envelope) => {
      const rr = envelope.readReceipt || envelope.read_receipt || envelope.payload?.read_receipt;
      if (rr) {
        useMessageStore.getState().updateMessageStatus(rr.messageId || rr.message_id, 'read');
      }
    });

    // Typing indicators
    wsClient.on('TYPING_START', (envelope) => {
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const senderId = envelope.senderId || envelope.sender_id;
      useMessageStore.getState().setTyping(conversationId, senderId, true);
      // Auto-clear after 5 seconds
      setTimeout(() => {
        useMessageStore.getState().setTyping(conversationId, senderId, false);
      }, 5000);
    });

    wsClient.on('TYPING_STOP', (envelope) => {
      const conversationId = envelope.conversationId || envelope.conversation_id;
      const senderId = envelope.senderId || envelope.sender_id;
      useMessageStore.getState().setTyping(conversationId, senderId, false);
    });
  },
}));
