import { MessageCircle, Users } from 'lucide-react';

function formatRelativeTime(timestamp) {
  if (!timestamp) return '';
  const now = Date.now();
  const diff = now - timestamp;
  const minutes = Math.floor(diff / 60000);
  if (minutes < 1) return 'now';
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  const days = Math.floor(hours / 24);
  return `${days}d`;
}

export default function ConversationItem({ conversation, isSelected, onClick }) {
  const isGroup = conversation.conversation_type === 1;
  const shortId = conversation.conversation_id?.slice(0, 8) || '???';

  // For direct chats, use the other participant's info if available
  let displayName;
  let subtitle = null;
  if (!isGroup && conversation.participants?.length > 0) {
    const participant = conversation.participants[0];
    displayName = participant.display_name || participant.nickname || shortId;
    subtitle = participant.phone_masked || participant.email_masked || null;
  } else {
    displayName = conversation.name || shortId;
  }

  return (
    <button
      onClick={onClick}
      className={`w-full flex items-center gap-3 px-3 py-3 text-left transition-colors ${
        isSelected ? 'bg-blue-50' : 'hover:bg-gray-50'
      }`}
    >
      <div className={`w-10 h-10 rounded-full flex items-center justify-center ${
        isGroup ? 'bg-purple-100' : 'bg-gray-100'
      }`}>
        {isGroup ? (
          <Users size={18} className="text-purple-500" />
        ) : (
          <MessageCircle size={18} className="text-gray-500" />
        )}
      </div>
      <div className="flex-1 min-w-0">
        <div className="flex items-center justify-between">
          <span className="text-sm font-medium text-gray-900 truncate">
            {displayName}
          </span>
          <span className="text-xs text-gray-400 ml-2 shrink-0">
            {formatRelativeTime(conversation.last_message_at)}
          </span>
        </div>
        {subtitle && (
          <div className="text-xs text-gray-400 truncate">{subtitle}</div>
        )}
        <span className={`text-xs px-1.5 py-0.5 rounded ${
          isGroup
            ? 'bg-purple-50 text-purple-600'
            : 'bg-gray-100 text-gray-500'
        }`}>
          {isGroup ? 'Group' : 'Direct'}
        </span>
      </div>
    </button>
  );
}
