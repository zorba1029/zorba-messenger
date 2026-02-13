import { useState, useRef, useCallback } from 'react';
import { Send } from 'lucide-react';
import { wsClient } from '../lib/ws.js';
import { useAuthStore } from '../stores/authStore.js';
import { useMessageStore } from '../stores/messageStore.js';

export default function ChatInput({ conversationId }) {
  const [text, setText] = useState('');
  const userId = useAuthStore(state => state.user?.id);
  const addMessage = useMessageStore(state => state.addMessage);
  const updateMessageStatus = useMessageStore(state => state.updateMessageStatus);
  const typingTimer = useRef(null);
  const isTyping = useRef(false);

  const handleSend = useCallback(() => {
    const trimmed = text.trim();
    if (!trimmed || !conversationId) return;

    // Send via WebSocket — returns the IDs used in the envelope
    const { eventId, messageId } = wsClient.sendTextMessage(conversationId, trimmed);
    const now = Date.now();

    // Add pending message to store with matching IDs
    addMessage(conversationId, {
      event_id: eventId,
      message_id: messageId,
      sender_id: userId,
      text: trimmed,
      timestamp: now,
    });
    updateMessageStatus(messageId, 'pending');

    setText('');

    // Stop typing
    if (isTyping.current) {
      wsClient.sendTypingStop(conversationId);
      isTyping.current = false;
      if (typingTimer.current) {
        clearTimeout(typingTimer.current);
        typingTimer.current = null;
      }
    }
  }, [text, conversationId, userId, addMessage, updateMessageStatus]);

  const handleKeyDown = useCallback((e) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
      return;
    }

    // Typing indicator
    if (!isTyping.current && conversationId) {
      isTyping.current = true;
      wsClient.sendTypingStart(conversationId);
    }

    if (typingTimer.current) {
      clearTimeout(typingTimer.current);
    }

    typingTimer.current = setTimeout(() => {
      if (isTyping.current && conversationId) {
        wsClient.sendTypingStop(conversationId);
        isTyping.current = false;
      }
    }, 3000);
  }, [handleSend, conversationId]);

  return (
    <div className="border-t border-gray-200 bg-white p-3">
      <div className="flex items-end gap-2">
        <textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Type a message..."
          rows={1}
          className="flex-1 resize-none border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500 max-h-32"
        />
        <button
          onClick={handleSend}
          disabled={!text.trim()}
          className="p-2 bg-blue-500 text-white rounded-lg hover:bg-blue-600 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        >
          <Send size={18} />
        </button>
      </div>
    </div>
  );
}
