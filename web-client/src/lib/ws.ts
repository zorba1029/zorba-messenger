import { encodeEnvelope, decodeEnvelope, EventType, eventTypeName, generateEventId } from './proto';
import type { WsEventName } from '../types/ws';

// Map EventType numbers to handler event name strings
const TYPE_TO_EVENT: Record<number, string> = Object.fromEntries(
  Object.entries(EventType).map(([name, num]) => [num, name])
) as Record<number, string>;

type WsListener = (data?: unknown) => void;

class WebSocketClient {
  private _listeners: Record<string, WsListener[]>;
  private _ws: WebSocket | null;
  private _reconnectTimer: ReturnType<typeof setTimeout> | null;
  private _reconnectDelay: number;
  private _maxReconnectDelay: number;
  private _manualDisconnect: boolean;
  private _token: string | null;
  private _userId: string | null;

  constructor() {
    this._listeners = {};
    this._ws = null;
    this._reconnectTimer = null;
    this._reconnectDelay = 1000;
    this._maxReconnectDelay = 30000;
    this._manualDisconnect = false;
    this._token = null;
    this._userId = null;
  }

  connect(token: string, userId?: string): void {
    // Guard against double-connect
    if (this._ws && (this._ws.readyState === WebSocket.CONNECTING || this._ws.readyState === WebSocket.OPEN)) {
      return;
    }

    this._token = token;
    if (userId) this._userId = userId;
    this._manualDisconnect = false;
    this._reconnectDelay = 1000;

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${protocol}//${window.location.host}/ws`;

    this._ws = new WebSocket(wsUrl);
    this._ws.binaryType = 'arraybuffer';

    const ws = this._ws; // Capture reference to avoid stale this._ws
    ws.onopen = () => {
      if (ws.readyState === WebSocket.OPEN) {
        ws.send(token);
        this._emit('connected');
      }
    };

    ws.onmessage = (event: MessageEvent) => {
      if (typeof event.data === 'string') {
        // Text frames are unexpected after auth; ignore or log
        return;
      }
      try {
        const envelope = decodeEnvelope(event.data);
        const eventName = TYPE_TO_EVENT[envelope.type as number];
        if (eventName) {
          this._emit(eventName, envelope);
        }
      } catch (err) {
        this._emit('error', err);
      }
    };

    ws.onclose = () => {
      this._emit('disconnected');
      this._scheduleReconnect();
    };

    ws.onerror = (err: Event) => {
      this._emit('error', err);
    };
  }

  disconnect(): void {
    this._manualDisconnect = true;
    if (this._reconnectTimer) {
      clearTimeout(this._reconnectTimer);
      this._reconnectTimer = null;
    }
    if (this._ws) {
      this._ws.close();
      this._ws = null;
    }
  }

  send(envelopeFields: Record<string, unknown>): void {
    if (!this._ws || this._ws.readyState !== WebSocket.OPEN) {
      throw new Error('WebSocket not connected');
    }
    const buffer = encodeEnvelope(envelopeFields);
    this._ws.send(buffer);
  }

  sendTextMessage(conversationId: string, text: string): { eventId: string; messageId: string } {
    const eventId = generateEventId();
    const messageId = generateEventId();
    const now = Date.now();

    this.send({
      eventId,
      type: EventType.SEND,
      conversationId,
      senderId: this._userId,
      timestamp: now,
      message: {
        messageId,
        text,
        contentType: 'text/plain',
        createdAt: now,
      },
    });

    return { eventId, messageId };
  }

  sendReadReceipt(conversationId: string, messageId: string): void {
    this.send({
      eventId: generateEventId(),
      type: EventType.READ_RECEIPT,
      conversationId,
      senderId: this._userId,
      timestamp: Date.now(),
      readReceipt: {
        messageId,
        readAt: Date.now(),
      },
    });
  }

  sendTypingStart(conversationId: string): void {
    this.send({
      eventId: generateEventId(),
      type: EventType.TYPING_START,
      conversationId,
      senderId: this._userId,
      timestamp: Date.now(),
      typing: {
        conversationId,
        isTyping: true,
        timestamp: Date.now(),
      },
    });
  }

  sendSyncRequest(lastSequences: Record<string, number>): void {
    this.send({
      eventId: generateEventId(),
      type: EventType.SYNC_REQUEST,
      conversationId: '',
      senderId: this._userId,
      timestamp: Date.now(),
      syncRequest: {
        lastSequences,
        batchSize: 100,
      },
    });
  }

  sendTypingStop(conversationId: string): void {
    this.send({
      eventId: generateEventId(),
      type: EventType.TYPING_STOP,
      conversationId,
      senderId: this._userId,
      timestamp: Date.now(),
      typing: {
        conversationId,
        isTyping: false,
        timestamp: Date.now(),
      },
    });
  }

  on(eventName: string, callback: WsListener): void {
    if (!this._listeners[eventName]) {
      this._listeners[eventName] = [];
    }
    this._listeners[eventName].push(callback);
  }

  off(eventName: string, callback: WsListener): void {
    const list = this._listeners[eventName];
    if (!list) return;
    this._listeners[eventName] = list.filter(cb => cb !== callback);
  }

  private _emit(eventName: string, data?: unknown): void {
    const list = this._listeners[eventName];
    if (!list) return;
    for (const cb of list) {
      try {
        cb(data);
      } catch (err) {
        console.error(`WS handler error [${eventName}]:`, err);
      }
    }
  }

  private _scheduleReconnect(): void {
    if (this._manualDisconnect) return;
    if (this._reconnectTimer) return;

    this._reconnectTimer = setTimeout(() => {
      this._reconnectTimer = null;
      if (this._token && !this._manualDisconnect) {
        this.connect(this._token);
      }
    }, this._reconnectDelay);

    // Exponential backoff: 1s -> 2s -> 4s -> ... -> 30s max
    this._reconnectDelay = Math.min(this._reconnectDelay * 2, this._maxReconnectDelay);
  }
}

export const wsClient = new WebSocketClient();
