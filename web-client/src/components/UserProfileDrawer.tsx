import { useEffect } from 'react';
import { LogOut, Moon, Sun, X } from 'lucide-react';
import { useAuthStore } from '../stores/authStore';
import { useWsStore } from '../stores/wsStore';
import { useThemeStore } from '../stores/themeStore';
import Avatar from './ui/Avatar';

interface UserProfileDrawerProps {
  isOpen: boolean;
  onClose: () => void;
}

export default function UserProfileDrawer({ isOpen, onClose }: UserProfileDrawerProps) {
  const user = useAuthStore(state => state.user);
  const logout = useAuthStore(state => state.logout);
  const disconnect = useWsStore(state => state.disconnect);
  const isDark = useThemeStore(state => state.isDark);
  const toggleTheme = useThemeStore(state => state.toggle);

  // Close on Escape
  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [isOpen, onClose]);

  const handleLogout = () => {
    disconnect();
    logout();
    onClose();
  };

  const displayName = user?.display_name || user?.nickname || 'User';
  const contactInfo = user?.phone_masked || user?.email_masked;

  return (
    <>
      {/* Backdrop */}
      <div
        className={`absolute inset-0 z-40 bg-black/30 transition-opacity duration-200 ${
          isOpen ? 'opacity-100' : 'opacity-0 pointer-events-none'
        }`}
        onClick={onClose}
      />

      {/* Drawer */}
      <div
        className={`absolute inset-y-0 left-0 z-50 w-72 bg-white dark:bg-dark-bg shadow-xl flex flex-col transition-transform duration-200 ease-out ${
          isOpen ? 'translate-x-0' : '-translate-x-full'
        }`}
      >
        {/* Header area with user info */}
        <div className="bg-telegram p-5 pb-4">
          <div className="flex items-start justify-between mb-4">
            <Avatar userId={user?.id} name={displayName} size="lg" />
            <button
              onClick={onClose}
              className="p-1 rounded-full hover:bg-white/20 text-white/80 transition-colors"
            >
              <X size={18} />
            </button>
          </div>
          <div className="text-white font-semibold text-base">{displayName}</div>
          {user?.nickname && (
            <div className="text-white/70 text-sm mt-0.5">@{user.nickname}</div>
          )}
          {contactInfo && (
            <div className="text-white/60 text-xs mt-1">{contactInfo}</div>
          )}
        </div>

        {/* Menu items */}
        <div className="flex-1 py-2">
          {/* Dark mode toggle */}
          <button
            onClick={toggleTheme}
            className="w-full flex items-center gap-4 px-5 py-3 text-left text-gray-700 dark:text-gray-200 hover:bg-gray-50 dark:hover:bg-white/5 transition-colors"
          >
            {isDark ? <Sun size={20} className="text-gray-500 dark:text-gray-400" /> : <Moon size={20} className="text-gray-500" />}
            <span className="text-sm font-medium">
              {isDark ? 'Light Mode' : 'Dark Mode'}
            </span>
            {/* Toggle switch visual */}
            <div className="ml-auto">
              <div className={`w-10 h-5.5 rounded-full p-0.5 transition-colors ${isDark ? 'bg-telegram' : 'bg-gray-300'}`}>
                <div className={`w-4.5 h-4.5 rounded-full bg-white shadow transition-transform ${isDark ? 'translate-x-[18px]' : 'translate-x-0'}`} />
              </div>
            </div>
          </button>
        </div>

        {/* Logout button */}
        <div className="border-t border-gray-200 dark:border-white/10 p-3">
          <button
            onClick={handleLogout}
            className="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-red-500 hover:bg-red-50 dark:hover:bg-red-500/10 transition-colors"
          >
            <LogOut size={20} />
            <span className="text-sm font-medium">Log Out</span>
          </button>
        </div>
      </div>
    </>
  );
}
