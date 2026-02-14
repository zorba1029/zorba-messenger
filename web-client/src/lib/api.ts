import type {
  UserProfile,
  PublicUserProfile,
  VerifyResponse,
  LoginResponse,
  RegisterResponse,
  NicknameCheckResponse,
  ConversationSummary,
  StoreMessage,
  GroupCreateResponse,
  Contact,
  UserSettings,
} from '../types/api';

let tokens: { access: string | null; refresh: string | null } = { access: null, refresh: null };

export function setTokens(access: string, refresh: string): void {
  tokens.access = access;
  tokens.refresh = refresh;
  sessionStorage.setItem('zorba_access_token', access);
  sessionStorage.setItem('zorba_refresh_token', refresh);
}

export function getAccessToken(): string | null {
  return tokens.access;
}

export function loadTokens(): boolean {
  const access = sessionStorage.getItem('zorba_access_token');
  const refresh = sessionStorage.getItem('zorba_refresh_token');
  if (access && refresh) {
    tokens.access = access;
    tokens.refresh = refresh;
    return true;
  }
  return false;
}

export function clearTokens(): void {
  tokens.access = null;
  tokens.refresh = null;
  sessionStorage.removeItem('zorba_access_token');
  sessionStorage.removeItem('zorba_refresh_token');
}

async function apiFetch<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers: Record<string, string> = { ...(options.headers as Record<string, string>) };

  if (tokens.access) {
    headers['Authorization'] = `Bearer ${tokens.access}`;
  }

  if (options.method === 'POST' || options.method === 'PUT') {
    headers['Content-Type'] = headers['Content-Type'] || 'application/json';
  }

  let res = await fetch(path, { ...options, headers });

  // On 401, attempt token refresh and retry once
  if (res.status === 401 && tokens.refresh) {
    const refreshed = await refreshTokens();
    if (refreshed) {
      headers['Authorization'] = `Bearer ${tokens.access}`;
      res = await fetch(path, { ...options, headers });
    }
  }

  if (!res.ok) {
    const body = await res.text().catch(() => '');
    throw new Error(`API ${res.status}: ${body}`);
  }

  const contentType = res.headers.get('content-type');
  if (contentType && contentType.includes('application/json')) {
    return res.json();
  }
  return res.text() as unknown as T;
}

// --- Auth (public, no JWT) ---

export async function register(phoneNumber: string): Promise<RegisterResponse> {
  return apiFetch<RegisterResponse>('/api/v1/auth/register', {
    method: 'POST',
    body: JSON.stringify({ phone_number: phoneNumber }),
  });
}

export async function verify(
  phoneNumber: string,
  otpCode: string,
  deviceName?: string,
  platform?: string,
): Promise<VerifyResponse> {
  return apiFetch<VerifyResponse>('/api/v1/auth/verify', {
    method: 'POST',
    body: JSON.stringify({
      phone_number: phoneNumber,
      otp_code: otpCode,
      device_name: deviceName || 'web-browser',
      platform: platform || 'web',
    }),
  });
}

export async function refreshTokens(): Promise<boolean> {
  try {
    const res = await fetch('/api/v1/auth/refresh', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refresh_token: tokens.refresh }),
    });
    if (!res.ok) return false;
    const data = await res.json();
    setTokens(data.access_token, data.refresh_token);
    return true;
  } catch {
    return false;
  }
}

export async function login(
  identifier: string,
  password: string,
  deviceName?: string,
  platform?: string,
): Promise<LoginResponse> {
  return apiFetch<LoginResponse>('/api/v1/auth/login', {
    method: 'POST',
    body: JSON.stringify({
      identifier,
      password,
      device_name: deviceName || 'web-browser',
      platform: platform || 'web',
    }),
  });
}

export async function completeRegistration(
  nickname: string,
  password: string,
  email?: string,
  displayName?: string,
): Promise<UserProfile> {
  return apiFetch<UserProfile>('/api/v1/auth/complete-registration', {
    method: 'POST',
    body: JSON.stringify({
      nickname,
      password,
      ...(email ? { email } : {}),
      ...(displayName ? { display_name: displayName } : {}),
    }),
  });
}

export async function checkNickname(nickname: string): Promise<NicknameCheckResponse> {
  return apiFetch<NicknameCheckResponse>('/api/v1/auth/check-nickname', {
    method: 'POST',
    body: JSON.stringify({ nickname }),
  });
}

// --- User Profile ---

export async function getProfile(): Promise<UserProfile> {
  return apiFetch<UserProfile>('/api/v1/users/me');
}

export async function updateProfile(fields: Partial<UserProfile>): Promise<UserProfile> {
  return apiFetch<UserProfile>('/api/v1/users/me', {
    method: 'PUT',
    body: JSON.stringify(fields),
  });
}

export async function getUserById(userId: string): Promise<PublicUserProfile> {
  return apiFetch<PublicUserProfile>(`/api/v1/users/${userId}`);
}

export async function searchUsers(query: string, limit: number = 10): Promise<PublicUserProfile[]> {
  const params = new URLSearchParams({ q: query, limit: String(limit) });
  return apiFetch<PublicUserProfile[]>(`/api/v1/users/search?${params}`);
}

// --- Conversations ---

export async function listConversations(): Promise<ConversationSummary[]> {
  return apiFetch<ConversationSummary[]>('/api/v1/conversations');
}

export async function createConversation(recipientId: string): Promise<ConversationSummary> {
  return apiFetch<ConversationSummary>('/api/v1/conversations', {
    method: 'POST',
    body: JSON.stringify({ recipient_id: recipientId }),
  });
}

export async function getMessages(
  conversationId: string,
  beforeSeq?: number,
  limit: number = 50,
): Promise<StoreMessage[]> {
  const params = new URLSearchParams();
  if (beforeSeq != null) params.set('before_seq', String(beforeSeq));
  if (limit) params.set('limit', String(limit));
  const qs = params.toString();
  return apiFetch<StoreMessage[]>(`/api/v1/conversations/${conversationId}/messages${qs ? '?' + qs : ''}`);
}

export async function deleteConversation(conversationId: string): Promise<void> {
  return apiFetch<void>(`/api/v1/conversations/${conversationId}`, {
    method: 'DELETE',
  });
}

// --- Conversation Settings ---

export async function markRead(conversationId: string, upToSequence: number): Promise<void> {
  return apiFetch<void>(`/api/v1/conversations/${conversationId}/read`, {
    method: 'POST',
    body: JSON.stringify({ up_to_sequence: upToSequence }),
  });
}

export async function pinConversation(conversationId: string, pinned: boolean): Promise<void> {
  return apiFetch<void>(`/api/v1/conversations/${conversationId}/pin`, {
    method: 'PUT',
    body: JSON.stringify({ pinned }),
  });
}

export async function muteConversation(conversationId: string, mutedUntil: number): Promise<void> {
  return apiFetch<void>(`/api/v1/conversations/${conversationId}/mute`, {
    method: 'PUT',
    body: JSON.stringify({ muted_until: mutedUntil }),
  });
}

export async function archiveConversation(conversationId: string, archived: boolean): Promise<void> {
  return apiFetch<void>(`/api/v1/conversations/${conversationId}/archive`, {
    method: 'PUT',
    body: JSON.stringify({ archived }),
  });
}

// --- Groups ---

export async function createGroup(name: string, description?: string): Promise<GroupCreateResponse> {
  return apiFetch<GroupCreateResponse>('/api/v1/groups', {
    method: 'POST',
    body: JSON.stringify({ name, description }),
  });
}

export async function addGroupMembers(groupId: string, userIds: string[]): Promise<void> {
  return apiFetch<void>(`/api/v1/groups/${groupId}/members`, {
    method: 'POST',
    body: JSON.stringify({ user_ids: userIds }),
  });
}

// --- Contacts ---

export async function getContacts(): Promise<Contact[]> {
  return apiFetch<Contact[]>('/api/v1/contacts');
}

export async function addContact(contactId: string): Promise<void> {
  return apiFetch<void>('/api/v1/contacts', {
    method: 'POST',
    body: JSON.stringify({ contact_id: contactId }),
  });
}

export async function removeContact(contactId: string): Promise<void> {
  return apiFetch<void>(`/api/v1/contacts/${contactId}`, {
    method: 'DELETE',
  });
}

export async function updateContact(contactId: string, displayName: string | null): Promise<void> {
  return apiFetch<void>(`/api/v1/contacts/${contactId}`, {
    method: 'PUT',
    body: JSON.stringify({ display_name: displayName }),
  });
}

export async function blockUser(contactId: string, blocked: boolean): Promise<void> {
  return apiFetch<void>(`/api/v1/contacts/${contactId}/block`, {
    method: 'PUT',
    body: JSON.stringify({ blocked }),
  });
}

// --- User Settings ---

export async function getSettings(): Promise<UserSettings> {
  return apiFetch<UserSettings>('/api/v1/users/me/settings');
}

export async function updateSettings(settings: Partial<UserSettings>): Promise<UserSettings> {
  return apiFetch<UserSettings>('/api/v1/users/me/settings', {
    method: 'PUT',
    body: JSON.stringify(settings),
  });
}
