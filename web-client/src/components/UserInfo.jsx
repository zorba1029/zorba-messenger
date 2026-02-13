import { useCallback } from 'react';
import { User, Copy, LogOut, Wifi, WifiOff } from 'lucide-react';
import { useAuthStore } from '../stores/authStore.js';
import { useWsStore } from '../stores/wsStore.js';

export default function UserInfo() {
  const user = useAuthStore(state => state.user);
  const userId = useAuthStore(state => state.user?.id);
  const logout = useAuthStore(state => state.logout);
  const isConnected = useWsStore(state => state.isConnected);
  const disconnect = useWsStore(state => state.disconnect);

  const displayName = user?.display_name || user?.phone_number || 'User';
  const nickname = user?.nickname;
  const maskedIdentity = user?.phone_masked || user?.email_masked;
  const shortId = userId ? userId.slice(0, 16) : '';

  const handleCopyId = useCallback(() => {
    if (userId) {
      navigator.clipboard.writeText(userId);
    }
  }, [userId]);

  const handleLogout = useCallback(() => {
    disconnect();
    logout();
  }, [disconnect, logout]);

  return (
    <div className="flex items-center justify-between px-4 py-2 bg-white border-b border-gray-200">
      <div className="flex items-center gap-3">
        <div className="w-8 h-8 rounded-full bg-blue-100 flex items-center justify-center">
          <User size={16} className="text-blue-500" />
        </div>
        <div>
          <span className="text-sm font-medium text-gray-900">{displayName}</span>
          <div className="flex items-center gap-1 text-xs text-gray-500">
            {nickname && <span>@{nickname}</span>}
            {nickname && maskedIdentity && <span className="text-gray-300">|</span>}
            {maskedIdentity && <span className="text-gray-400">{maskedIdentity}</span>}
            {(nickname || maskedIdentity) && <span className="text-gray-300">|</span>}
            <span className="text-gray-400">{shortId}...</span>
            <button
              onClick={handleCopyId}
              className="text-gray-400 hover:text-gray-600 transition-colors"
              title="Copy user ID"
            >
              <Copy size={12} />
            </button>
          </div>
        </div>
      </div>

      <div className="flex items-center gap-3">
        <div className="flex items-center gap-1">
          {isConnected ? (
            <>
              <span className="w-2 h-2 rounded-full bg-green-500" />
              <Wifi size={14} className="text-green-500" />
            </>
          ) : (
            <>
              <span className="w-2 h-2 rounded-full bg-red-500" />
              <WifiOff size={14} className="text-red-500" />
            </>
          )}
        </div>
        <button
          onClick={handleLogout}
          className="flex items-center gap-1 text-sm text-gray-500 hover:text-red-500 transition-colors"
        >
          <LogOut size={16} />
        </button>
      </div>
    </div>
  );
}
