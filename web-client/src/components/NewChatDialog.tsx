import { useState, useCallback, useEffect, useRef } from 'react';
import { X, Search } from 'lucide-react';
import * as api from '../lib/api';
import { useConversationStore } from '../stores/conversationStore';
import type { PublicUserProfile } from '../types/api';
import Avatar from './ui/Avatar';

function looksLikeUuid(str: string): boolean {
  return str.includes('-') || str.replace(/-/g, '').length >= 32;
}

interface NewChatDialogProps {
  onClose: () => void;
}

export default function NewChatDialog({ onClose }: NewChatDialogProps) {
  const [input, setInput] = useState('');
  const [selectedUser, setSelectedUser] = useState<PublicUserProfile | null>(null);
  const [searchResults, setSearchResults] = useState<PublicUserProfile[]>([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const addConversation = useConversationStore(state => state.addConversation);
  const selectConversation = useConversationStore(state => state.selectConversation);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Debounced search when input changes
  useEffect(() => {
    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }

    const trimmed = input.trim();
    if (!trimmed || trimmed.length < 2 || looksLikeUuid(trimmed)) {
      setSearchResults([]);
      setSearching(false);
      return;
    }

    setSearching(true);
    debounceRef.current = setTimeout(async () => {
      try {
        const results = await api.searchUsers(trimmed);
        setSearchResults(Array.isArray(results) ? results : []);
      } catch {
        setSearchResults([]);
      } finally {
        setSearching(false);
      }
    }, 300);

    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [input]);

  const handleSelectUser = useCallback((user: PublicUserProfile) => {
    setSelectedUser(user);
    setInput(user.nickname || user.display_name || user.id);
    setSearchResults([]);
  }, []);

  const handleCreate = useCallback(async (e: React.FormEvent) => {
    e.preventDefault();
    const recipientId = selectedUser?.id || input.trim();
    if (!recipientId) return;

    setError('');
    setSubmitting(true);
    try {
      const result = await api.createConversation(recipientId);
      addConversation(result);
      selectConversation(result.conversation_id);
      onClose();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Failed to create conversation');
    } finally {
      setSubmitting(false);
    }
  }, [selectedUser, input, addConversation, selectConversation, onClose]);

  const handleInputChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setInput(e.target.value);
    setSelectedUser(null);
  }, []);

  return (
    <>
      {/* Backdrop */}
      <div
        className="fixed inset-0 z-50 bg-black/30 transition-opacity"
        onClick={onClose}
      />

      {/* Slide-in panel from right */}
      <div className="fixed top-0 right-0 bottom-0 z-50 w-80 bg-white dark:bg-dark-bg shadow-xl flex flex-col animate-slide-in-right">
        {/* Header */}
        <div className="h-14 flex items-center gap-3 px-4 border-b border-gray-200 dark:border-white/10 shrink-0">
          <button
            onClick={onClose}
            className="p-1 rounded-full hover:bg-gray-100 dark:hover:bg-white/10 text-gray-500 dark:text-gray-400 transition-colors"
          >
            <X size={20} />
          </button>
          <h3 className="text-base font-semibold text-gray-900 dark:text-white">New Chat</h3>
        </div>

        {/* Search input */}
        <div className="px-3 py-3 border-b border-gray-200 dark:border-white/10">
          {selectedUser && (
            <div className="flex items-center gap-2 mb-2 px-2 py-1.5 bg-telegram/10 dark:bg-telegram/20 rounded-lg">
              <Avatar userId={selectedUser.id} name={selectedUser.nickname || selectedUser.display_name || ''} size="sm" />
              <span className="text-sm font-medium text-telegram truncate flex-1">
                {selectedUser.nickname ? `@${selectedUser.nickname}` : selectedUser.display_name || selectedUser.id.slice(0, 8)}
              </span>
              <button
                onClick={() => { setSelectedUser(null); setInput(''); }}
                className="p-0.5 rounded-full hover:bg-telegram/20 text-telegram/60 transition-colors"
              >
                <X size={14} />
              </button>
            </div>
          )}

          <div className="relative">
            <Search size={16} className="absolute left-3 top-1/2 -translate-y-1/2 text-gray-400" />
            <input
              type="text"
              value={input}
              onChange={handleInputChange}
              placeholder="Search by nickname or paste ID"
              className="w-full bg-gray-100 dark:bg-white/10 text-sm text-gray-900 dark:text-white rounded-lg pl-9 pr-3 py-2 outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-telegram/30"
              autoFocus
            />
          </div>
        </div>

        {/* Error */}
        {error && (
          <div className="mx-3 mt-2 bg-red-50 dark:bg-red-500/10 text-red-600 dark:text-red-400 text-sm rounded-lg p-2">
            {error}
          </div>
        )}

        {/* Search results */}
        <div className="flex-1 overflow-y-auto">
          {searching && (
            <div className="px-4 py-3 text-sm text-gray-400">Searching...</div>
          )}

          {searchResults.map(user => (
            <button
              key={user.id}
              onClick={() => handleSelectUser(user)}
              className="w-full flex items-center gap-3 px-4 py-2.5 text-left hover:bg-gray-50 dark:hover:bg-white/5 transition-colors"
            >
              <Avatar userId={user.id} name={user.nickname || user.display_name || ''} size="md" />
              <div className="min-w-0 flex-1">
                <div className="text-sm font-medium text-gray-900 dark:text-white truncate">
                  {user.nickname && <span>@{user.nickname}</span>}
                  {user.display_name && (
                    <span className="text-gray-500 dark:text-gray-400 ml-1.5">{user.display_name}</span>
                  )}
                </div>
                {(user.phone_masked || user.email_masked) && (
                  <div className="text-xs text-gray-400 dark:text-gray-500 truncate">
                    {user.phone_masked || user.email_masked}
                  </div>
                )}
              </div>
            </button>
          ))}

          {!searching && searchResults.length === 0 && input.trim().length >= 2 && !looksLikeUuid(input.trim()) && !selectedUser && (
            <div className="px-4 py-6 text-center text-sm text-gray-400">
              No users found
            </div>
          )}
        </div>

        {/* Create button */}
        <div className="p-3 border-t border-gray-200 dark:border-white/10">
          <form onSubmit={handleCreate}>
            <button
              type="submit"
              disabled={submitting || (!selectedUser && !input.trim())}
              className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-2.5 text-sm font-medium transition-colors disabled:opacity-50"
            >
              {submitting ? 'Creating...' : 'Start Conversation'}
            </button>
          </form>
        </div>
      </div>
    </>
  );
}
