import { useEffect, useState } from 'react';
import { useAuthStore } from './stores/authStore';
import { useThemeStore } from './stores/themeStore';
import LoginScreen from './components/LoginScreen';
import MainLayout from './components/MainLayout';

export default function App() {
  const isAuthenticated = useAuthStore(state => state.isAuthenticated);
  const loadFromStorage = useAuthStore(state => state.loadFromStorage);
  const initTheme = useThemeStore(state => state.init);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    initTheme();
  }, [initTheme]);

  useEffect(() => {
    loadFromStorage().finally(() => setLoading(false));
  }, [loadFromStorage]);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-screen bg-white dark:bg-dark-bg">
        <div className="text-gray-400 dark:text-gray-500 text-lg">Loading...</div>
      </div>
    );
  }

  return isAuthenticated ? <MainLayout /> : <LoginScreen />;
}
