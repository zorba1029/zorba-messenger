import Avatar from './ui/Avatar';
import { useAuthStore } from '../stores/authStore';
import type { ConversationSummary } from '../types/api';

interface ChatHeaderProps {
  conversation: ConversationSummary | null;
}

export default function ChatHeader({ conversation }: ChatHeaderProps) {
  const userId = useAuthStore(state => state.user?.id);

  if (!conversation) return null;
  const isGroup = conversation.conversation_type === 1;

  // For direct chats, find the other participant
  const otherParticipant = !isGroup
    ? conversation.participants?.find(p => p.user_id !== userId)
    : null;

  const displayName = isGroup
    ? conversation.name || 'Group'
    : otherParticipant?.display_name || otherParticipant?.nickname || 'Chat';

  const subtitle = isGroup
    ? `${conversation.member_count || 0} members`
    : otherParticipant?.phone_masked || 'Direct message';

  return (
    <div className="flex items-center gap-3 px-4 py-2.5 bg-white dark:bg-dark-bg border-b border-gray-200 dark:border-white/10">
      <Avatar
        userId={isGroup ? conversation.conversation_id : otherParticipant?.user_id}
        name={displayName}
        size="sm"
      />
      <div className="flex-1 min-w-0">
        <div className="font-semibold text-sm text-gray-900 dark:text-white truncate">
          {displayName}
        </div>
        <div className="text-xs text-gray-500 dark:text-gray-400 truncate">
          {subtitle}
        </div>
      </div>
    </div>
  );
}
