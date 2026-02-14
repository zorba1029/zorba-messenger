import { useMessageStore } from '../stores/messageStore';
import { useAuthStore } from '../stores/authStore';

interface TypingIndicatorProps {
  conversationId: string;
}

export default function TypingIndicator({ conversationId }: TypingIndicatorProps) {
  const typingUsers = useMessageStore(state => state.typingUsers[conversationId]);
  const userId = useAuthStore(state => state.user?.id);

  if (!typingUsers) return null;

  const others = Array.from(typingUsers).filter(id => id !== userId);
  if (others.length === 0) return null;

  return (
    <div className="flex items-end gap-2 mt-1">
      <div className="bg-received-light dark:bg-received-dark rounded-xl rounded-bl-sm px-3 py-2.5 inline-flex items-center gap-1.5">
        <span className="flex gap-1">
          <span
            className="w-1.5 h-1.5 rounded-full bg-gray-400 dark:bg-gray-500 animate-typing-dot"
            style={{ animationDelay: '0s' }}
          />
          <span
            className="w-1.5 h-1.5 rounded-full bg-gray-400 dark:bg-gray-500 animate-typing-dot"
            style={{ animationDelay: '0.2s' }}
          />
          <span
            className="w-1.5 h-1.5 rounded-full bg-gray-400 dark:bg-gray-500 animate-typing-dot"
            style={{ animationDelay: '0.4s' }}
          />
        </span>
      </div>
    </div>
  );
}
