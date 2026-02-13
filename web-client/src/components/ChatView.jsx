import { useEffect, useRef, useMemo } from 'react';
import { MessageCircle } from 'lucide-react';
import { useConversationStore } from '../stores/conversationStore.js';
import { useMessageStore } from '../stores/messageStore.js';
import { useAuthStore } from '../stores/authStore.js';
import MessageBubble from './MessageBubble.jsx';
import TypingIndicator from './TypingIndicator.jsx';
import ChatInput from './ChatInput.jsx';

const EMPTY = [];

export default function ChatView() {
  const selectedConversationId = useConversationStore(state => state.selectedConversationId);
  const messagesMap = useMessageStore(state => state.messagesByConversation);
  const messages = messagesMap[selectedConversationId] || EMPTY;
  const fetchMessages = useMessageStore(state => state.fetchMessages);
  const userId = useAuthStore(state => state.user?.id);
  const listRef = useRef(null);

  useEffect(() => {
    if (selectedConversationId) {
      fetchMessages(selectedConversationId);
    }
  }, [selectedConversationId, fetchMessages]);

  useEffect(() => {
    if (listRef.current) {
      listRef.current.scrollTop = listRef.current.scrollHeight;
    }
  }, [messages]);

  if (!selectedConversationId) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center bg-gray-50 text-gray-400">
        <MessageCircle size={48} strokeWidth={1.5} />
        <p className="mt-2 text-sm">Select a conversation</p>
      </div>
    );
  }

  const oldestSeq = messages.length > 0
    ? Math.min(...messages.map(m => m.sequence_num).filter(Boolean))
    : null;

  const handleLoadEarlier = () => {
    if (oldestSeq) {
      fetchMessages(selectedConversationId, oldestSeq);
    }
  };

  return (
    <div className="flex-1 flex flex-col bg-gray-50">
      <div ref={listRef} className="flex-1 overflow-y-auto px-4 py-3 space-y-1">
        {oldestSeq && oldestSeq > 1 && (
          <div className="text-center mb-2">
            <button
              onClick={handleLoadEarlier}
              className="text-xs text-blue-500 hover:text-blue-600 transition-colors"
            >
              Load earlier messages
            </button>
          </div>
        )}

        {messages.map((msg, idx) => (
          <MessageBubble
            key={msg.event_id || msg.message_id || idx}
            message={msg}
            isOwn={msg.sender_id === userId}
          />
        ))}

        <TypingIndicator conversationId={selectedConversationId} />
      </div>

      <ChatInput conversationId={selectedConversationId} />
    </div>
  );
}
