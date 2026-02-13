import { useEffect, useState } from 'react';
import { useAuthStore } from './stores/authStore.js';
import LoginScreen from './components/LoginScreen.jsx';
import MainLayout from './components/MainLayout.jsx';

export default function App() {
  const isAuthenticated = useAuthStore(state => state.isAuthenticated);
  const loadFromStorage = useAuthStore(state => state.loadFromStorage);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    loadFromStorage().finally(() => setLoading(false));
  }, [loadFromStorage]);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-screen">
        <div className="text-gray-500 text-lg">Loading...</div>
      </div>
    );
  }

  return isAuthenticated ? <MainLayout /> : <LoginScreen />;
}
