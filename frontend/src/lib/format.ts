export function formatInr(value: number | string | undefined | null): string {
  const num = typeof value === 'number' ? value : parseFloat(String(value ?? 0));
  if (!Number.isFinite(num)) return String(value ?? '');
  const neg = num < 0;
  const abs = Math.abs(num);
  const decimals = Math.abs(abs - Math.round(abs)) < 0.005 ? 0 : 2;
  const [wholeRaw, frac] = abs.toFixed(decimals).split('.');
  let whole = wholeRaw;
  if (whole.length > 3) {
    const tail = whole.slice(-3);
    let head = whole.slice(0, -3);
    const groups: string[] = [];
    while (head.length > 2) {
      groups.unshift(head.slice(-2));
      head = head.slice(0, -2);
    }
    if (head) groups.unshift(head);
    whole = [...groups, tail].join(',');
  }
  return `${neg ? '-' : ''}₹${whole}${frac ? '.' + frac : ''}`;
}

export function statusTone(status: string | undefined | null): 'ok' | 'warn' | 'bad' | 'info' | 'teal' | 'neutral' {
  const s = (status ?? '').toLowerCase();
  if (['available', 'paid', 'settled', 'completed', 'done', 'resolved', 'confirmed', 'approved', 'active', 'on duty'].includes(s)) {
    return 'ok';
  }
  if (['checked_in', 'preparing', 'in_progress', 'ready', 'dispatched', 'delivering', 'investigating', 'scheduled'].includes(s)) {
    return 'teal';
  }
  if (['pending', 'cleaning', 'busing', 'needs_cleaning', 'enquiry', 'open', 'low_stock', 'refund_pending'].includes(s)) {
    return 'warn';
  }
  if (['occupied', 'booked'].includes(s)) {
    return 'info';
  }
  if (['cancelled', 'failed', 'maintenance', 'out_of_order', 'high', 'urgent', 'critical', 'no_show', 'refunded'].includes(s)) {
    return 'bad';
  }
  return 'neutral';
}
