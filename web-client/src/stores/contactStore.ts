import { create } from 'zustand';
import * as api from '../lib/api';
import type { Contact } from '../types/api';

interface ContactState {
  contacts: Contact[];
  loading: boolean;
  fetchContacts: () => Promise<void>;
  addContact: (contactId: string) => Promise<void>;
  removeContact: (contactId: string) => Promise<void>;
  blockUser: (contactId: string, blocked: boolean) => Promise<void>;
}

export const useContactStore = create<ContactState>((set, get) => ({
  contacts: [],
  loading: false,

  fetchContacts: async () => {
    set({ loading: true });
    try {
      const contacts = await api.getContacts();
      set({ contacts });
    } finally {
      set({ loading: false });
    }
  },

  addContact: async (contactId: string) => {
    await api.addContact(contactId);
    get().fetchContacts();
  },

  removeContact: async (contactId: string) => {
    set(state => ({
      contacts: state.contacts.filter(c => c.contact_id !== contactId),
    }));
    try {
      await api.removeContact(contactId);
    } catch {
      get().fetchContacts();
    }
  },

  blockUser: async (contactId: string, blocked: boolean) => {
    // Optimistic update
    set(state => ({
      contacts: state.contacts.map(c =>
        c.contact_id === contactId ? { ...c, is_blocked: blocked } : c
      ),
    }));
    try {
      await api.blockUser(contactId, blocked);
    } catch {
      get().fetchContacts();
    }
  },
}));
