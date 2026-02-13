import { useState, useCallback, useEffect, useRef } from 'react';
import { UserPlus, X, Search } from 'lucide-react';
import * as api from '../lib/api.js';
import { useConversationStore } from '../stores/conversationStore.js';

function looksLikeUuid(str) {
  return str.includes('-') || str.replace(/-/g, '').length >= 32;
}

export default function NewChatDialog({ onClose }) {
  const [input, setInput] = useState('');
  const [selectedUser, setSelectedUser] = useState(null);
  const [searchResults, setSearchResults] = useState([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const addConversation = useConversationStore(state => state.addConversation);
  const selectConversation = useConversationStore(state => state.selectConversation);
  const debounceRef = useRef(null);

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

  const handleSelectUser = useCallback((user) => {
    setSelectedUser(user);
    setInput(user.nickname || user.display_name || user.id);
    setSearchResults([]);
  }, []);

  const handleCreate = useCallback(async (e) => {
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
    } catch (err) {
      setError(err.message || 'Failed to create conversation');
    } finally {
      setSubmitting(false);
    }
  }, [selectedUser, input, addConversation, selectConversation, onClose]);

  const handleInputChange = useCallback((e) => {
    setInput(e.target.value);
    setSelectedUser(null);
  }, []);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/30">
      <div className="bg-white rounded-lg shadow-sm p-6 w-full max-w-sm">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-2">
            <UserPlus size={18} className="text-blue-500" />
            <h3 className="text-lg font-semibold">New Conversation</h3>
          </div>
          <button onClick={onClose} className="text-gray-400 hover:text-gray-600 transition-colors">
            <X size={18} />
          </button>
        </div>

        {error && (
          <div className="bg-red-50 text-red-600 text-sm rounded-lg p-2 mb-3">
            {error}
          </div>
        )}

        <form onSubmit={handleCreate}>
          <div className="relative">
            <input
              type="text"
              value={input}
              onChange={handleInputChange}
              placeholder="Search by nickname or paste user ID"
              className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm mb-1 focus:outline-none focus:ring-2 focus:ring-blue-500"
              required
            />

            {/* Search results dropdown */}
            {searchResults.length > 0 && !selectedUser && (
              <div className="absolute left-0 right-0 top-full z-10 bg-white border border-gray-200 rounded-lg shadow-lg max-h-48 overflow-y-auto">
                {searchResults.map((user) => (
                  <button
                    key={user.id}
                    type="button"
                    onClick={() => handleSelectUser(user)}
                    className="w-full flex items-center gap-3 px-3 py-2 text-left hover:bg-gray-50 transition-colors"
                  >
                    <Search size={14} className="text-gray-400 shrink-0" />
                    <div className="min-w-0">
                      <div className="text-sm font-medium text-gray-900 truncate">
                        {user.nickname && <span>@{user.nickname}</span>}
                        {user.display_name && (
                          <span className="text-gray-500 ml-1">{user.display_name}</span>
                        )}
                      </div>
                      {(user.phone_masked || user.email_masked) && (
                        <div className="text-xs text-gray-400 truncate">
                          {user.phone_masked || user.email_masked}
                        </div>
                      )}
                    </div>
                  </button>
                ))}
              </div>
            )}

            {/* Searching indicator */}
            {searching && (
              <div className="absolute left-0 right-0 top-full z-10 bg-white border border-gray-200 rounded-lg shadow-lg px-3 py-2">
                <span className="text-xs text-gray-400">Searching...</span>
              </div>
            )}
          </div>

          {selectedUser && (
            <div className="flex items-center gap-2 mb-3 mt-1 px-2 py-1.5 bg-blue-50 rounded-lg text-sm">
              <span className="text-blue-700 font-medium">
                {selectedUser.nickname ? `@${selectedUser.nickname}` : selectedUser.display_name || selectedUser.id.slice(0, 8)}
              </span>
              <button
                type="button"
                onClick={() => { setSelectedUser(null); setInput(''); }}
                className="ml-auto text-blue-400 hover:text-blue-600"
              >
                <X size={14} />
              </button>
            </div>
          )}

          <div className="flex gap-2 justify-end mt-3">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-1.5 text-sm text-gray-600 hover:text-gray-800 transition-colors"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="px-4 py-1.5 text-sm bg-blue-500 text-white rounded-lg hover:bg-blue-600 transition-colors disabled:opacity-50"
            >
              {submitting ? 'Creating...' : 'Create'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
