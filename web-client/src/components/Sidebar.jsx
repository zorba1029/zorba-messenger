import { useState, useMemo } from 'react';
import { MessageSquarePlus, Users } from 'lucide-react';
import { useConversationStore } from '../stores/conversationStore.js';
import ConversationItem from './ConversationItem.jsx';
import NewChatDialog from './NewChatDialog.jsx';
import NewGroupDialog from './NewGroupDialog.jsx';

export default function Sidebar() {
  const conversations = useConversationStore(state => state.conversations);
  const selectedConversationId = useConversationStore(state => state.selectedConversationId);
  const selectConversation = useConversationStore(state => state.selectConversation);
  const [showNewChat, setShowNewChat] = useState(false);
  const [showNewGroup, setShowNewGroup] = useState(false);

  const sorted = useMemo(() => {
    return [...conversations].sort((a, b) => {
      const ta = a.last_message_at || a.created_at || 0;
      const tb = b.last_message_at || b.created_at || 0;
      return tb - ta;
    });
  }, [conversations]);

  return (
    <div className="w-80 border-r border-gray-200 bg-white flex flex-col">
      <div className="p-3 border-b border-gray-200">
        <h2 className="text-lg font-semibold text-gray-900 mb-2">Chats</h2>
        <div className="flex gap-2">
          <button
            onClick={() => setShowNewChat(true)}
            className="flex-1 flex items-center justify-center gap-1 text-sm bg-blue-50 text-blue-600 rounded-lg py-1.5 hover:bg-blue-100 transition-colors"
          >
            <MessageSquarePlus size={16} />
            New Chat
          </button>
          <button
            onClick={() => setShowNewGroup(true)}
            className="flex-1 flex items-center justify-center gap-1 text-sm bg-blue-50 text-blue-600 rounded-lg py-1.5 hover:bg-blue-100 transition-colors"
          >
            <Users size={16} />
            New Group
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto">
        {sorted.length === 0 ? (
          <div className="text-center text-gray-400 text-sm mt-8">
            No conversations yet
          </div>
        ) : (
          sorted.map(conv => (
            <ConversationItem
              key={conv.conversation_id}
              conversation={conv}
              isSelected={conv.conversation_id === selectedConversationId}
              onClick={() => selectConversation(conv.conversation_id)}
            />
          ))
        )}
      </div>

      {showNewChat && <NewChatDialog onClose={() => setShowNewChat(false)} />}
      {showNewGroup && <NewGroupDialog onClose={() => setShowNewGroup(false)} />}
    </div>
  );
}
