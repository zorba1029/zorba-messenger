import { Clock, Check, CheckCheck } from 'lucide-react';
import { useMessageStore } from '../stores/messageStore';
import { formatMessageTime } from '../lib/time';
import Avatar from './ui/Avatar';
import type { StoreMessage, MessageStatus } from '../types/api';

function StatusIcon({ message }: { message: StoreMessage }) {
  const messageStatus = useMessageStore(state => state.messageStatus);
  const status: MessageStatus | undefined =
    (message.event_id ? messageStatus[message.event_id] : undefined) ||
    (message.message_id ? messageStatus[message.message_id] : undefined);

  if (status === 'pending') return <Clock size={14} className="text-gray-400 dark:text-gray-500" />;
  if (status === 'sent') return <Check size={14} className="text-gray-400 dark:text-gray-500" />;
  if (status === 'delivered') return <CheckCheck size={14} className="text-gray-400 dark:text-gray-500" />;
  if (status === 'read') return <CheckCheck size={14} className="text-telegram" />;

  // Default: if message has a sequence_num, it was sent
  if (message.sequence_num) return <Check size={14} className="text-gray-400 dark:text-gray-500" />;

  return null;
}

interface MessageBubbleProps {
  message: StoreMessage;
  isOwn: boolean;
  senderName?: string;
  showAvatar?: boolean;
  showName?: boolean;
  showTimestamp?: boolean;
  isFirstInGroup?: boolean;
  isLastInGroup?: boolean;
}

export default function MessageBubble({
  message,
  isOwn,
  senderName,
  showAvatar = true,
  showName = false,
  showTimestamp = true,
  isFirstInGroup = true,
  isLastInGroup = true,
}: MessageBubbleProps) {
  const displayName = senderName || message.sender_id?.slice(0, 8) || '?';

  // Spacing based on grouping
  const topMargin = isFirstInGroup ? 'mt-2' : 'mt-0.5';

  return (
    <div className={`flex ${isOwn ? 'justify-end' : 'justify-start'} ${topMargin} animate-message-in`}>
      {/* Avatar column for received messages */}
      {!isOwn && (
        <div className="w-8 mr-2 flex-shrink-0 self-end">
          {showAvatar ? (
            <Avatar userId={message.sender_id} name={displayName} size="sm" />
          ) : null}
        </div>
      )}

      <div className={`max-w-[60%] ${isOwn
        ? 'bg-sent-light dark:bg-sent-dark rounded-xl rounded-br-sm'
        : 'bg-received-light dark:bg-received-dark rounded-xl rounded-bl-sm'
      } px-3 py-1.5 shadow-sm`}>
        {/* Sender name for received group messages */}
        {showName && !isOwn && (
          <div className="text-xs font-medium text-telegram mb-0.5">
            {displayName}
          </div>
        )}

        {/* Message text */}
        <div className="text-[15px] text-gray-900 dark:text-white whitespace-pre-wrap break-words">
          {message.text || message.content}
        </div>

        {/* Inline timestamp + status */}
        {showTimestamp && (
          <div className="flex items-center justify-end gap-1 -mb-0.5 mt-0.5">
            <span className="text-xs text-gray-500 dark:text-gray-400">
              {formatMessageTime(message.timestamp)}
            </span>
            {isOwn && <StatusIcon message={message} />}
          </div>
        )}
      </div>
    </div>
  );
}
