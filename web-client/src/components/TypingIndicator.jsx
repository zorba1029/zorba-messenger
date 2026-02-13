import { useMessageStore } from '../stores/messageStore.js';
import { useAuthStore } from '../stores/authStore.js';

export default function TypingIndicator({ conversationId }) {
  const typingUsers = useMessageStore(state => state.typingUsers[conversationId]);
  const userId = useAuthStore(state => state.user?.id);

  if (!typingUsers) return null;

  const others = Array.from(typingUsers).filter(id => id !== userId);
  if (others.length === 0) return null;

  return (
    <div className="flex items-center gap-1 px-1 py-1">
      <span className="text-xs text-gray-400">Someone is typing</span>
      <span className="flex gap-0.5">
        <span className="w-1 h-1 rounded-full bg-gray-400 animate-bounce" style={{ animationDelay: '0ms' }} />
        <span className="w-1 h-1 rounded-full bg-gray-400 animate-bounce" style={{ animationDelay: '150ms' }} />
        <span className="w-1 h-1 rounded-full bg-gray-400 animate-bounce" style={{ animationDelay: '300ms' }} />
      </span>
    </div>
  );
}
