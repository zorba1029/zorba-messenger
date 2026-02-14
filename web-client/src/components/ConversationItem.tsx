import { useState, useCallback } from 'react';
import { Pin, BellOff, Trash2, Volume2, VolumeOff, Archive } from 'lucide-react';
import { formatConversationTime } from '../lib/time';
import { useConversationStore } from '../stores/conversationStore';
import type { ConversationSummary } from '../types/api';
import Avatar from './ui/Avatar';
import ContextMenu, { type ContextMenuItem } from './ui/ContextMenu';

interface ConversationItemProps {
  conversation: ConversationSummary;
  isSelected: boolean;
  onClick: () => void;
}

export default function ConversationItem({ conversation, isSelected, onClick }: ConversationItemProps) {
  const isGroup = conversation.conversation_type === 1;
  const convId = conversation.conversation_id;

  // Read from server-backed conversation object
  const isPinned = conversation.is_pinned;
  const isMuted = conversation.muted_until != null && conversation.muted_until > Date.now();
  const unreadCount = conversation.unread_count;

  const pinConversation = useConversationStore(state => state.pinConversation);
  const muteConversation = useConversationStore(state => state.muteConversation);
  const archiveConversation = useConversationStore(state => state.archiveConversation);
  const removeConversation = useConversationStore(state => state.removeConversation);

  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);

  // For direct chats, use the other participant's info
  let displayName: string;
  let subtitle: string | null = null;
  if (!isGroup && conversation.participants?.length) {
    const participant = conversation.participants[0];
    displayName = participant.display_name || participant.nickname || convId.slice(0, 8);
    subtitle = participant.phone_masked || participant.email_masked || null;
  } else {
    displayName = conversation.name || convId.slice(0, 8);
  }

  const timeStr = formatConversationTime(conversation.last_message_at);
  const avatarId = !isGroup && conversation.participants?.length
    ? conversation.participants[0].user_id
    : convId;

  const handleContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setContextMenu({ x: e.clientX, y: e.clientY });
  }, []);

  const menuItems: ContextMenuItem[] = [
    {
      label: isPinned ? 'Unpin from Top' : 'Pin to Top',
      icon: <Pin size={16} className={isPinned ? 'text-telegram' : ''} />,
      onClick: () => pinConversation(convId, !isPinned),
    },
    {
      label: isMuted ? 'Unmute' : 'Mute',
      icon: isMuted ? <Volume2 size={16} /> : <VolumeOff size={16} />,
      onClick: () => muteConversation(convId, isMuted ? 0 : 253402300800000), // unmute or mute forever
    },
    {
      label: 'Archive Chat',
      icon: <Archive size={16} />,
      onClick: () => archiveConversation(convId, true),
    },
    {
      label: 'Delete Chat',
      icon: <Trash2 size={16} />,
      danger: true,
      onClick: () => removeConversation(convId),
    },
  ];

  return (
    <>
      <button
        onClick={onClick}
        onContextMenu={handleContextMenu}
        className={`w-full flex items-center gap-3 px-3 py-2.5 text-left transition-colors relative ${
          isSelected
            ? 'bg-telegram/10 dark:bg-telegram/20'
            : 'hover:bg-gray-50 dark:hover:bg-white/5'
        }`}
      >
        {/* Left border indicator for selected */}
        {isSelected && (
          <div className="absolute left-0 top-0 bottom-0 w-[3px] bg-telegram rounded-r" />
        )}

        <Avatar
          userId={avatarId}
          name={displayName}
          size="md"
        />

        <div className="flex-1 min-w-0">
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium text-gray-900 dark:text-white truncate">
              {displayName}
            </span>
            <div className="flex items-center gap-1 ml-2 shrink-0">
              {timeStr && (
                <span className={`text-xs ${
                  isSelected ? 'text-telegram' : 'text-gray-400 dark:text-gray-500'
                }`}>
                  {timeStr}
                </span>
              )}
            </div>
          </div>
          <div className="flex items-center justify-between mt-0.5">
            <span className="text-[13px] text-gray-500 dark:text-gray-400 truncate">
              {subtitle || (isGroup ? `${conversation.member_count || 0} members` : '\u00A0')}
            </span>
            <div className="flex items-center gap-1 ml-2 shrink-0">
              {isMuted && <BellOff size={14} className="text-gray-400 dark:text-gray-500" />}
              {isPinned && <Pin size={14} className="text-gray-400 dark:text-gray-500" />}
              {unreadCount > 0 && (
                <span className={`min-w-[20px] h-5 flex items-center justify-center rounded-full px-1.5 text-xs font-semibold text-white ${
                  isMuted ? 'bg-gray-400' : 'bg-telegram'
                }`}>
                  {unreadCount > 99 ? '99+' : unreadCount}
                </span>
              )}
            </div>
          </div>
        </div>
      </button>

      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          items={menuItems}
          onClose={() => setContextMenu(null)}
        />
      )}
    </>
  );
}
