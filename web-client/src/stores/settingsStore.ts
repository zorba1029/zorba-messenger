import { create } from 'zustand';
import * as api from '../lib/api';
import type { UserSettings } from '../types/api';
import { useThemeStore } from './themeStore';

interface SettingsState {
  settings: UserSettings | null;
  loading: boolean;
  fetchSettings: () => Promise<void>;
  updateSettings: (partial: Partial<UserSettings>) => Promise<void>;
}

const DEFAULTS: UserSettings = {
  theme: 'system',
  language: 'en',
  notification_sound: true,
  notification_preview: true,
  send_read_receipts: true,
};

export const useSettingsStore = create<SettingsState>((set, get) => ({
  settings: null,
  loading: false,

  fetchSettings: async () => {
    set({ loading: true });
    try {
      const settings = await api.getSettings();
      set({ settings });
      // Sync theme with themeStore
      applyTheme(settings.theme);
    } catch {
      set({ settings: DEFAULTS });
    } finally {
      set({ loading: false });
    }
  },

  updateSettings: async (partial: Partial<UserSettings>) => {
    const current = get().settings || DEFAULTS;
    const optimistic = { ...current, ...partial };
    set({ settings: optimistic });

    // Apply theme immediately
    if (partial.theme) {
      applyTheme(partial.theme);
    }

    try {
      const updated = await api.updateSettings(partial);
      set({ settings: updated });
    } catch {
      set({ settings: current });
      if (partial.theme) {
        applyTheme(current.theme);
      }
    }
  },
}));

function applyTheme(theme: string) {
  const themeStore = useThemeStore.getState();
  if (theme === 'dark') {
    if (!themeStore.isDark) themeStore.toggle();
  } else if (theme === 'light') {
    if (themeStore.isDark) themeStore.toggle();
  } else {
    // 'system' — follow OS preference
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    if (themeStore.isDark !== prefersDark) themeStore.toggle();
  }
}
