import { create } from 'zustand';
import * as api from '../lib/api.js';

export const useAuthStore = create((set, get) => ({
  user: null,
  isAuthenticated: false,

  login: (accessToken, refreshToken, userId) => {
    api.setTokens(accessToken, refreshToken);
    set({ isAuthenticated: true, user: { id: userId } });
  },

  logout: () => {
    api.clearTokens();
    set({ user: null, isAuthenticated: false });
  },

  setUser: (profile) => set({ user: profile }),

  loadFromStorage: async () => {
    const loaded = api.loadTokens();
    if (loaded) {
      try {
        const profile = await api.getProfile();
        set({ isAuthenticated: true, user: profile });
        return true;
      } catch {
        api.clearTokens();
        return false;
      }
    }
    return false;
  },
}));
