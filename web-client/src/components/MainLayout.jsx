import { useEffect } from 'react';
import { useConversationStore } from '../stores/conversationStore.js';
import { useWsStore } from '../stores/wsStore.js';
import { useAuthStore } from '../stores/authStore.js';
import { getAccessToken } from '../lib/api.js';
import UserInfo from './UserInfo.jsx';
import Sidebar from './Sidebar.jsx';
import ChatView from './ChatView.jsx';

export default function MainLayout() {
  const fetchConversations = useConversationStore(state => state.fetchConversations);
  const isConnected = useWsStore(state => state.isConnected);
  const connect = useWsStore(state => state.connect);
  const userId = useAuthStore(state => state.user?.id);

  useEffect(() => {
    fetchConversations();
  }, [fetchConversations]);

  useEffect(() => {
    if (!isConnected) {
      const token = getAccessToken();
      if (token && userId) {
        connect(token, userId);
      }
    }
  }, [isConnected, connect, userId]);

  return (
    <div className="flex flex-col h-screen">
      <UserInfo />
      <div className="flex flex-1 min-h-0">
        <Sidebar />
        <ChatView />
      </div>
    </div>
  );
}
