import { useEffect, useRef, useMemo, useState, useCallback } from 'react';
import { Send, ChevronDown } from 'lucide-react';
import { useConversationStore } from '../stores/conversationStore';
import { useMessageStore } from '../stores/messageStore';
import { useAuthStore } from '../stores/authStore';
import { formatDateSeparator } from '../lib/time';
import MessageBubble from './MessageBubble';
import TypingIndicator from './TypingIndicator';
import ChatInput from './ChatInput';
import ChatHeader from './ChatHeader';
import type { StoreMessage } from '../types/api';

const EMPTY: StoreMessage[] = [];

interface MessageGroup {
  date: string;
  dateTimestamp: number;
  messages: StoreMessage[];
}

function groupMessagesByDate(messages: StoreMessage[]): MessageGroup[] {
  const groups: MessageGroup[] = [];
  let currentGroup: MessageGroup | null = null;

  for (const msg of messages) {
    const ts = msg.timestamp || msg.server_timestamp || 0;
    const dateStr = new Date(ts).toDateString();

    if (!currentGroup || currentGroup.date !== dateStr) {
      currentGroup = { date: dateStr, dateTimestamp: ts, messages: [] };
      groups.push(currentGroup);
    }
    currentGroup.messages.push(msg);
  }

  return groups;
}

// Check if two messages are in the same sender group (same sender, within 60s)
function isSameGroup(a: StoreMessage, b: StoreMessage): boolean {
  if (a.sender_id !== b.sender_id) return false;
  const tsA = a.timestamp || a.server_timestamp || 0;
  const tsB = b.timestamp || b.server_timestamp || 0;
  return Math.abs(tsA - tsB) < 60000;
}

export default function ChatView() {
  const selectedConversationId = useConversationStore(state => state.selectedConversationId);
  const conversations = useConversationStore(state => state.conversations);
  const messagesMap = useMessageStore(state => state.messagesByConversation);
  const messages = messagesMap[selectedConversationId || ''] || EMPTY;
  const fetchMessages = useMessageStore(state => state.fetchMessages);
  const userId = useAuthStore(state => state.user?.id);
  const listRef = useRef<HTMLDivElement>(null);
  const [showScrollButton, setShowScrollButton] = useState(false);

  const selectedConversation = useMemo(
    () => conversations.find(c => c.conversation_id === selectedConversationId) || null,
    [conversations, selectedConversationId]
  );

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

  const handleScroll = useCallback(() => {
    if (listRef.current) {
      const { scrollTop, scrollHeight, clientHeight } = listRef.current;
      setShowScrollButton(scrollHeight - scrollTop - clientHeight > 200);
    }
  }, []);

  const scrollToBottom = useCallback(() => {
    if (listRef.current) {
      listRef.current.scrollTo({ top: listRef.current.scrollHeight, behavior: 'smooth' });
    }
  }, []);

  // Build a map of participant info for rendering sender names/avatars
  // MUST be before any early return to keep hook order stable
  const participantMap = useMemo(() => {
    const map: Record<string, { name: string }> = {};
    if (selectedConversation?.participants) {
      for (const p of selectedConversation.participants) {
        map[p.user_id] = {
          name: p.display_name || p.nickname || p.user_id.slice(0, 8),
        };
      }
    }
    return map;
  }, [selectedConversation]);

  if (!selectedConversationId) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center bg-chat-bg-light dark:bg-chat-bg-dark text-gray-400 dark:text-gray-500">
        <Send size={64} strokeWidth={1} className="text-telegram/30 mb-4" />
        <p className="text-lg font-medium text-gray-500 dark:text-gray-400">
          Select a chat to start messaging
        </p>
      </div>
    );
  }

  const oldestSeq = messages.length > 0
    ? Math.min(...messages.map(m => m.sequence_num).filter((n): n is number => n != null))
    : null;

  const handleLoadEarlier = () => {
    if (oldestSeq) {
      fetchMessages(selectedConversationId, oldestSeq);
    }
  };

  const dateGroups = groupMessagesByDate(messages);
  const isGroup = selectedConversation?.conversation_type === 1;

  return (
    <div className="flex-1 flex flex-col bg-chat-bg-light dark:bg-chat-bg-dark">
      <ChatHeader conversation={selectedConversation} />

      <div
        ref={listRef}
        onScroll={handleScroll}
        className="flex-1 overflow-y-auto px-4 py-3 relative"
      >
        {oldestSeq != null && oldestSeq > 1 && (
          <div className="text-center mb-3">
            <button
              onClick={handleLoadEarlier}
              className="text-xs bg-black/10 dark:bg-white/10 text-gray-600 dark:text-gray-300 rounded-full px-4 py-1.5 hover:bg-black/15 dark:hover:bg-white/15 transition-colors"
            >
              Load earlier messages
            </button>
          </div>
        )}

        {dateGroups.map((group) => (
          <div key={group.date}>
            {/* Date separator pill */}
            <div className="flex justify-center my-3">
              <span className="bg-black/10 dark:bg-white/10 text-gray-600 dark:text-gray-300 rounded-full px-3 py-1 text-xs font-medium">
                {formatDateSeparator(group.dateTimestamp)}
              </span>
            </div>

            {/* Messages in this date group */}
            {group.messages.map((msg, idx) => {
              const prev = idx > 0 ? group.messages[idx - 1] : null;
              const next = idx < group.messages.length - 1 ? group.messages[idx + 1] : null;
              const isOwn = msg.sender_id === userId;

              const isFirstInGroup = !prev || !isSameGroup(prev, msg);
              const isLastInGroup = !next || !isSameGroup(msg, next);

              const senderName = msg.sender_id ? participantMap[msg.sender_id]?.name : undefined;

              return (
                <MessageBubble
                  key={msg.event_id || msg.message_id || idx}
                  message={msg}
                  isOwn={isOwn}
                  senderName={senderName}
                  showAvatar={isFirstInGroup && !isOwn}
                  showName={isFirstInGroup && !isOwn && isGroup}
                  showTimestamp={isLastInGroup}
                  isFirstInGroup={isFirstInGroup}
                  isLastInGroup={isLastInGroup}
                />
              );
            })}
          </div>
        ))}

        <TypingIndicator conversationId={selectedConversationId} />
      </div>

      {/* Scroll-to-bottom FAB */}
      {showScrollButton && (
        <div className="relative">
          <button
            onClick={scrollToBottom}
            className="absolute bottom-4 right-4 w-10 h-10 rounded-full bg-white dark:bg-dark-surface shadow-lg flex items-center justify-center text-gray-600 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-dark-bg transition-colors z-10"
          >
            <ChevronDown size={22} />
          </button>
        </div>
      )}

      <ChatInput conversationId={selectedConversationId} />
    </div>
  );
}
