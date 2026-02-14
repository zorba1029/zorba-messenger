import { useEffect } from 'react';
import { UserMinus, Ban, ShieldCheck } from 'lucide-react';
import { useContactStore } from '../stores/contactStore';
import Avatar from './ui/Avatar';

interface ContactsPanelProps {
  onClose: () => void;
}

export default function ContactsPanel({ onClose }: ContactsPanelProps) {
  const contacts = useContactStore(state => state.contacts);
  const loading = useContactStore(state => state.loading);
  const fetchContacts = useContactStore(state => state.fetchContacts);
  const removeContact = useContactStore(state => state.removeContact);
  const blockUser = useContactStore(state => state.blockUser);

  useEffect(() => {
    fetchContacts();
  }, [fetchContacts]);

  const blockedContacts = contacts.filter(c => c.is_blocked);
  const normalContacts = contacts.filter(c => !c.is_blocked);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40" onClick={onClose}>
      <div
        className="bg-white dark:bg-dark-surface rounded-xl shadow-2xl w-[400px] max-h-[80vh] flex flex-col"
        onClick={e => e.stopPropagation()}
      >
        <div className="px-5 py-4 border-b border-gray-200 dark:border-white/10">
          <h2 className="text-lg font-semibold text-gray-900 dark:text-white">Contacts</h2>
          <p className="text-sm text-gray-500 dark:text-gray-400 mt-0.5">
            {contacts.length} contact{contacts.length !== 1 ? 's' : ''}
          </p>
        </div>

        <div className="flex-1 overflow-y-auto">
          {loading && contacts.length === 0 && (
            <div className="text-center py-8 text-gray-400">Loading...</div>
          )}

          {!loading && contacts.length === 0 && (
            <div className="text-center py-8 text-gray-400">
              No contacts yet. Search for users to add them.
            </div>
          )}

          {normalContacts.map(contact => (
            <div key={contact.contact_id} className="flex items-center gap-3 px-5 py-3 hover:bg-gray-50 dark:hover:bg-white/5">
              <Avatar userId={contact.contact_id} name={contact.display_name || contact.nickname || ''} size="md" />
              <div className="flex-1 min-w-0">
                <div className="text-sm font-medium text-gray-900 dark:text-white truncate">
                  {contact.display_name || contact.nickname || contact.contact_id.slice(0, 8)}
                </div>
                {contact.nickname && (
                  <div className="text-xs text-gray-400 truncate">@{contact.nickname}</div>
                )}
              </div>
              <div className="flex items-center gap-1">
                <button
                  onClick={() => blockUser(contact.contact_id, true)}
                  className="p-1.5 text-gray-400 hover:text-red-500 rounded-lg hover:bg-gray-100 dark:hover:bg-white/10 transition-colors"
                  title="Block"
                >
                  <Ban size={16} />
                </button>
                <button
                  onClick={() => removeContact(contact.contact_id)}
                  className="p-1.5 text-gray-400 hover:text-red-500 rounded-lg hover:bg-gray-100 dark:hover:bg-white/10 transition-colors"
                  title="Remove contact"
                >
                  <UserMinus size={16} />
                </button>
              </div>
            </div>
          ))}

          {blockedContacts.length > 0 && (
            <>
              <div className="px-5 py-2 text-[11px] font-semibold text-gray-400 dark:text-gray-500 uppercase tracking-wider mt-2">
                Blocked
              </div>
              {blockedContacts.map(contact => (
                <div key={contact.contact_id} className="flex items-center gap-3 px-5 py-3 hover:bg-gray-50 dark:hover:bg-white/5 opacity-60">
                  <Avatar userId={contact.contact_id} name={contact.display_name || contact.nickname || ''} size="md" />
                  <div className="flex-1 min-w-0">
                    <div className="text-sm font-medium text-gray-900 dark:text-white truncate">
                      {contact.display_name || contact.nickname || contact.contact_id.slice(0, 8)}
                    </div>
                  </div>
                  <button
                    onClick={() => blockUser(contact.contact_id, false)}
                    className="p-1.5 text-gray-400 hover:text-green-500 rounded-lg hover:bg-gray-100 dark:hover:bg-white/10 transition-colors"
                    title="Unblock"
                  >
                    <ShieldCheck size={16} />
                  </button>
                </div>
              ))}
            </>
          )}
        </div>

        <div className="px-5 py-3 border-t border-gray-200 dark:border-white/10 flex justify-end">
          <button
            onClick={onClose}
            className="px-4 py-2 text-sm rounded-lg bg-gray-100 dark:bg-white/10 text-gray-700 dark:text-gray-300 hover:bg-gray-200 dark:hover:bg-white/15 transition-colors"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
