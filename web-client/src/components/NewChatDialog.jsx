import { useState, useCallback } from 'react';
import { UserPlus, X } from 'lucide-react';
import * as api from '../lib/api.js';
import { useConversationStore } from '../stores/conversationStore.js';

export default function NewChatDialog({ onClose }) {
  const [recipientId, setRecipientId] = useState('');
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const addConversation = useConversationStore(state => state.addConversation);
  const selectConversation = useConversationStore(state => state.selectConversation);

  const handleCreate = useCallback(async (e) => {
    e.preventDefault();
    const trimmed = recipientId.trim();
    if (!trimmed) return;

    setError('');
    setSubmitting(true);
    try {
      const result = await api.createConversation(trimmed);
      addConversation(result);
      selectConversation(result.conversation_id);
      onClose();
    } catch (err) {
      setError(err.message || 'Failed to create conversation');
    } finally {
      setSubmitting(false);
    }
  }, [recipientId, addConversation, selectConversation, onClose]);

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
          <input
            type="text"
            value={recipientId}
            onChange={(e) => setRecipientId(e.target.value)}
            placeholder="Paste user ID"
            className="w-full border border-gray-300 rounded-lg px-3 py-2 text-sm mb-3 focus:outline-none focus:ring-2 focus:ring-blue-500"
            required
          />
          <div className="flex gap-2 justify-end">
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
