import { useEffect } from 'react';
import { useConversationStore } from '../stores/conversationStore';
import { useWsStore } from '../stores/wsStore';
import { useAuthStore } from '../stores/authStore';
import { getAccessToken } from '../lib/api';
import Sidebar from './Sidebar';
import ChatView from './ChatView';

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
    <div className="flex h-screen bg-white dark:bg-dark-bg">
      <Sidebar />
      <ChatView />
    </div>
  );
}
