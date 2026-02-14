export function formatMessageTime(timestamp: number | string | undefined): string {
  if (!timestamp) return '';
  const d = new Date(typeof timestamp === 'number' ? timestamp : Date.parse(timestamp));
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
}

export function formatConversationTime(timestamp: number | undefined): string {
  if (!timestamp) return '';
  const now = new Date();
  const d = new Date(timestamp);
  const diffMs = now.getTime() - d.getTime();
  const diffMins = Math.floor(diffMs / 60000);

  if (diffMins < 1) return 'now';
  if (diffMins < 60) return `${diffMins}m`;

  const isToday = now.toDateString() === d.toDateString();
  if (isToday) {
    return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  }

  const yesterday = new Date(now);
  yesterday.setDate(yesterday.getDate() - 1);
  if (yesterday.toDateString() === d.toDateString()) return 'Yesterday';

  if (now.getFullYear() === d.getFullYear()) {
    return d.toLocaleDateString([], { month: 'short', day: 'numeric' });
  }

  return d.toLocaleDateString([], { month: 'short', day: 'numeric', year: 'numeric' });
}

export function formatDateSeparator(timestamp: number | undefined): string {
  if (!timestamp) return '';
  const now = new Date();
  const d = new Date(timestamp);

  if (now.toDateString() === d.toDateString()) return 'Today';

  const yesterday = new Date(now);
  yesterday.setDate(yesterday.getDate() - 1);
  if (yesterday.toDateString() === d.toDateString()) return 'Yesterday';

  if (now.getFullYear() === d.getFullYear()) {
    return d.toLocaleDateString([], { weekday: 'long', month: 'long', day: 'numeric' });
  }

  return d.toLocaleDateString([], { month: 'long', day: 'numeric', year: 'numeric' });
}
