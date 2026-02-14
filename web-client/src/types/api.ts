export interface UserProfile {
  id: string;
  phone_number?: string;
  display_name?: string;
  nickname?: string;
  registration_complete?: boolean;
  phone_masked?: string;
  email_masked?: string;
  created_at?: number;
}

export interface PublicUserProfile {
  id: string;
  display_name?: string;
  nickname?: string;
  phone_masked?: string;
  email_masked?: string;
}

export interface ParticipantInfo {
  user_id: string;
  display_name?: string;
  nickname?: string;
  phone_masked?: string;
  email_masked?: string;
}

export interface ConversationSummary {
  conversation_id: string;
  conversation_type: number; // 0 = direct, 1 = group
  name?: string;
  created_at?: number;
  last_message_at?: number;
  member_count?: number;
  participants?: ParticipantInfo[];
  // Server-side conversation state
  last_sequence: number;
  last_read_seq: number;
  muted_until?: number | null;
  unread_count: number;
  is_pinned: boolean;
  pinned_at?: number | null;
  is_archived: boolean;
}

export interface StoreMessage {
  event_id?: string;
  message_id?: string;
  sender_id?: string;
  text?: string;
  content?: string;
  content_type?: string;
  sequence_num?: number;
  server_timestamp?: number;
  timestamp?: number;
}

export type MessageStatus = 'pending' | 'sent' | 'delivered' | 'read';

export interface RegisterResponse {
  message: string;
}

export interface VerifyResponse {
  access_token: string;
  refresh_token: string;
  user_id: string;
  registration_complete: boolean;
}

export interface LoginResponse {
  access_token: string;
  refresh_token: string;
  user_id: string;
}

export interface NicknameCheckResponse {
  available: boolean;
}

export interface GroupCreateResponse {
  group_id?: string;
  id?: string;
  conversation_id?: string;
}

export type NicknameStatus = null | 'checking' | 'available' | 'taken' | 'invalid';

// --- Contacts ---

export interface Contact {
  contact_id: string;
  display_name?: string;
  nickname?: string;
  avatar_url?: string;
  phone_masked?: string;
  email_masked?: string;
  is_blocked: boolean;
  created_at?: number;
}

// --- User Settings ---

export interface UserSettings {
  theme: string;
  language: string;
  notification_sound: boolean;
  notification_preview: boolean;
  send_read_receipts: boolean;
}
