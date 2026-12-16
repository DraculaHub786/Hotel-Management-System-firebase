import { useEffect, useRef } from 'react';

export function useSync(channels: string[], onEvent: (eventName: string, payload: any) => void, enabled = true) {
  const cbRef = useRef(onEvent);
  cbRef.current = onEvent;
  const key = channels.join(',');

  useEffect(() => {
    if (!enabled || !key) return;
    let es: EventSource | null = null;
    try {
      es = new EventSource(`/api/sync/stream?channels=${encodeURIComponent(key)}`, { withCredentials: true });
      const handler = (evtName: string) => (ev: MessageEvent) => {
        try {
          const parsed = JSON.parse(ev.data);
          cbRef.current(evtName, parsed);
        } catch {
          cbRef.current(evtName, ev.data);
        }
      };
      for (const name of [
        'new_announcement',
        'turnover_task_created',
        'checkout_completed',
        'checkin_completed',
        'room_status_changed',
        'room_unblocked',
        'order_created',
        'order_status_updated',
        'table_status_updated',
        'table_needs_cleaning',
        'ticket_created',
        'ticket_updated',
        'new_request',
        'payment_received',
      ]) {
        es.addEventListener(name, handler(name));
      }
    } catch {}
    return () => {
      es?.close();
    };
  }, [key, enabled]);
}
