import { Clock, Check, CheckCheck } from 'lucide-react';
import { useMessageStore } from '../stores/messageStore.js';

function formatTime(timestamp) {
  if (!timestamp) return '';
  const d = new Date(typeof timestamp === 'number' ? timestamp : Date.parse(timestamp));
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

function StatusIcon({ message }) {
  const messageStatus = useMessageStore(state => state.messageStatus);
  const status = messageStatus[message.event_id] || messageStatus[message.message_id];

  if (status === 'pending') return <Clock size={12} className="text-gray-400" />;
  if (status === 'sent') return <Check size={12} className="text-gray-400" />;
  if (status === 'delivered') return <CheckCheck size={12} className="text-gray-400" />;
  if (status === 'read') return <CheckCheck size={12} className="text-blue-500" />;

  // Default: if message has a sequence_num, it was sent
  if (message.sequence_num) return <Check size={12} className="text-gray-400" />;

  return null;
}

export default function MessageBubble({ message, isOwn }) {
  const shortSender = message.sender_id?.slice(0, 8);

  return (
    <div className={`flex ${isOwn ? 'justify-end' : 'justify-start'}`}>
      <div className={`max-w-xs lg:max-w-md rounded-lg px-3 py-2 ${
        isOwn
          ? 'bg-blue-500 text-white'
          : 'bg-gray-200 text-gray-900'
      }`}>
        {!isOwn && (
          <div className="text-xs opacity-60 mb-0.5">{shortSender}</div>
        )}
        <div className="text-sm whitespace-pre-wrap break-words">
          {message.text || message.content}
        </div>
        <div className={`flex items-center justify-end gap-1 mt-0.5 ${
          isOwn ? 'text-blue-100' : 'text-gray-400'
        }`}>
          <span className="text-[10px]">{formatTime(message.timestamp)}</span>
          {isOwn && <StatusIcon message={message} />}
        </div>
      </div>
    </div>
  );
}
