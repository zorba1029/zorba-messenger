import { useState, useEffect, useCallback } from 'react';
import { Phone, KeyRound, LogIn, UserCircle, Mail, Lock, Eye, EyeOff, AtSign, Check, X, MessageCircle } from 'lucide-react';
import * as api from '../lib/api.js';
import { useAuthStore } from '../stores/authStore.js';
import { useWsStore } from '../stores/wsStore.js';

export default function LoginScreen() {
  const needsRegistration = useAuthStore(state => state.needsRegistration);
  // Steps: 'phone' | 'otp' | 'password-login' | 'complete-registration'
  const [step, setStep] = useState(needsRegistration ? 'complete-registration' : 'phone');
  const [mode, setMode] = useState('signin'); // 'signin' or 'register'
  const [loginMode, setLoginMode] = useState('phone'); // 'phone' or 'password'

  // Phone/OTP fields
  const [phoneNumber, setPhoneNumber] = useState('');
  const [otpCode, setOtpCode] = useState('');

  // Password login fields
  const [identifier, setIdentifier] = useState('');
  const [loginPassword, setLoginPassword] = useState('');
  const [showLoginPw, setShowLoginPw] = useState(false);

  // Complete registration fields
  const [nickname, setNickname] = useState('');
  const [nicknameStatus, setNicknameStatus] = useState(null); // null | 'checking' | 'available' | 'taken' | 'invalid'
  const [regPassword, setRegPassword] = useState('');
  const [regPasswordConfirm, setRegPasswordConfirm] = useState('');
  const [showRegPw, setShowRegPw] = useState(false);
  const [email, setEmail] = useState('');
  const [displayName, setDisplayName] = useState('');

  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const storeTokens = useAuthStore(state => state.storeTokens);
  const finishLogin = useAuthStore(state => state.finishLogin);
  const setUser = useAuthStore(state => state.setUser);
  const connect = useWsStore(state => state.connect);

  // Debounced nickname availability check
  useEffect(() => {
    if (!nickname || nickname.length < 3) {
      setNicknameStatus(null);
      return;
    }
    // Validate format locally first
    if (!/^[a-z0-9_]+$/.test(nickname) || nickname.startsWith('_') || nickname.endsWith('_')) {
      setNicknameStatus('invalid');
      return;
    }
    setNicknameStatus('checking');
    const timer = setTimeout(async () => {
      try {
        const res = await api.checkNickname(nickname);
        setNicknameStatus(res.available ? 'available' : 'taken');
      } catch {
        setNicknameStatus(null);
      }
    }, 500);
    return () => clearTimeout(timer);
  }, [nickname]);

  const doFinishLogin = useCallback(async (accessToken, userId) => {
    const profile = await api.getProfile();
    setUser(profile);
    finishLogin();
    connect(accessToken, userId);
  }, [setUser, finishLogin, connect]);

  // --- Phone + OTP flow ---
  const handleRequestOtp = async (e) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      await api.register(phoneNumber);
      setStep('otp');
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

      if (result.registration_complete) {
        await doFinishLogin(result.access_token, result.user_id);
      } else {
        setStep('complete-registration');
      }
    } catch (err) {
      setError(err.message || 'Verification failed');
    } finally {
      setSubmitting(false);
    }
  };

  // --- Password login flow ---
  const handlePasswordLogin = async (e) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      const result = await api.login(identifier, loginPassword, 'Web Browser', 'web');
      storeTokens(result.access_token, result.refresh_token, result.user_id);
      await doFinishLogin(result.access_token, result.user_id);
    } catch (err) {
      setError(err.message || 'Login failed');
    } finally {
      setSubmitting(false);
    }
  };

  // --- Complete registration flow ---
  const handleCompleteRegistration = async (e) => {
    e.preventDefault();
    setError('');

    if (regPassword !== regPasswordConfirm) {
      setError('Passwords do not match');
      return;
    }
    if (regPassword.length < 8) {
      setError('Password must be at least 8 characters');
      return;
    }
    if (nicknameStatus !== 'available') {
      setError('Please choose an available nickname');
      return;
    }

    setSubmitting(true);
    try {
      await api.completeRegistration(
        nickname,
        regPassword,
        email || undefined,
        displayName || undefined,
      );
      const token = api.getAccessToken();
      const userId = useAuthStore.getState().user?.id;
      await doFinishLogin(token, userId);
    } catch (err) {
      setError(err.message || 'Registration failed');
    } finally {
      setSubmitting(false);
    }
  };

  const switchMode = () => {
    setMode(mode === 'signin' ? 'register' : 'signin');
    setError('');
  };

  const switchLoginMode = () => {
    setLoginMode(loginMode === 'phone' ? 'password' : 'phone');
    setStep(loginMode === 'phone' ? 'password-login' : 'phone');
    setError('');
  };

  const nicknameIndicator = () => {
    if (!nickname || nickname.length < 3) return null;
    switch (nicknameStatus) {
      case 'checking':
        return <span className="text-gray-400 text-xs">Checking...</span>;
      case 'available':
        return <span className="text-green-500 text-xs flex items-center gap-0.5"><Check size={12} /> Available</span>;
      case 'taken':
        return <span className="text-red-500 text-xs flex items-center gap-0.5"><X size={12} /> Taken</span>;
      case 'invalid':
        return <span className="text-red-500 text-xs">Lowercase letters, digits, underscores only</span>;
      default:
        return null;
    }
  };

  return (
    <div className="flex items-center justify-center h-screen bg-gray-100">
      <div className="bg-white rounded-lg shadow-sm p-8 w-full max-w-sm">
        <div className="flex items-center justify-center gap-2 mb-1">
          <MessageCircle size={28} className="text-blue-500" />
          <h1 className="text-2xl font-bold text-blue-500">Zorba Messenger</h1>
        </div>

        {(step === 'phone' || step === 'password-login') && (
          <p className="text-center text-sm text-gray-400 mb-4">Fast, secure messaging</p>
        )}

        {error && (
          <div className="bg-red-50 text-red-600 text-sm rounded-lg p-3 mb-4">{error}</div>
        )}

        {/* Phone input step */}
        {step === 'phone' && (
          <form onSubmit={handleRequestOtp} className="mt-2">
            <label className="block text-sm font-medium text-gray-700 mb-1">Phone Number</label>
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
            <p className="text-xs text-center text-gray-400 mt-3">Dev mode — OTP is always 123456</p>

            <button
              type="button"
              onClick={switchLoginMode}
              className="w-full mt-3 text-sm text-blue-500 hover:text-blue-600 font-medium transition-colors"
            >
              Sign in with email or nickname
            </button>

            <div className="mt-3 pt-3 border-t border-gray-100 flex items-center justify-center gap-1.5">
              <span className="text-sm text-gray-500">
                {mode === 'signin' ? "Don't have an account?" : 'Already have an account?'}{' '}
                <button type="button" onClick={switchMode} className="text-blue-500 hover:text-blue-600 font-medium">
                  {mode === 'signin' ? 'Register' : 'Sign In'}
                </button>
              </span>
            </div>
          </form>
        )}

        {/* OTP verification step */}
        {step === 'otp' && (
          <form onSubmit={handleVerify} className="mt-4">
            <label className="block text-sm font-medium text-gray-700 mb-1">Verification Code</label>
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
              onClick={() => { setStep('phone'); setError(''); }}
              className="w-full mt-2 text-sm text-gray-500 hover:text-gray-700 transition-colors"
            >
              Back
            </button>
          </form>
        )}

        {/* Password login step */}
        {step === 'password-login' && (
          <form onSubmit={handlePasswordLogin} className="mt-2">
            <label className="block text-sm font-medium text-gray-700 mb-1">Email or Nickname</label>
            <div className="flex items-center gap-2 mb-3">
              <AtSign size={18} className="text-gray-400" />
              <input
                type="text"
                value={identifier}
                onChange={(e) => setIdentifier(e.target.value)}
                placeholder="nickname or email@example.com"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                autoFocus
              />
            </div>
            <label className="block text-sm font-medium text-gray-700 mb-1">Password</label>
            <div className="flex items-center gap-2 mb-4">
              <Lock size={18} className="text-gray-400" />
              <div className="flex-1 relative">
                <input
                  type={showLoginPw ? 'text' : 'password'}
                  value={loginPassword}
                  onChange={(e) => setLoginPassword(e.target.value)}
                  placeholder="Password"
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 pr-9 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                  required
                />
                <button
                  type="button"
                  onClick={() => setShowLoginPw(!showLoginPw)}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600"
                >
                  {showLoginPw ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>
            <button
              type="submit"
              disabled={submitting}
              className="w-full bg-blue-500 text-white rounded-lg py-2.5 text-sm font-medium hover:bg-blue-600 transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              <LogIn size={16} />
              {submitting ? 'Signing in...' : 'Sign In'}
            </button>

            <button
              type="button"
              onClick={switchLoginMode}
              className="w-full mt-3 text-sm text-blue-500 hover:text-blue-600 font-medium transition-colors"
            >
              Sign in with phone number
            </button>

            <div className="mt-3 pt-3 border-t border-gray-100 flex items-center justify-center gap-1.5">
              <span className="text-sm text-gray-500">
                {"Don't have an account? "}
                <button
                  type="button"
                  onClick={() => { setMode('register'); setLoginMode('phone'); setStep('phone'); setError(''); }}
                  className="text-blue-500 hover:text-blue-600 font-medium"
                >
                  Register
                </button>
              </span>
            </div>
          </form>
        )}

        {/* Complete registration step */}
        {step === 'complete-registration' && (
          <form onSubmit={handleCompleteRegistration} className="mt-4">
            <p className="text-sm text-gray-500 text-center mb-4">
              Complete your account setup
            </p>

            {/* Nickname */}
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Nickname <span className="text-red-400">*</span>
            </label>
            <div className="flex items-center gap-2 mb-0.5">
              <AtSign size={18} className="text-gray-400" />
              <input
                type="text"
                value={nickname}
                onChange={(e) => setNickname(e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, ''))}
                placeholder="e.g. alice_42"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                autoFocus
                maxLength={30}
              />
            </div>
            <div className="h-4 mb-2 ml-7">{nicknameIndicator()}</div>

            {/* Password */}
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Password <span className="text-red-400">*</span>
            </label>
            <div className="flex items-center gap-2 mb-3">
              <Lock size={18} className="text-gray-400" />
              <div className="flex-1 relative">
                <input
                  type={showRegPw ? 'text' : 'password'}
                  value={regPassword}
                  onChange={(e) => setRegPassword(e.target.value)}
                  placeholder="At least 8 characters"
                  className="w-full border border-gray-300 rounded-lg px-3 py-2 pr-9 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                  required
                  minLength={8}
                />
                <button
                  type="button"
                  onClick={() => setShowRegPw(!showRegPw)}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600"
                >
                  {showRegPw ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            {/* Confirm password */}
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Confirm Password <span className="text-red-400">*</span>
            </label>
            <div className="flex items-center gap-2 mb-3">
              <Lock size={18} className="text-gray-400" />
              <input
                type={showRegPw ? 'text' : 'password'}
                value={regPasswordConfirm}
                onChange={(e) => setRegPasswordConfirm(e.target.value)}
                placeholder="Repeat password"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
                required
                minLength={8}
              />
            </div>

            {/* Email (optional) */}
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Email <span className="text-gray-400 text-xs font-normal">(optional, for login)</span>
            </label>
            <div className="flex items-center gap-2 mb-3">
              <Mail size={18} className="text-gray-400" />
              <input
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="you@example.com"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
            </div>

            {/* Display name (optional) */}
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Display Name <span className="text-gray-400 text-xs font-normal">(optional)</span>
            </label>
            <div className="flex items-center gap-2 mb-4">
              <UserCircle size={18} className="text-gray-400" />
              <input
                type="text"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="Defaults to your nickname"
                className="flex-1 border border-gray-300 rounded-lg px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
            </div>

            <button
              type="submit"
              disabled={submitting || nicknameStatus !== 'available' || regPassword.length < 8 || regPassword !== regPasswordConfirm}
              className="w-full bg-blue-500 text-white rounded-lg py-2.5 text-sm font-medium hover:bg-blue-600 transition-colors disabled:opacity-50"
            >
              {submitting ? 'Setting up...' : 'Start Chatting'}
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
