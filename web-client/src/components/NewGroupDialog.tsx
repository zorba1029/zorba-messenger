import { useState, useCallback, useEffect, useRef } from 'react';
import { X, ArrowLeft, ArrowRight, Search, Users } from 'lucide-react';
import * as api from '../lib/api';
import { useConversationStore } from '../stores/conversationStore';
import type { PublicUserProfile, ConversationSummary } from '../types/api';
import Avatar from './ui/Avatar';

interface NewGroupDialogProps {
  onClose: () => void;
}

export default function NewGroupDialog({ onClose }: NewGroupDialogProps) {
  const [step, setStep] = useState<1 | 2>(1);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [members, setMembers] = useState<PublicUserProfile[]>([]);
  const [searchInput, setSearchInput] = useState('');
  const [searchResults, setSearchResults] = useState<PublicUserProfile[]>([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const addConversation = useConversationStore(state => state.addConversation);
  const selectConversation = useConversationStore(state => state.selectConversation);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Debounced member search
  useEffect(() => {
    if (debounceRef.current) clearTimeout(debounceRef.current);

    const trimmed = searchInput.trim();
    if (!trimmed || trimmed.length < 2) {
      setSearchResults([]);
      setSearching(false);
      return;
    }

    setSearching(true);
    debounceRef.current = setTimeout(async () => {
      try {
        const results = await api.searchUsers(trimmed);
        const filtered = (Array.isArray(results) ? results : []).filter(
          (u: PublicUserProfile) => !members.some(m => m.id === u.id)
        );
        setSearchResults(filtered);
      } catch {
        setSearchResults([]);
      } finally {
        setSearching(false);
      }
    }, 300);

    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [searchInput, members]);

  const addMember = useCallback((user: PublicUserProfile) => {
    setMembers(prev => [...prev, user]);
    setSearchInput('');
    setSearchResults([]);
  }, []);

  const removeMember = useCallback((userId: string) => {
    setMembers(prev => prev.filter(m => m.id !== userId));
  }, []);

  const handleCreate = useCallback(async () => {
    const trimmedName = name.trim();
    if (!trimmedName) return;

    setError('');
    setSubmitting(true);
    try {
      const group = await api.createGroup(trimmedName, description.trim());

      const ids = members.map(m => m.id);
      const groupId = group.group_id || group.id || '';
      if (ids.length > 0) {
        await api.addGroupMembers(groupId, ids);
      }

      const conversationId = group.conversation_id || groupId;
      const conv: ConversationSummary = {
        conversation_id: conversationId,
        conversation_type: 1,
        name: trimmedName,
        created_at: Date.now(),
        last_sequence: 0,
        last_read_seq: 0,
        unread_count: 0,
        is_pinned: false,
        is_archived: false,
      };
      addConversation(conv);
      selectConversation(conversationId);
      onClose();
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Failed to create group');
    } finally {
      setSubmitting(false);
    }
  }, [name, description, members, addConversation, selectConversation, onClose]);

  return (
    <>
      {/* Backdrop */}
      <div
        className="fixed inset-0 z-50 bg-black/30 transition-opacity"
        onClick={onClose}
      />

      {/* Slide-in panel */}
      <div className="fixed top-0 right-0 bottom-0 z-50 w-80 bg-white dark:bg-dark-bg shadow-xl flex flex-col animate-slide-in-right">
        {/* Header */}
        <div className="h-14 flex items-center gap-3 px-4 border-b border-gray-200 dark:border-white/10 shrink-0">
          {step === 2 ? (
            <button
              onClick={() => setStep(1)}
              className="p-1 rounded-full hover:bg-gray-100 dark:hover:bg-white/10 text-gray-500 dark:text-gray-400 transition-colors"
            >
              <ArrowLeft size={20} />
            </button>
          ) : (
            <button
              onClick={onClose}
              className="p-1 rounded-full hover:bg-gray-100 dark:hover:bg-white/10 text-gray-500 dark:text-gray-400 transition-colors"
            >
              <X size={20} />
            </button>
          )}
          <h3 className="text-base font-semibold text-gray-900 dark:text-white flex-1">
            {step === 1 ? 'New Group' : 'Add Members'}
          </h3>
          {step === 1 && (
            <span className="text-xs text-gray-400">Step 1 of 2</span>
          )}
          {step === 2 && (
            <span className="text-xs text-gray-400">Step 2 of 2</span>
          )}
        </div>

        {/* Error */}
        {error && (
          <div className="mx-3 mt-2 bg-red-50 dark:bg-red-500/10 text-red-600 dark:text-red-400 text-sm rounded-lg p-2">
            {error}
          </div>
        )}

        {/* Step 1: Group info */}
        {step === 1 && (
          <div className="flex-1 flex flex-col">
            <div className="px-4 py-4 flex-1">
              {/* Group avatar preview */}
              <div className="flex justify-center mb-5">
                <div className="w-20 h-20 rounded-full bg-telegram/10 dark:bg-telegram/20 flex items-center justify-center">
                  <Users size={32} className="text-telegram" />
                </div>
              </div>

              <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
                Group Name
              </label>
              <input
                type="text"
                value={name}
                onChange={e => setName(e.target.value)}
                placeholder="Enter group name"
                className="w-full bg-gray-100 dark:bg-white/10 text-sm text-gray-900 dark:text-white rounded-lg px-3 py-2.5 outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-telegram/30 mb-4"
                autoFocus
              />

              <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
                Description <span className="text-gray-400 font-normal normal-case">(optional)</span>
              </label>
              <textarea
                value={description}
                onChange={e => setDescription(e.target.value)}
                placeholder="What is this group about?"
                rows={3}
                className="w-full bg-gray-100 dark:bg-white/10 text-sm text-gray-900 dark:text-white rounded-lg px-3 py-2.5 outline-none resize-none placeholder:text-gray-400 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-telegram/30"
              />
            </div>

            <div className="p-3 border-t border-gray-200 dark:border-white/10">
              <button
                onClick={() => setStep(2)}
                disabled={!name.trim()}
                className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-2.5 text-sm font-medium transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
              >
                Next
                <ArrowRight size={16} />
              </button>
            </div>
          </div>
        )}

        {/* Step 2: Add members */}
        {step === 2 && (
          <div className="flex-1 flex flex-col min-h-0">
            {/* Member chips */}
            {members.length > 0 && (
              <div className="px-3 pt-3 flex flex-wrap gap-1.5">
                {members.map(m => (
                  <div
                    key={m.id}
                    className="flex items-center gap-1.5 bg-telegram/10 dark:bg-telegram/20 text-telegram text-xs font-medium px-2 py-1 rounded-full"
                  >
                    <span>@{m.nickname || m.display_name || m.id.slice(0, 6)}</span>
                    <button
                      onClick={() => removeMember(m.id)}
                      className="hover:bg-telegram/20 rounded-full p-0.5"
                    >
                      <X size={12} />
                    </button>
                  </div>
                ))}
              </div>
            )}

            {/* Search input */}
            <div className="px-3 py-3">
              <div className="relative">
                <Search size={16} className="absolute left-3 top-1/2 -translate-y-1/2 text-gray-400" />
                <input
                  type="text"
                  value={searchInput}
                  onChange={e => setSearchInput(e.target.value)}
                  placeholder="Search by nickname"
                  className="w-full bg-gray-100 dark:bg-white/10 text-sm text-gray-900 dark:text-white rounded-lg pl-9 pr-3 py-2 outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-telegram/30"
                  autoFocus
                />
              </div>
            </div>

            {/* Search results */}
            <div className="flex-1 overflow-y-auto">
              {searching && (
                <div className="px-4 py-3 text-sm text-gray-400">Searching...</div>
              )}

              {searchResults.map(user => (
                <button
                  key={user.id}
                  onClick={() => addMember(user)}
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
            </div>

            {/* Create button */}
            <div className="p-3 border-t border-gray-200 dark:border-white/10">
              <button
                onClick={handleCreate}
                disabled={submitting}
                className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-2.5 text-sm font-medium transition-colors disabled:opacity-50"
              >
                {submitting ? 'Creating...' : `Create Group${members.length > 0 ? ` (${members.length} members)` : ''}`}
              </button>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
