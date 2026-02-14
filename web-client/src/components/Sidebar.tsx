import { useState, useMemo, useRef, useEffect } from 'react';
import { Pencil, MessageSquarePlus, Users, X } from 'lucide-react';
import * as api from '../lib/api';
import { useConversationStore } from '../stores/conversationStore';
import type { PublicUserProfile } from '../types/api';
import ConversationItem from './ConversationItem';
import NewChatDialog from './NewChatDialog';
import NewGroupDialog from './NewGroupDialog';
import SidebarHeader from './SidebarHeader';
import UserProfileDrawer from './UserProfileDrawer';
import Avatar from './ui/Avatar';

export default function Sidebar() {
  const conversations = useConversationStore(state => state.conversations);
  const selectedConversationId = useConversationStore(state => state.selectedConversationId);
  const selectConversation = useConversationStore(state => state.selectConversation);
  const addConversation = useConversationStore(state => state.addConversation);
  const fetchConversations = useConversationStore(state => state.fetchConversations);

  const [showNewChat, setShowNewChat] = useState(false);
  const [showNewGroup, setShowNewGroup] = useState(false);
  const [showDrawer, setShowDrawer] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [showFabMenu, setShowFabMenu] = useState(false);
  const [globalResults, setGlobalResults] = useState<PublicUserProfile[]>([]);
  const [searchingGlobal, setSearchingGlobal] = useState(false);
  const fabRef = useRef<HTMLDivElement>(null);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Close FAB menu on outside click
  useEffect(() => {
    if (!showFabMenu) return;
    const handler = (e: MouseEvent) => {
      if (fabRef.current && !fabRef.current.contains(e.target as Node)) {
        setShowFabMenu(false);
      }
    };
    document.addEventListener('mousedown', handler);
    return () => document.removeEventListener('mousedown', handler);
  }, [showFabMenu]);

  // Debounced server-side user search
  useEffect(() => {
    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }

    const trimmed = searchQuery.trim();
    if (!trimmed || trimmed.length < 2) {
      setGlobalResults([]);
      setSearchingGlobal(false);
      return;
    }

    setSearchingGlobal(true);
    debounceRef.current = setTimeout(async () => {
      try {
        const results = await api.searchUsers(trimmed);
        setGlobalResults(Array.isArray(results) ? results : []);
      } catch {
        setGlobalResults([]);
      } finally {
        setSearchingGlobal(false);
      }
    }, 300);

    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [searchQuery]);

  const sorted = useMemo(() => {
    return [...conversations].sort((a, b) => {
      // Pinned conversations always come first (server-backed)
      if (a.is_pinned !== b.is_pinned) return a.is_pinned ? -1 : 1;
      // Among pinned, sort by pinned_at (most recent first)
      if (a.is_pinned && b.is_pinned) {
        return (b.pinned_at || 0) - (a.pinned_at || 0);
      }
      const ta = a.last_message_at || a.created_at || 0;
      const tb = b.last_message_at || b.created_at || 0;
      return tb - ta;
    });
  }, [conversations]);

  const filtered = useMemo(() => {
    if (!searchQuery.trim()) return sorted;
    const q = searchQuery.toLowerCase();
    return sorted.filter(conv => {
      if (conv.name?.toLowerCase().includes(q)) return true;
      if (conv.participants?.some(p =>
        p.display_name?.toLowerCase().includes(q) ||
        p.nickname?.toLowerCase().includes(q)
      )) return true;
      return false;
    });
  }, [sorted, searchQuery]);

  const handleStartChatWithUser = async (user: PublicUserProfile) => {
    try {
      const result = await api.createConversation(user.id);
      addConversation(result);
      selectConversation(result.conversation_id);
      setSearchQuery('');
      setGlobalResults([]);
      fetchConversations();
    } catch {
      // Conversation may already exist — refresh and try to find it
      await fetchConversations();
      setSearchQuery('');
      setGlobalResults([]);
    }
  };

  return (
    <div className="w-80 border-r border-gray-200 dark:border-white/10 bg-white dark:bg-sidebar-dark flex flex-col relative">
      <SidebarHeader
        onMenuClick={() => setShowDrawer(true)}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
      />

      {/* Results */}
      <div className="flex-1 overflow-y-auto">
        {/* Existing conversations */}
        {filtered.length > 0 && (
          <>
            {searchQuery.trim() && (
              <div className="px-4 py-1.5 text-[11px] font-semibold text-gray-400 dark:text-gray-500 uppercase tracking-wider">
                Chats
              </div>
            )}
            {filtered.map(conv => (
              <ConversationItem
                key={conv.conversation_id}
                conversation={conv}
                isSelected={conv.conversation_id === selectedConversationId}
                onClick={() => selectConversation(conv.conversation_id)}
              />
            ))}
          </>
        )}

        {/* Global user search results */}
        {searchQuery.trim().length >= 2 && (
          <>
            {searchingGlobal && globalResults.length === 0 && (
              <div className="px-4 py-3 text-sm text-gray-400 dark:text-gray-500">Searching people...</div>
            )}

            {globalResults.length > 0 && (
              <>
                <div className="px-4 py-1.5 text-[11px] font-semibold text-gray-400 dark:text-gray-500 uppercase tracking-wider mt-1">
                  People
                </div>
                {globalResults.map(user => (
                  <button
                    key={user.id}
                    onClick={() => handleStartChatWithUser(user)}
                    className="w-full flex items-center gap-3 px-4 py-2.5 text-left hover:bg-gray-50 dark:hover:bg-white/5 transition-colors"
                  >
                    <Avatar userId={user.id} name={user.nickname || user.display_name || ''} size="md" />
                    <div className="min-w-0 flex-1">
                      <div className="text-sm font-medium text-gray-900 dark:text-white truncate">
                        {user.display_name || user.nickname}
                      </div>
                      {user.nickname && (
                        <div className="text-xs text-gray-400 dark:text-gray-500 truncate">
                          @{user.nickname}
                        </div>
                      )}
                    </div>
                  </button>
                ))}
              </>
            )}
          </>
        )}

        {/* Empty states */}
        {filtered.length === 0 && globalResults.length === 0 && !searchingGlobal && (
          <div className="text-center text-gray-400 dark:text-gray-500 text-sm mt-8">
            {searchQuery.trim().length >= 2 ? 'No results found' : searchQuery.trim() ? 'Type 2+ characters to search' : 'No conversations yet'}
          </div>
        )}
      </div>

      {/* FAB (Floating Action Button) */}
      <div ref={fabRef} className="absolute bottom-5 right-5">
        {showFabMenu && (
          <div className="absolute bottom-14 right-0 bg-white dark:bg-dark-bg rounded-xl shadow-lg border border-gray-200 dark:border-white/10 overflow-hidden w-44 mb-1">
            <button
              onClick={() => { setShowNewChat(true); setShowFabMenu(false); }}
              className="w-full flex items-center gap-3 px-4 py-3 text-sm text-gray-700 dark:text-gray-200 hover:bg-gray-50 dark:hover:bg-white/5 transition-colors"
            >
              <MessageSquarePlus size={18} className="text-telegram" />
              New Chat
            </button>
            <button
              onClick={() => { setShowNewGroup(true); setShowFabMenu(false); }}
              className="w-full flex items-center gap-3 px-4 py-3 text-sm text-gray-700 dark:text-gray-200 hover:bg-gray-50 dark:hover:bg-white/5 transition-colors"
            >
              <Users size={18} className="text-telegram" />
              New Group
            </button>
          </div>
        )}

        <button
          onClick={() => setShowFabMenu(!showFabMenu)}
          className={`w-12 h-12 rounded-full bg-telegram hover:bg-telegram-dark text-white shadow-lg flex items-center justify-center transition-all duration-200 ${
            showFabMenu ? 'rotate-45' : ''
          }`}
        >
          {showFabMenu ? <X size={22} /> : <Pencil size={20} />}
        </button>
      </div>

      {/* Dialogs */}
      {showNewChat && <NewChatDialog onClose={() => setShowNewChat(false)} />}
      {showNewGroup && <NewGroupDialog onClose={() => setShowNewGroup(false)} />}

      {/* User Profile Drawer */}
      <UserProfileDrawer isOpen={showDrawer} onClose={() => setShowDrawer(false)} />
    </div>
  );
}
