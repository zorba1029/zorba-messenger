import { useState } from 'react';
import { Phone, KeyRound, LogIn, UserCircle, UserPlus, MessageCircle } from 'lucide-react';
import * as api from '../lib/api.js';
import { useAuthStore } from '../stores/authStore.js';
import { useWsStore } from '../stores/wsStore.js';

export default function LoginScreen() {
  const [step, setStep] = useState(1); // 1=phone, 2=OTP, 3=nickname
  const [mode, setMode] = useState('signin'); // 'register' or 'signin'
  const [phoneNumber, setPhoneNumber] = useState('');
  const [otpCode, setOtpCode] = useState('');
  const [nickname, setNickname] = useState('');
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const storeTokens = useAuthStore(state => state.storeTokens);
  const finishLogin = useAuthStore(state => state.finishLogin);
  const setUser = useAuthStore(state => state.setUser);
  const connect = useWsStore(state => state.connect);

  const handleRequestOtp = async (e) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      await api.register(phoneNumber);
      setStep(2);
    } catch (err) {
      setError(err.message || 'Failed to send OTP');
    } finally {
      setSubmitting(false);
    }
  };

  const handleVerify = async (e) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      const result = await api.verify(phoneNumber, otpCode, 'Web Browser', 'web');
      storeTokens(result.access_token, result.refresh_token, result.user_id);

      const profile = await api.getProfile();
      setUser(profile);

      if (profile.display_name) {
        finishLogin();
        connect(result.access_token, result.user_id);
      } else {
        setStep(3);
      }
    } catch (err) {
      setError(err.message || 'Verification failed');
    } finally {
      setSubmitting(false);
    }
  };

  const handleSetNickname = async (e) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      const profile = await api.updateProfile({ display_name: nickname.trim() });
      setUser(profile);
      finishLogin();
      const token = api.getAccessToken();
      const userId = useAuthStore.getState().user?.id;
      connect(token, userId);
    } catch (err) {
      setError(err.message || 'Failed to set nickname');
    } finally {
      setSubmitting(false);
    }
  };

  const switchMode = () => {
    setMode(mode === 'signin' ? 'register' : 'signin');
    setError('');
  };

  return (
    <div className="flex items-center justify-center h-screen bg-gray-100">
      <div className="bg-white rounded-lg shadow-sm p-8 w-full max-w-sm">
        <div className="flex items-center justify-center gap-2 mb-1">
          <MessageCircle size={28} className="text-blue-500" />
          <h1 className="text-2xl font-bold text-blue-500">
            Zorba Messenger
          </h1>
        </div>

        {step === 1 && (
          <p className="text-center text-sm text-gray-400 mb-4">
            Fast, secure messaging
          </p>
        )}

        {error && (
          <div className="bg-red-50 text-red-600 text-sm rounded-lg p-3 mb-4">
            {error}
          </div>
        )}

        {step === 1 && (
          <form onSubmit={handleRequestOtp} className="mt-2">
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Phone Number
            </label>
            <div className="flex items-center gap-2 mb-4">
              <Phone size={18} className="text-gray-400" />
              <input
                type="tel"
                value={phoneNumber}
                onChange={(e) => setPhoneNumber(e.target.value)}
                placeholder="+1234567890"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                autoFocus
              />
            </div>
            <button
              type="submit"
              disabled={submitting}
              className="w-full bg-blue-500 text-white rounded-lg py-2.5 text-sm font-medium hover:bg-blue-600 transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              <LogIn size={16} />
              {submitting ? 'Sending...' : mode === 'signin' ? 'Sign In' : 'Create Account'}
            </button>
            <p className="text-xs text-center text-gray-400 mt-3">
              Dev mode — OTP is always 123456
            </p>
            <div className="mt-4 pt-4 border-t border-gray-100 flex items-center justify-center gap-1.5">
              <UserPlus size={14} className="text-gray-400" />
              <span className="text-sm text-gray-500">
                {mode === 'signin' ? "Don't have an account?" : 'Already have an account?'}{' '}
                <button
                  type="button"
                  onClick={switchMode}
                  className="text-blue-500 hover:text-blue-600 font-medium"
                >
                  {mode === 'signin' ? 'Register' : 'Sign In'}
                </button>
              </span>
            </div>
          </form>
        )}

        {step === 2 && (
          <form onSubmit={handleVerify} className="mt-4">
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Verification Code
            </label>
            <div className="flex items-center gap-2 mb-1">
              <KeyRound size={18} className="text-gray-400" />
              <input
                type="text"
                value={otpCode}
                onChange={(e) => setOtpCode(e.target.value)}
                placeholder="123456"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                autoFocus
              />
            </div>
            <p className="text-xs text-gray-400 mb-4">Dev OTP: 123456</p>
            <button
              type="submit"
              disabled={submitting}
              className="w-full bg-blue-500 text-white rounded-lg py-2 text-sm font-medium hover:bg-blue-600 transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              <LogIn size={16} />
              {submitting ? 'Verifying...' : 'Verify'}
            </button>
            <button
              type="button"
              onClick={() => { setStep(1); setError(''); }}
              className="w-full mt-2 text-sm text-gray-500 hover:text-gray-700 transition-colors"
            >
              Back
            </button>
          </form>
        )}

        {step === 3 && (
          <form onSubmit={handleSetNickname} className="mt-4">
            <p className="text-sm text-gray-500 text-center mb-4">
              What should others call you?
            </p>
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Nickname
            </label>
            <div className="flex items-center gap-2 mb-4">
              <UserCircle size={18} className="text-gray-400" />
              <input
                type="text"
                value={nickname}
                onChange={(e) => setNickname(e.target.value)}
                placeholder="e.g. Alice, Bob"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                autoFocus
              />
            </div>
            <button
              type="submit"
              disabled={submitting || !nickname.trim()}
              className="w-full bg-blue-500 text-white rounded-lg py-2 text-sm font-medium hover:bg-blue-600 transition-colors disabled:opacity-50"
            >
              {submitting ? 'Saving...' : 'Start Chatting'}
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
