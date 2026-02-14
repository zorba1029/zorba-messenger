import { create } from 'zustand';
import * as api from '../lib/api';
import type { UserProfile } from '../types/api';

interface AuthState {
  user: UserProfile | null;
  isAuthenticated: boolean;
  needsRegistration: boolean;
  storeTokens: (accessToken: string, refreshToken: string, userId: string) => void;
  login: (accessToken: string, refreshToken: string, userId: string) => void;
  finishLogin: () => void;
  setNeedsRegistration: (needs: boolean) => void;
  logout: () => void;
  setUser: (profile: UserProfile) => void;
  loadFromStorage: () => Promise<boolean | string>;
}

export const useAuthStore = create<AuthState>((set, get) => ({
  user: null,
  isAuthenticated: false,
  needsRegistration: false,

  // Store tokens + user but don't mark as authenticated yet (for registration step)
  storeTokens: (accessToken: string, refreshToken: string, userId: string) => {
    api.setTokens(accessToken, refreshToken);
    set({ user: { id: userId } });
  },

  login: (accessToken: string, refreshToken: string, userId: string) => {
    api.setTokens(accessToken, refreshToken);
    set({ isAuthenticated: true, user: { id: userId } });
  },

  // Mark as authenticated (called after registration is complete)
  finishLogin: () => set({ isAuthenticated: true, needsRegistration: false }),

  // Mark that user needs to complete registration
  setNeedsRegistration: (needs: boolean) => set({ needsRegistration: needs }),

  logout: () => {
    api.clearTokens();
    set({ user: null, isAuthenticated: false, needsRegistration: false });
  },

  setUser: (profile: UserProfile) => set({ user: profile }),

  loadFromStorage: async (): Promise<boolean | string> => {
    const loaded = api.loadTokens();
    if (loaded) {
      try {
        const profile = await api.getProfile();
        if (!profile.registration_complete) {
          set({ user: profile, needsRegistration: true, isAuthenticated: false });
          return 'needs_registration';
        }
        set({ isAuthenticated: true, user: profile, needsRegistration: false });
        return true;
      } catch {
        api.clearTokens();
        return false;
      }
    }
    return false;
  },
}));
