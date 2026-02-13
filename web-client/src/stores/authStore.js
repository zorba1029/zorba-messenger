import { create } from 'zustand';
import * as api from '../lib/api.js';

export const useAuthStore = create((set, get) => ({
  user: null,
  isAuthenticated: false,

  // Store tokens + user but don't mark as authenticated yet (for nickname step)
  storeTokens: (accessToken, refreshToken, userId) => {
    api.setTokens(accessToken, refreshToken);
    set({ user: { id: userId } });
  },

  login: (accessToken, refreshToken, userId) => {
    api.setTokens(accessToken, refreshToken);
    set({ isAuthenticated: true, user: { id: userId } });
  },

  // Mark as authenticated (called after nickname is set)
  finishLogin: () => set({ isAuthenticated: true }),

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
