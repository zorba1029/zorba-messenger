let tokens = { access: null, refresh: null };

export function setTokens(access, refresh) {
  tokens.access = access;
  tokens.refresh = refresh;
  sessionStorage.setItem('zorba_access_token', access);
  sessionStorage.setItem('zorba_refresh_token', refresh);
}

export function getAccessToken() {
  return tokens.access;
}

export function loadTokens() {
  const access = sessionStorage.getItem('zorba_access_token');
  const refresh = sessionStorage.getItem('zorba_refresh_token');
  if (access && refresh) {
    tokens.access = access;
    tokens.refresh = refresh;
    return true;
  }
  return false;
}

export function clearTokens() {
  tokens.access = null;
  tokens.refresh = null;
  sessionStorage.removeItem('zorba_access_token');
  sessionStorage.removeItem('zorba_refresh_token');
}

async function apiFetch(path, options = {}) {
  const headers = { ...options.headers };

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
  return res.text();
}

// --- Auth (public, no JWT) ---

export async function register(phoneNumber) {
  return apiFetch('/api/v1/auth/register', {
    method: 'POST',
    body: JSON.stringify({ phone_number: phoneNumber }),
  });
}

export async function verify(phoneNumber, otpCode, deviceName, platform) {
  return apiFetch('/api/v1/auth/verify', {
    method: 'POST',
    body: JSON.stringify({
      phone_number: phoneNumber,
      otp_code: otpCode,
      device_name: deviceName || 'web-browser',
      platform: platform || 'web',
    }),
  });
}

export async function refreshTokens() {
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

export async function login(identifier, password, deviceName, platform) {
  return apiFetch('/api/v1/auth/login', {
    method: 'POST',
    body: JSON.stringify({
      identifier,
      password,
      device_name: deviceName || 'web-browser',
      platform: platform || 'web',
    }),
  });
}

export async function completeRegistration(nickname, password, email, displayName) {
  return apiFetch('/api/v1/auth/complete-registration', {
    method: 'POST',
    body: JSON.stringify({
      nickname,
      password,
      ...(email ? { email } : {}),
      ...(displayName ? { display_name: displayName } : {}),
    }),
  });
}

export async function checkNickname(nickname) {
  return apiFetch('/api/v1/auth/check-nickname', {
    method: 'POST',
    body: JSON.stringify({ nickname }),
  });
}

// --- User Profile ---

export async function getProfile() {
  return apiFetch('/api/v1/users/me');
}

export async function updateProfile(fields) {
  return apiFetch('/api/v1/users/me', {
    method: 'PUT',
    body: JSON.stringify(fields),
  });
}

export async function getUserById(userId) {
  return apiFetch(`/api/v1/users/${userId}`);
}

export async function searchUsers(query, limit = 10) {
  const params = new URLSearchParams({ q: query, limit: String(limit) });
  return apiFetch(`/api/v1/users/search?${params}`);
}

// --- Conversations ---

export async function listConversations() {
  return apiFetch('/api/v1/conversations');
}

export async function createConversation(recipientId) {
  return apiFetch('/api/v1/conversations', {
    method: 'POST',
    body: JSON.stringify({ recipient_id: recipientId }),
  });
}

export async function getMessages(conversationId, beforeSeq, limit = 50) {
  const params = new URLSearchParams();
  if (beforeSeq != null) params.set('before_seq', beforeSeq);
  if (limit) params.set('limit', limit);
  const qs = params.toString();
  return apiFetch(`/api/v1/conversations/${conversationId}/messages${qs ? '?' + qs : ''}`);
}

// --- Groups ---

export async function createGroup(name, description) {
  return apiFetch('/api/v1/groups', {
    method: 'POST',
    body: JSON.stringify({ name, description }),
  });
}

export async function addGroupMembers(groupId, userIds) {
  return apiFetch(`/api/v1/groups/${groupId}/members`, {
    method: 'POST',
    body: JSON.stringify({ user_ids: userIds }),
  });
}
