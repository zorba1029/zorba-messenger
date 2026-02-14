import { useState, useEffect, useCallback, useRef } from 'react';
import { Phone, LogIn, Mail, Lock, Eye, EyeOff, AtSign, Check, X, MessageCircle, ArrowLeft, UserCircle } from 'lucide-react';
import * as api from '../lib/api';
import { useAuthStore } from '../stores/authStore';
import { useWsStore } from '../stores/wsStore';
import type { NicknameStatus } from '../types/api';

function OtpInput({ value, onChange, onComplete }: {
  value: string;
  onChange: (v: string) => void;
  onComplete: () => void;
}) {
  const inputRefs = useRef<(HTMLInputElement | null)[]>([]);
  const digits = value.padEnd(6, ' ').split('').slice(0, 6);

  const handleKeyDown = (idx: number, e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Backspace') {
      e.preventDefault();
      const arr = [...digits];
      if (arr[idx] && arr[idx] !== ' ') {
        arr[idx] = '';
        onChange(arr.join('').trimEnd());
      } else if (idx > 0) {
        arr[idx - 1] = '';
        onChange(arr.join('').trimEnd());
        inputRefs.current[idx - 1]?.focus();
      }
    } else if (e.key === 'ArrowLeft' && idx > 0) {
      inputRefs.current[idx - 1]?.focus();
    } else if (e.key === 'ArrowRight' && idx < 5) {
      inputRefs.current[idx + 1]?.focus();
    }
  };

  const handleInput = (idx: number, e: React.ChangeEvent<HTMLInputElement>) => {
    const char = e.target.value.replace(/\D/g, '').slice(-1);
    if (!char) return;
    const arr = [...digits.map(d => d.trim() ? d : '')];
    arr[idx] = char;
    const newVal = arr.join('');
    onChange(newVal);

    if (idx < 5) {
      inputRefs.current[idx + 1]?.focus();
    }
    if (newVal.replace(/ /g, '').length === 6) {
      // All digits filled — auto-submit
      setTimeout(() => onComplete(), 50);
    }
  };

  const handlePaste = (e: React.ClipboardEvent) => {
    e.preventDefault();
    const pasted = e.clipboardData.getData('text').replace(/\D/g, '').slice(0, 6);
    if (pasted.length > 0) {
      onChange(pasted);
      const focusIdx = Math.min(pasted.length, 5);
      inputRefs.current[focusIdx]?.focus();
      if (pasted.length === 6) {
        setTimeout(() => onComplete(), 50);
      }
    }
  };

  return (
    <div className="flex gap-2 justify-center" onPaste={handlePaste}>
      {digits.map((d, i) => (
        <input
          key={i}
          ref={el => { inputRefs.current[i] = el; }}
          type="text"
          inputMode="numeric"
          maxLength={1}
          value={d.trim()}
          onChange={e => handleInput(i, e)}
          onKeyDown={e => handleKeyDown(i, e)}
          className="w-12 h-14 text-center text-xl font-semibold border-2 border-gray-200 dark:border-white/20 rounded-xl bg-white dark:bg-white/5 text-gray-900 dark:text-white outline-none focus:border-telegram focus:ring-2 focus:ring-telegram/20 transition-all"
          autoFocus={i === 0}
        />
      ))}
    </div>
  );
}

export default function LoginScreen() {
  const needsRegistration = useAuthStore(state => state.needsRegistration);
  const [step, setStep] = useState<'phone' | 'otp' | 'password-login' | 'complete-registration'>(
    needsRegistration ? 'complete-registration' : 'phone'
  );
  const [mode, setMode] = useState<'signin' | 'register'>('signin');
  const [loginMode, setLoginMode] = useState<'phone' | 'password'>('phone');

  // Phone/OTP fields
  const [phoneNumber, setPhoneNumber] = useState('');
  const [otpCode, setOtpCode] = useState('');

  // Password login fields
  const [identifier, setIdentifier] = useState('');
  const [loginPassword, setLoginPassword] = useState('');
  const [showLoginPw, setShowLoginPw] = useState(false);

  // Complete registration fields
  const [nickname, setNickname] = useState('');
  const [nicknameStatus, setNicknameStatus] = useState<NicknameStatus>(null);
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

  const doFinishLogin = useCallback(async (accessToken: string, userId: string) => {
    const profile = await api.getProfile();
    setUser(profile);
    finishLogin();
    connect(accessToken, userId);
  }, [setUser, finishLogin, connect]);

  // --- Phone + OTP flow ---
  const handleRequestOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      await api.register(phoneNumber);
      setStep('otp');
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Failed to send OTP');
    } finally {
      setSubmitting(false);
    }
  };

  const handleVerify = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    if (otpCode.length < 6) return;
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
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Verification failed');
    } finally {
      setSubmitting(false);
    }
  };

  // --- Password login flow ---
  const handlePasswordLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setSubmitting(true);
    try {
      const result = await api.login(identifier, loginPassword, 'Web Browser', 'web');
      storeTokens(result.access_token, result.refresh_token, result.user_id);
      await doFinishLogin(result.access_token, result.user_id);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Login failed');
    } finally {
      setSubmitting(false);
    }
  };

  // --- Complete registration flow ---
  const handleCompleteRegistration = async (e: React.FormEvent) => {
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
      const token = api.getAccessToken() ?? '';
      const userId = useAuthStore.getState().user?.id ?? '';
      await doFinishLogin(token, userId);
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Registration failed');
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
        return <span className="text-gray-400 dark:text-gray-500 text-xs">Checking...</span>;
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

  const inputClass = "w-full bg-white dark:bg-white/5 border-2 border-gray-200 dark:border-white/20 rounded-xl px-4 py-3 text-sm text-gray-900 dark:text-white outline-none focus:border-telegram focus:ring-2 focus:ring-telegram/20 transition-all placeholder:text-gray-400 dark:placeholder:text-gray-500";

  return (
    <div className="flex items-center justify-center min-h-screen bg-gradient-to-b from-[#0088CC] to-[#005b8a] dark:from-[#0e1621] dark:to-[#17212B] p-4">
      <div className="bg-white dark:bg-dark-bg rounded-2xl shadow-2xl p-8 w-full max-w-sm">
        {/* Logo / Header */}
        <div className="flex flex-col items-center mb-6">
          <div className="w-16 h-16 rounded-full bg-telegram/10 flex items-center justify-center mb-3">
            <MessageCircle size={32} className="text-telegram" />
          </div>
          <h1 className="text-xl font-bold text-gray-900 dark:text-white">Zorba Messenger</h1>
          {(step === 'phone' || step === 'password-login') && (
            <p className="text-sm text-gray-400 dark:text-gray-500 mt-1">Fast, secure messaging</p>
          )}
          {step === 'otp' && (
            <p className="text-sm text-gray-400 dark:text-gray-500 mt-1">Enter the code we sent to {phoneNumber}</p>
          )}
          {step === 'complete-registration' && (
            <p className="text-sm text-gray-400 dark:text-gray-500 mt-1">Complete your account setup</p>
          )}
        </div>

        {/* Error */}
        {error && (
          <div className="bg-red-50 dark:bg-red-500/10 text-red-600 dark:text-red-400 text-sm rounded-xl p-3 mb-4">
            {error}
          </div>
        )}

        {/* Phone input step */}
        {step === 'phone' && (
          <form onSubmit={handleRequestOtp}>
            <div className="relative mb-4">
              <Phone size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type="tel"
                value={phoneNumber}
                onChange={e => setPhoneNumber(e.target.value)}
                placeholder="+1 234 567 890"
                className={`${inputClass} pl-11`}
                required
                autoFocus
              />
            </div>

            <button
              type="submit"
              disabled={submitting}
              className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-3 text-sm font-semibold transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              <LogIn size={16} />
              {submitting ? 'Sending...' : mode === 'signin' ? 'Sign In' : 'Create Account'}
            </button>

            <p className="text-xs text-center text-gray-400 dark:text-gray-500 mt-3">Dev mode — OTP is always 123456</p>

            <button
              type="button"
              onClick={switchLoginMode}
              className="w-full mt-3 text-sm text-telegram hover:text-telegram-dark font-medium transition-colors"
            >
              Sign in with email or nickname
            </button>

            <div className="mt-3 pt-3 border-t border-gray-100 dark:border-white/10 text-center">
              <span className="text-sm text-gray-500 dark:text-gray-400">
                {mode === 'signin' ? "Don't have an account? " : 'Already have an account? '}
                <button type="button" onClick={switchMode} className="text-telegram hover:text-telegram-dark font-medium">
                  {mode === 'signin' ? 'Register' : 'Sign In'}
                </button>
              </span>
            </div>
          </form>
        )}

        {/* OTP verification step */}
        {step === 'otp' && (
          <form onSubmit={handleVerify}>
            <div className="mb-5">
              <OtpInput
                value={otpCode}
                onChange={setOtpCode}
                onComplete={() => handleVerify()}
              />
            </div>
            <p className="text-xs text-gray-400 dark:text-gray-500 text-center mb-4">Dev OTP: 123456</p>
            <button
              type="submit"
              disabled={submitting || otpCode.length < 6}
              className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-3 text-sm font-semibold transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              {submitting ? 'Verifying...' : 'Verify'}
            </button>
            <button
              type="button"
              onClick={() => { setStep('phone'); setOtpCode(''); setError(''); }}
              className="w-full mt-3 text-sm text-gray-500 dark:text-gray-400 hover:text-gray-700 dark:hover:text-gray-300 transition-colors flex items-center justify-center gap-1"
            >
              <ArrowLeft size={14} /> Back
            </button>
          </form>
        )}

        {/* Password login step */}
        {step === 'password-login' && (
          <form onSubmit={handlePasswordLogin}>
            <div className="relative mb-3">
              <AtSign size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type="text"
                value={identifier}
                onChange={e => setIdentifier(e.target.value)}
                placeholder="Nickname or email"
                className={`${inputClass} pl-11`}
                required
                autoFocus
              />
            </div>

            <div className="relative mb-4">
              <Lock size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type={showLoginPw ? 'text' : 'password'}
                value={loginPassword}
                onChange={e => setLoginPassword(e.target.value)}
                placeholder="Password"
                className={`${inputClass} pl-11 pr-11`}
                required
              />
              <button
                type="button"
                onClick={() => setShowLoginPw(!showLoginPw)}
                className="absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"
              >
                {showLoginPw ? <EyeOff size={16} /> : <Eye size={16} />}
              </button>
            </div>

            <button
              type="submit"
              disabled={submitting}
              className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-3 text-sm font-semibold transition-colors disabled:opacity-50 flex items-center justify-center gap-2"
            >
              <LogIn size={16} />
              {submitting ? 'Signing in...' : 'Sign In'}
            </button>

            <button
              type="button"
              onClick={switchLoginMode}
              className="w-full mt-3 text-sm text-telegram hover:text-telegram-dark font-medium transition-colors"
            >
              Sign in with phone number
            </button>

            <div className="mt-3 pt-3 border-t border-gray-100 dark:border-white/10 text-center">
              <span className="text-sm text-gray-500 dark:text-gray-400">
                {"Don't have an account? "}
                <button
                  type="button"
                  onClick={() => { setMode('register'); setLoginMode('phone'); setStep('phone'); setError(''); }}
                  className="text-telegram hover:text-telegram-dark font-medium"
                >
                  Register
                </button>
              </span>
            </div>
          </form>
        )}

        {/* Complete registration step */}
        {step === 'complete-registration' && (
          <form onSubmit={handleCompleteRegistration}>
            {/* Nickname */}
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
              Nickname <span className="text-red-400">*</span>
            </label>
            <div className="relative mb-1">
              <AtSign size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type="text"
                value={nickname}
                onChange={e => setNickname(e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, ''))}
                placeholder="e.g. alice_42"
                className={`${inputClass} pl-11`}
                required
                autoFocus
                maxLength={30}
              />
            </div>
            <div className="h-4 mb-2 ml-1">{nicknameIndicator()}</div>

            {/* Password */}
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
              Password <span className="text-red-400">*</span>
            </label>
            <div className="relative mb-3">
              <Lock size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type={showRegPw ? 'text' : 'password'}
                value={regPassword}
                onChange={e => setRegPassword(e.target.value)}
                placeholder="At least 8 characters"
                className={`${inputClass} pl-11 pr-11`}
                required
                minLength={8}
              />
              <button
                type="button"
                onClick={() => setShowRegPw(!showRegPw)}
                className="absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 p-1"
              >
                {showRegPw ? <EyeOff size={16} /> : <Eye size={16} />}
              </button>
            </div>

            {/* Confirm password */}
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
              Confirm Password <span className="text-red-400">*</span>
            </label>
            <div className="relative mb-3">
              <Lock size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type={showRegPw ? 'text' : 'password'}
                value={regPasswordConfirm}
                onChange={e => setRegPasswordConfirm(e.target.value)}
                placeholder="Repeat password"
                className={`${inputClass} pl-11`}
                required
                minLength={8}
              />
            </div>

            {/* Email (optional) */}
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
              Email <span className="font-normal normal-case text-gray-400">(optional, for login)</span>
            </label>
            <div className="relative mb-3">
              <Mail size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type="email"
                value={email}
                onChange={e => setEmail(e.target.value)}
                placeholder="you@example.com"
                className={`${inputClass} pl-11`}
              />
            </div>

            {/* Display name (optional) */}
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wide mb-1.5">
              Display Name <span className="font-normal normal-case text-gray-400">(optional)</span>
            </label>
            <div className="relative mb-5">
              <UserCircle size={18} className="absolute left-4 top-1/2 -translate-y-1/2 text-gray-400" />
              <input
                type="text"
                value={displayName}
                onChange={e => setDisplayName(e.target.value)}
                placeholder="Defaults to your nickname"
                className={`${inputClass} pl-11`}
              />
            </div>

            <button
              type="submit"
              disabled={submitting || nicknameStatus !== 'available' || regPassword.length < 8 || regPassword !== regPasswordConfirm}
              className="w-full bg-telegram hover:bg-telegram-dark text-white rounded-xl py-3 text-sm font-semibold transition-colors disabled:opacity-50"
            >
              {submitting ? 'Setting up...' : 'Start Chatting'}
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
