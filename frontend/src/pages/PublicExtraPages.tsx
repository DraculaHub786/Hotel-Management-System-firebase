import React, { useEffect, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { Star } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';

export const BanquetsPage: React.FC = () => {
  const { pushToast } = useToast();
  const [hall, setHall] = useState('Grand Kohinoor Ballroom');
  const [eventType, setEventType] = useState('Wedding Reception');
  const [date, setDate] = useState('');
  const [guests, setGuests] = useState(120);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/events/banquets', {
        method: 'POST',
        body: { hall_name: hall, event_type: eventType, event_date: date, guest_count: guests },
      });
      pushToast(res.message || 'Enquiry submitted!', 'success');
    } catch (err: any) {
      pushToast(err?.message || 'Sign in required for banquet enquiry', 'error');
    }
  };

  return (
    <AppShell title="Banquets & Gatherings">
      <div className="card" style={{ maxWidth: 620, display: 'flex', flexDirection: 'column', gap: 14 }}>
        <h1 style={{ margin: 0, fontSize: '1.9rem' }}>Private Galas & Corporate Retreats</h1>
        <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="form-field">
            <label className="form-label">Venue Hall</label>
            <select className="select" value={hall} onChange={(e) => setHall(e.target.value)}>
              <option>Grand Kohinoor Ballroom</option>
              <option>Palm Lawn & Poolside Deck</option>
              <option>Sapphire Conference Suite</option>
            </select>
          </div>
          <div className="form-field">
            <label className="form-label">Occasion</label>
            <input className="input" value={eventType} onChange={(e) => setEventType(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Event Date</label>
            <input className="input" type="date" required value={date} onChange={(e) => setDate(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Expected Guests</label>
            <input className="input" type="number" min={10} max={1000} value={guests} onChange={(e) => setGuests(Number(e.target.value))} />
          </div>
          <button type="submit" className="btn btn-primary">Request Banquet Proposal</button>
        </form>
      </div>
    </AppShell>
  );
};

export const ReviewsPage: React.FC = () => {
  const { authenticated } = useAuth();
  const { pushToast } = useToast();
  const [reviews, setReviews] = useState<any[]>([]);
  const [rating, setRating] = useState(5);
  const [comment, setComment] = useState('');

  const load = () => apiRequest<any[]>('/api/crm/reviews').then(setReviews).catch(() => {});
  useEffect(() => { load(); }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/crm/reviews', { method: 'POST', body: { rating, comment } });
      pushToast(res.message || 'Review posted!', 'success');
      setComment('');
      load();
    } catch (err: any) {
      pushToast(err?.message || 'Unable to post review', 'error');
    }
  };

  return (
    <AppShell title="Guest Reviews">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        {authenticated && (
          <div className="card">
            <h2 style={{ margin: '0 0 10px', fontSize: '1.35rem' }}>Share Your Stay Impression</h2>
            <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div className="form-field">
                <label className="form-label">Rating</label>
                <select className="select" value={rating} onChange={(e) => setRating(Number(e.target.value))}>
                  {[5, 4, 3, 2, 1].map((n) => <option key={n} value={n}>{n} Stars</option>)}
                </select>
              </div>
              <textarea className="textarea" rows={3} required placeholder="Tell fellow travelers about your stay..." value={comment} onChange={(e) => setComment(e.target.value)} />
              <button type="submit" className="btn btn-primary">Submit Review</button>
            </form>
          </div>
        )}
        <div className="grid-cards">
          {reviews.map((r, i) => (
            <div className="card" key={r.id || i} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                <strong>{r.guest || 'Verified Guest'}</strong>
                <span style={{ display: 'inline-flex', gap: 2, color: 'var(--warn)' }}>
                  {Array.from({ length: Number(r.rating || 5) }).map((_, k) => <Star key={k} size={14} fill="currentColor" />)}
                </span>
              </div>
              <p style={{ margin: 0, color: 'var(--text-2)', fontSize: '0.9rem' }}>{r.comment}</p>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const SupportPage: React.FC = () => {
  const { supportEmail, supportPhone } = useAuth();
  return (
    <AppShell title="Guest Support">
      <div className="grid-2">
        <div className="card">
          <h2 style={{ marginTop: 0 }}>24/7 Sanctuary Desk</h2>
          <p style={{ color: 'var(--text-2)' }}>Direct Front Desk: <strong>{supportPhone}</strong></p>
          <p style={{ color: 'var(--text-2)' }}>Email Concierge: <strong>{supportEmail}</strong></p>
          <Link to="/concierge/request" className="btn btn-primary">Open Concierge Request</Link>
        </div>
        <div className="card">
          <h2 style={{ marginTop: 0 }}>Policies & Timings</h2>
          <p style={{ color: 'var(--text-2)' }}>Check-in: 2:00 PM · Check-out: 11:00 AM</p>
          <p style={{ color: 'var(--text-2)' }}>Free cancellation up to 48 hours prior to check-in.</p>
        </div>
      </div>
    </AppShell>
  );
};

export const SearchPage: React.FC = () => {
  const [params] = useSearchParams();
  const q = params.get('q') || '';
  const [results, setResults] = useState<any[]>([]);

  useEffect(() => {
    if (!q.trim()) return;
    apiRequest<any>(`/api/search?q=${encodeURIComponent(q)}`).then((d) => setResults(d.results || [])).catch(() => {});
  }, [q]);

  return (
    <AppShell title={`Search: ${q || '...'}`}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
        {results.length === 0 ? (
          <div className="card">No matches found for "{q}".</div>
        ) : (
          results.map((r, i) => (
            <Link key={i} to={r.url} className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <span>{r.title}</span>
              <StatusPill status={r.type} />
            </Link>
          ))
        )}
      </div>
    </AppShell>
  );
};

export const NotificationsPage: React.FC = () => {
  const [items, setItems] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/notifications').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Notifications">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
        {items.length === 0 ? (
          <div className="card">No notifications yet.</div>
        ) : (
          items.map((n) => (
            <div className="card" key={n.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <div>
                <strong>{n.title}</strong>
                <div style={{ fontSize: '0.88rem', color: 'var(--text-2)' }}>{n.message}</div>
              </div>
              {!n.is_read && !n.read && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={async () => {
                    await apiRequest(`/api/notifications/${n.id}/read`, { method: 'POST' });
                    load();
                  }}
                >
                  Mark Read
                </button>
              )}
            </div>
          ))
        )}
      </div>
    </AppShell>
  );
};
