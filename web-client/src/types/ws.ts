export type WsEventName =
  | 'connected'
  | 'disconnected'
  | 'error'
  | 'SEND'
  | 'ACK'
  | 'DELIVERY_ACK'
  | 'READ_RECEIPT'
  | 'EDIT'
  | 'DELETE'
  | 'REACTION'
  | 'TYPING_START'
  | 'TYPING_STOP'
  | 'PRESENCE_UPDATE'
  | 'SYNC_REQUEST'
  | 'SYNC_RESPONSE'
  | 'GROUP_EVENT'
  | 'MEDIA_UPLOAD_COMPLETE'
  | 'CALL_SIGNAL';

export interface EnvelopeFields {
  eventId?: string;
  type?: number;
  conversationId?: string;
  senderId?: string;
  timestamp?: number;
  message?: {
    messageId?: string;
    text?: string;
    contentType?: string;
    createdAt?: number;
  };
  ack?: {
    messageId?: string;
    message_id?: string;
  };
  deliveryAck?: {
    messageId?: string;
    message_id?: string;
  };
  delivery_ack?: {
    messageId?: string;
    message_id?: string;
  };
  readReceipt?: {
    messageId?: string;
    message_id?: string;
    readAt?: number;
  };
  read_receipt?: {
    messageId?: string;
    message_id?: string;
  };
  typing?: {
    conversationId?: string;
    isTyping?: boolean;
    timestamp?: number;
  };
  serverMeta?: {
    sequenceNum?: number;
    serverTimestamp?: number;
  };
  server_meta?: {
    sequence_num?: number;
    server_timestamp?: number;
  };
  // snake_case alternatives from protobuf
  event_id?: string;
  conversation_id?: string;
  sender_id?: string;
  payload?: Record<string, unknown>;
}
