import { messenger } from '../generated/proto.js';

const { Envelope, ServerMetadata, MessageContent, AckPayload, DeliveryAckPayload,
        ReadReceiptPayload, EditPayload, DeletePayload, TypingIndicator,
        PresenceUpdate, GroupEventPayload, ReactionPayload, CallSignalPayload,
        EventType: ProtoEventType } = messenger.v1;

// Re-export EventType enum values for convenience
export const EventType = {
  SEND: 1,
  ACK: 2,
  DELIVERY_ACK: 3,
  READ_RECEIPT: 4,
  EDIT: 5,
  DELETE: 6,
  REACTION: 7,
  TYPING_START: 8,
  TYPING_STOP: 9,
  PRESENCE_UPDATE: 10,
  SYNC_REQUEST: 11,
  SYNC_RESPONSE: 12,
  GROUP_EVENT: 13,
  MEDIA_UPLOAD_COMPLETE: 14,
  CALL_SIGNAL: 15,
};

// Reverse lookup: number -> event name string
const EventTypeNames = Object.fromEntries(
  Object.entries(EventType).map(([k, v]) => [v, k])
);

export function eventTypeName(typeNum) {
  return EventTypeNames[typeNum] || 'UNKNOWN';
}

export function generateEventId() {
  return crypto.randomUUID();
}

export function encodeEnvelope(fields) {
  const envelope = Envelope.create(fields);
  const buffer = Envelope.encode(envelope).finish();
  return buffer;
}

export function decodeEnvelope(arrayBuffer) {
  const uint8 = new Uint8Array(arrayBuffer);
  return Envelope.decode(uint8);
}

export { Envelope, MessageContent, AckPayload, DeliveryAckPayload,
         ReadReceiptPayload, TypingIndicator, PresenceUpdate };
