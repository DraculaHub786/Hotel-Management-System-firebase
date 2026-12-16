import React, { useState } from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight, Star } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { TRUST_BADGES } from '../lib/media';

export const LandingPage: React.FC = () => {
  const { authenticated, redirectUrl } = useAuth();
  const { pushToast } = useToast();
  const [email, setEmail] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const subscribe = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!email.trim()) return;
    setSubmitting(true);
    try {
      const res = await apiRequest<any>('/api/newsletter/subscribe', {
        method: 'POST',
        body: { email, source: 'landing_page' },
      });
      pushToast(res.message || 'Subscribed cleanly!', 'success');
      setEmail('');
    } catch (err: any) {
      pushToast(err?.message || 'Unable to subscribe', 'error');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <AppShell title="Nur-e-Haya" publicLayout>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 44, paddingTop: 18 }}>
        {/* Centered Quiet Hero (Matches screenshots/landing.png) */}
        <section style={{ textAlign: 'center', display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 18 }}>
          <div style={{ fontSize: '0.84rem', fontWeight: 600, color: 'var(--teal)', letterSpacing: '0.02em' }}>
            Nur-e-Haya Hotel · Kolhapur
          </div>

          <h1 style={{ margin: 0, fontSize: 'clamp(2.4rem, 6.2vw, 4.4rem)', lineHeight: 1.02, maxWidth: 680 }}>
            A quieter way to stay.
          </h1>

          <p style={{ margin: 0, color: 'var(--text-2)', maxWidth: 520, fontSize: '1.02rem', lineHeight: 1.55 }}>
            Considered rooms, unhurried service and a table worth coming back for. Everything about your stay lives in one calm place.
          </p>

          <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'center', gap: 18, marginTop: 4 }}>
            <Link to="/rooms" className="btn btn-primary" style={{ padding: '12px 24px' }}>
              Reserve a room
            </Link>
            <Link
              to={authenticated ? (redirectUrl || '/dashboard') : '/facilities'}
              style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: 'var(--teal)', fontWeight: 600, fontSize: '0.95rem', borderBottom: '1px solid var(--teal)', paddingBottom: 2 }}
            >
              <span>{authenticated ? 'Open my portal' : 'Explore the hotel'}</span>
              <ArrowRight size={15} />
            </Link>
          </div>

          {/* Wide Architectural Showcase Photo */}
          <div
            style={{
              width: '100%',
              marginTop: 14,
              borderRadius: 24,
              overflow: 'hidden',
              border: '1px solid var(--border)',
              maxHeight: 460,
            }}
          >
            <img
              src="/static/images/luxury-room.jpg"
              alt="Nur-e-Haya Heritage Sanctuary"
              style={{ width: '100%', height: '100%', maxHeight: 460, objectFit: 'cover', display: 'block', filter: 'var(--img-filter)' }}
            />
          </div>
        </section>

        {/* Quiet Signature Suites Strip */}
        <section style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', flexWrap: 'wrap', gap: 8 }}>
            <h2 style={{ margin: 0, fontSize: '1.85rem' }}>Considered spaces.</h2>
            <Link to="/rooms" style={{ color: 'var(--teal)', fontWeight: 600, fontSize: '0.9rem' }}>View all 34 keys →</Link>
          </div>
          <div className="grid-cards">
            {[
              { title: 'Single Room', wing: 'Heritage Wing', price: '₹2,500', img: '/static/images/single-room.jpg' },
              { title: 'Double Room', wing: 'Heritage Wing', price: '₹4,000', img: '/static/images/double-room.webp' },
              { title: 'Suite Room', wing: 'Royal Wing', price: '₹5,000', img: '/static/images/suite-room.webp' },
              { title: 'Luxury Villa', wing: 'Skyline Wing', price: '₹8,000', img: '/static/images/luxury-room.jpg' },
            ].map((s) => (
              <Link to="/rooms" key={s.title} className="card" style={{ padding: 14, display: 'flex', flexDirection: 'column', gap: 10 }}>
                <img src={s.img} alt={s.title} className="room-photo" loading="lazy" />
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', gap: 8 }}>
                  <div>
                    <strong style={{ fontSize: '1.04rem' }}>{s.title}</strong>
                    <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{s.wing}</div>
                  </div>
                  <div style={{ textAlign: 'right' }}>
                    <strong className="tabular">{s.price}</strong>
                    <div style={{ fontSize: '0.75rem', color: 'var(--text-3)' }}>night</div>
                  </div>
                </div>
              </Link>
            ))}
          </div>
        </section>

        {/* Reviews & Seasonal Newsletter */}
        <section className="grid-2">
          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
              <h2 style={{ margin: 0, fontSize: '1.45rem' }}>Guest Impressions</h2>
              <div style={{ display: 'inline-flex', alignItems: 'center', gap: 4, color: 'var(--warn)' }}>
                {[1, 2, 3, 4, 5].map((n) => <Star key={n} size={14} fill="currentColor" />)}
                <span style={{ color: 'var(--text-2)', fontSize: '0.82rem', marginLeft: 4 }}>4.9</span>
              </div>
            </div>
            <p style={{ margin: 0, color: 'var(--text-2)', fontSize: '0.92rem' }}>
              “Impeccable sea view from the Heritage Suite and phenomenal Kashmiri Kahwa at sunrise. Unhurried hospitality from arrival to check-out.”
            </p>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10, paddingTop: 8, borderTop: '1px solid var(--border)' }}>
              <div className="trust-badges">
                <img src={TRUST_BADGES.pci} alt="PCI DSS Compliant" />
                <img src={TRUST_BADGES.ssl} alt="SSL Encrypted" />
              </div>
              <Link to="/reviews" className="btn btn-secondary btn-sm">Read reviews</Link>
            </div>
          </div>

          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <h2 style={{ margin: 0, fontSize: '1.45rem' }}>Seasonal Invitations</h2>
            <p style={{ margin: 0, color: 'var(--text-2)', fontSize: '0.92rem' }}>
              Receive private coastal monsoon retreats, chef tasting nights, and member-only suite privileges.
            </p>
            <form onSubmit={subscribe} style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
              <input
                type="email"
                required
                className="input"
                style={{ flex: '1 1 200px' }}
                placeholder="you@example.com"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
              />
              <button type="submit" className="btn btn-primary" disabled={submitting}>
                {submitting ? 'Joining...' : 'Subscribe'}
              </button>
            </form>
          </div>
        </section>
      </div>
    </AppShell>
  );
};
