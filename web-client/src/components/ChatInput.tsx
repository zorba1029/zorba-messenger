import { useState, useRef, useCallback, useEffect } from 'react';
import { Send, Paperclip, Smile } from 'lucide-react';
import { wsClient } from '../lib/ws';
import { useAuthStore } from '../stores/authStore';
import { useMessageStore } from '../stores/messageStore';

interface ChatInputProps {
  conversationId: string;
}

export default function ChatInput({ conversationId }: ChatInputProps) {
  const [text, setText] = useState('');
  const userId = useAuthStore(state => state.user?.id);
  const addMessage = useMessageStore(state => state.addMessage);
  const updateMessageStatus = useMessageStore(state => state.updateMessageStatus);
  const typingTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const isTyping = useRef(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  // Auto-grow textarea
  useEffect(() => {
    const el = textareaRef.current;
    if (el) {
      el.style.height = 'auto';
      el.style.height = Math.min(el.scrollHeight, 150) + 'px';
    }
  }, [text]);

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

  const handleKeyDown = useCallback((e: React.KeyboardEvent<HTMLTextAreaElement>) => {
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

  const hasText = text.trim().length > 0;

  return (
    <div className="bg-white dark:bg-dark-bg border-t border-gray-200 dark:border-white/10 px-3 py-2">
      <div className="flex items-end gap-2">
        {/* Attachment icon */}
        <button className="p-2 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors">
          <Paperclip size={20} />
        </button>

        {/* Input pill */}
        <div className="flex-1 flex items-end bg-gray-100 dark:bg-dark-surface rounded-2xl px-3 py-1">
          <button className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors">
            <Smile size={20} />
          </button>
          <textarea
            ref={textareaRef}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="Message"
            rows={1}
            className="flex-1 resize-none bg-transparent px-2 py-1.5 text-[15px] text-gray-900 dark:text-white placeholder-gray-400 dark:placeholder-gray-500 focus:outline-none max-h-[150px]"
          />
        </div>

        {/* Send button */}
        <button
          onClick={handleSend}
          disabled={!hasText}
          className={`w-10 h-10 rounded-full flex items-center justify-center transition-colors ${
            hasText
              ? 'bg-telegram text-white hover:bg-telegram-dark'
              : 'bg-gray-200 dark:bg-dark-surface text-gray-400'
          }`}
        >
          <Send size={18} className={hasText ? '' : ''} />
        </button>
      </div>
    </div>
  );
}
