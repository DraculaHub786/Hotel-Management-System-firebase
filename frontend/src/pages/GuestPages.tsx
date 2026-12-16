import React, { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { Award, Calendar, Compass, CreditCard, Minus, Plus, QrCode, Sparkles, Trash2 } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useCart } from '../context/CartContext';
import { useToast } from '../context/ToastContext';
import { useSync } from '../hooks/useSync';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';
import { TRUST_BADGES } from '../lib/media';

export const GuestDashboardPage: React.FC = () => {
  const { user, role, redirectUrl } = useAuth();
  const navigate = useNavigate();
  const [stay, setStay] = useState<any>({ has_active_stay: false, has_active_dining: false });
  const [announcements, setAnnouncements] = useState<any[]>([]);

  const load = () => {
    apiRequest('/api/user/active-stay-dining').then(setStay).catch(() => {});
    apiRequest<any[]>('/api/announcements/active').then(setAnnouncements).catch(() => {});
  };

  useEffect(() => {
    if (role && !['guest', 'user', 'member'].includes(role.toLowerCase()) && redirectUrl && redirectUrl !== '/dashboard') {
      navigate(redirectUrl, { replace: true });
      return;
    }
    load();
  }, [role, redirectUrl, navigate]);

  useSync(['announcements', user?.email ? `guest:${user.email}` : ''], () => load(), Boolean(user));

  const hour = new Date().getHours();
  const greeting = hour < 12 ? 'Good morning' : hour < 17 ? 'Good afternoon' : 'Good evening';

  return (
    <AppShell title="My Stay">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h1 style={{ margin: 0, fontSize: 'clamp(1.65rem, 3.2vw, 2.25rem)' }}>
              {greeting}, {user?.name || 'Guest'}.
            </h1>
            <p style={{ margin: '4px 0 0', color: 'var(--text-2)', fontSize: '0.94rem' }}>
              Everything for your stay, in one place.
            </p>
          </div>
          <Link to="/rooms" className="btn btn-primary btn-sm">+ New booking</Link>
        </div>

        {announcements.length > 0 && (
          <div className="card-muted" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap', borderLeft: '4px solid var(--clay)' }}>
            <div>
              <strong>{announcements[0].title}</strong>
              <div style={{ fontSize: '0.86rem', color: 'var(--text-2)' }}>{announcements[0].message}</div>
            </div>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={async () => {
                await apiRequest(`/api/announcements/${announcements[0].id}/read`, { method: 'POST' });
                load();
              }}
            >
              Dismiss
            </button>
          </div>
        )}

        <div className="card grid-2" style={{ padding: 0, overflow: 'hidden', gap: 0, alignItems: 'stretch' }}>
          <div style={{ padding: '24px 26px', display: 'flex', flexDirection: 'column', justifyContent: 'space-between', gap: 18 }}>
            <div>
              <div style={{ fontSize: '0.82rem', fontWeight: 600, color: 'var(--teal)', marginBottom: 8 }}>
                {stay.active_room ? `Your stay · ${stay.active_room.status || 'checked_in'}` : 'Your stay · Ready to reserve'}
              </div>
              {stay.active_room ? (
                <>
                  <h2 style={{ margin: '0 0 6px', fontSize: 'clamp(1.75rem, 3vw, 2.3rem)', lineHeight: 1.08 }}>
                    Room {stay.active_room.room_number}
                  </h2>
                  <div style={{ fontSize: '0.88rem', color: 'var(--text-2)' }}>
                    #{stay.active_room.booking_no} · {stay.active_room.check_in} → {stay.active_room.check_out}
                  </div>
                </>
              ) : (
                <>
                  <h2 style={{ margin: '0 0 6px', fontSize: 'clamp(1.5rem, 2.6vw, 2rem)', lineHeight: 1.12 }}>
                    Reserve your next sanctuary
                  </h2>
                  <div style={{ fontSize: '0.88rem', color: 'var(--text-2)' }}>
                    34 Quiet suites &amp; rooms available with instant digital key &amp; folio billing.
                  </div>
                </>
              )}
            </div>

            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
              <Link
                to={stay.active_room?.id ? `/confirmation/${stay.active_room.id}` : '/my-bookings'}
                className="btn btn-primary btn-sm"
              >
                Open digital key
              </Link>
              <Link to="/menu" className="btn btn-secondary btn-sm">Order food</Link>
            </div>
          </div>

          <div style={{ minHeight: 220, background: 'var(--surface-2)', overflow: 'hidden' }}>
            <img
              src="/static/images/luxury-room.jpg"
              alt="Nur-e-Haya Suite"
              style={{ width: '100%', height: '100%', objectFit: 'cover', filter: 'var(--img-filter)', display: 'block' }}
            />
          </div>
        </div>

        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 14 }}>
          <div>
            <div style={{ fontSize: '0.78rem', fontWeight: 600, color: 'var(--clay)', marginBottom: 4 }}>
              Dining · {stay.active_dining ? stay.active_dining.status : 'Open kitchen'}
            </div>
            {stay.active_dining ? (
              <>
                <div style={{ fontSize: '1.2rem', fontWeight: 700, letterSpacing: '-0.02em' }}>
                  Table {stay.active_dining.table_number}
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginTop: 4, fontSize: '0.86rem', color: 'var(--text-2)' }}>
                  <span>Order #{stay.active_dining.order_no} · {formatInr(stay.active_dining.total)}</span>
                  <StatusPill status={stay.active_dining.payment_status || stay.active_dining.status} />
                </div>
              </>
            ) : (
              <>
                <div style={{ fontSize: '1.05rem', fontWeight: 700 }}>In-room dining &amp; restaurant</div>
                <div style={{ fontSize: '0.86rem', color: 'var(--text-2)' }}>
                  151 chef dishes, Kahwa tea &amp; live kitchen tracking.
                </div>
              </>
            )}
          </div>
          <Link
            to={stay.active_dining ? `/dining/order/${stay.active_dining.id}` : '/menu'}
            className="btn btn-secondary btn-sm"
          >
            {stay.active_dining ? 'View order' : 'Browse menu'}
          </Link>
        </div>

        <div className="grid-kpis">
          <Link to="/concierge/request" className="card" style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <Compass size={22} color="var(--teal)" />
            <div>
              <strong>Concierge</strong>
              <div style={{ fontSize: '0.78rem', color: 'var(--text-2)' }}>Chauffeur & Tours</div>
            </div>
          </Link>
          <Link to="/services/request" className="card" style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <Sparkles size={22} color="var(--clay)" />
            <div>
              <strong>Housekeeping</strong>
              <div style={{ fontSize: '0.78rem', color: 'var(--text-2)' }}>Cleaning & Laundry</div>
            </div>
          </Link>
          <Link to="/facilities" className="card" style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <Calendar size={22} color="var(--ok)" />
            <div>
              <strong>Wellness</strong>
              <div style={{ fontSize: '0.78rem', color: 'var(--text-2)' }}>Hammam Spa & Pool</div>
            </div>
          </Link>
          <Link to="/crm/loyalty" className="card" style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <Award size={22} color="var(--warn)" />
            <div>
              <strong>Rewards</strong>
              <div style={{ fontSize: '0.78rem', color: 'var(--text-2)' }}>{user?.loyalty_points ?? 0} Points</div>
            </div>
          </Link>
        </div>
      </div>
    </AppShell>
  );
};

export const CartCheckoutPage: React.FC = () => {
  const { items, subtotal, updateQty, removeItem, clearCart } = useCart();
  const { authenticated, user, role } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();

  const [guestName, setGuestName] = useState(user?.name || '');
  const [phone, setPhone] = useState(user?.phone || '9876543210');
  const [method, setMethod] = useState('upi');
  const [busy, setBusy] = useState(false);

  const discPct = ['member', 'vip'].includes(role.toLowerCase()) ? 0.05 : 0;
  const discounted = subtotal * (1 - discPct);
  const gst = discounted * 0.05;
  const svc = discounted * 0.025;
  const grandTotal = discounted + gst + svc;

  const checkout = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!authenticated) {
      pushToast('Please sign in to complete your reservation checkout.', 'error');
      navigate('/login');
      return;
    }
    setBusy(true);
    try {
      const res = await apiRequest<any>('/api/cart/checkout', {
        method: 'POST',
        body: {
          items: items.map((i) => ({
            id: i.id,
            type: i.type,
            name: i.name,
            qty: i.qty,
            nights: i.nights,
            check_in: i.check_in,
            check_out: i.check_out,
          })),
          guest_name: guestName || user?.name || 'Guest',
          phone,
          payment_method: method,
        },
      });
      clearCart();
      pushToast(`Reservation #${res.booking_no} initiated!`, 'success');
      navigate(res.redirect_url || `/pay/${res.txn_id}/otp`, { state: { demoOtp: res.otp_code } });
    } catch (err: any) {
      pushToast(err?.message || 'Checkout failed', 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title="Folio & Checkout">
      {items.length === 0 ? (
        <div className="card" style={{ textAlign: 'center', padding: 32 }}>
          <h2 style={{ marginTop: 0 }}>Your Folio Cart is Empty</h2>
          <p style={{ color: 'var(--text-2)' }}>Select a suite or gourmet dish to begin a seamless reservation.</p>
          <div style={{ display: 'flex', gap: 10, justifyContent: 'center', flexWrap: 'wrap' }}>
            <Link to="/rooms" className="btn btn-primary">Browse Suites</Link>
            <Link to="/menu" className="btn btn-secondary">Explore Menu</Link>
          </div>
        </div>
      ) : (
        <div className="grid-2">
          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <h2 style={{ margin: 0, fontSize: '1.4rem' }}>Selected Items</h2>
            {items.map((item) => (
              <div key={`${item.type}:${item.id}`} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                <div style={{ minWidth: 0 }}>
                  <strong>{item.name}</strong>
                  <div className="tabular" style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>
                    {formatInr(item.unit_price)} × {item.qty}{item.type === 'room' ? ` × ${item.nights || 1} night(s)` : ''}
                  </div>
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  <button type="button" className="icon-btn" onClick={() => updateQty(item.id, item.type, item.qty - 1)} aria-label="Decrease"><Minus size={15} /></button>
                  <strong className="tabular" style={{ minWidth: 22, textAlign: 'center' }}>{item.qty}</strong>
                  <button type="button" className="icon-btn" onClick={() => updateQty(item.id, item.type, item.qty + 1)} aria-label="Increase"><Plus size={15} /></button>
                  <button type="button" className="icon-btn" onClick={() => removeItem(item.id, item.type)} aria-label="Remove"><Trash2 size={15} color="var(--bad)" /></button>
                </div>
              </div>
            ))}
          </div>

          <form onSubmit={checkout} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <h2 style={{ margin: 0, fontSize: '1.4rem' }}>Guest Details & Settlement</h2>
            <div className="form-field">
              <label className="form-label">Billing Guest Name</label>
              <input className="input" value={guestName} onChange={(e) => setGuestName(e.target.value)} placeholder={user?.name || 'Full Name'} />
            </div>
            <div className="form-field">
              <label className="form-label">Mobile Number (for OTP)</label>
              <input className="input" type="tel" required value={phone} onChange={(e) => setPhone(e.target.value)} />
            </div>
            <div className="form-field">
              <label className="form-label">Payment Method</label>
              <select className="select" value={method} onChange={(e) => setMethod(e.target.value)}>
                <option value="upi">UPI Instant QR</option>
                <option value="card">Credit / Debit Card</option>
                <option value="netbanking">NetBanking</option>
              </select>
            </div>
            <div className="card-muted" style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: '0.88rem' }}>
              <div style={{ display: 'flex', justifyContent: 'space-between' }}><span>Subtotal</span><span className="tabular">{formatInr(subtotal)}</span></div>
              {discPct > 0 && <div style={{ display: 'flex', justifyContent: 'space-between', color: 'var(--ok)' }}><span>VIP Privilege (5%)</span><span className="tabular">-{formatInr(subtotal * discPct)}</span></div>}
              <div style={{ display: 'flex', justifyContent: 'space-between' }}><span>GST (5%)</span><span className="tabular">{formatInr(gst)}</span></div>
              <div style={{ display: 'flex', justifyContent: 'space-between' }}><span>Service Charge (2.5%)</span><span className="tabular">{formatInr(svc)}</span></div>
              <div style={{ display: 'flex', justifyContent: 'space-between', fontWeight: 700, fontSize: '1.1rem', borderTop: '1px solid var(--border)', paddingTop: 6, marginTop: 4 }}>
                <span>Total Payable</span><span className="tabular">{formatInr(grandTotal)}</span>
              </div>
            </div>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              <CreditCard size={16} />
              <span>{busy ? 'Processing...' : 'Proceed to Phone Verification'}</span>
            </button>
            <div className="trust-badges" style={{ justifyContent: 'center', paddingTop: 6 }}>
              <img src={TRUST_BADGES.pci} alt="PCI DSS Compliant" />
              <img src={TRUST_BADGES.ssl} alt="SSL Encrypted" />
            </div>
          </form>
        </div>
      )}
    </AppShell>
  );
};

export const MyBookingsPage: React.FC = () => {
  const { pushToast } = useToast();
  const [bookings, setBookings] = useState<any[]>([]);
  const [orders, setOrders] = useState<any[]>([]);
  const [facilities, setFacilities] = useState<any[]>([]);

  const load = () => {
    apiRequest<any[]>('/api/user/bookings').then(setBookings).catch(() => {});
    apiRequest<any[]>('/api/user/orders').then(setOrders).catch(() => {});
    apiRequest<any[]>('/api/user/facilities').then(setFacilities).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="My Bookings & Orders">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <section style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0, fontSize: '1.5rem' }}>Room Reservations</h2>
          {bookings.length === 0 ? (
            <div className="card">No room bookings found.</div>
          ) : (
            <div className="grid-cards">
              {bookings.map((b) => (
                <div className="card" key={b.id} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <strong>#{b.booking_no} · Room {b.room_number}</strong>
                    <StatusPill status={b.status} />
                  </div>
                  <div style={{ fontSize: '0.86rem', color: 'var(--text-2)' }}>
                    {b.check_in} → {b.check_out} · Payment: <StatusPill status={b.payment_status || 'pending'} />
                  </div>
                  <div className="tabular" style={{ fontWeight: 700, fontSize: '1.15rem' }}>{formatInr(b.total_price)}</div>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                    <Link to={`/confirmation/${b.id}`} className="btn btn-secondary btn-sm">
                      <QrCode size={14} /> Ticket
                    </Link>
                    {b.payment_status !== 'paid' && b.txn_id && (
                      <Link to={`/pay/${b.txn_id}`} className="btn btn-primary btn-sm">Pay Now</Link>
                    )}
                    {b.status === 'confirmed' && (
                      <button
                        type="button"
                        className="btn btn-danger btn-sm"
                        onClick={async () => {
                          try {
                            await apiRequest(`/api/bookings/${b.id}/cancel`, { method: 'POST' });
                            pushToast('Booking cancelled cleanly', 'success');
                            load();
                          } catch (err: any) {
                            pushToast(err?.message || 'Cannot cancel booking', 'error');
                          }
                        }}
                      >
                        Cancel
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        <section style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0, fontSize: '1.5rem' }}>Dining Orders</h2>
          <div className="grid-cards">
            {orders.map((o) => (
              <div className="card" key={o.id} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <strong>#{o.order_no}</strong>
                  <StatusPill status={o.status} />
                </div>
                <div className="tabular" style={{ fontWeight: 700 }}>{formatInr(o.total)}</div>
                <Link to={`/dining/order/${o.id}`} className="btn btn-secondary btn-sm">Track Order</Link>
              </div>
            ))}
          </div>
        </section>

        {facilities.length > 0 && (
          <section style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <h2 style={{ margin: 0, fontSize: '1.5rem' }}>Spa & Wellness Reservations</h2>
            <div className="grid-cards">
              {facilities.map((f) => (
                <div className="card" key={f.id}>
                  <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                    <strong>{f.facility_name || f.treatment || f.facility}</strong>
                    <StatusPill status={f.status} />
                  </div>
                  <div style={{ fontSize: '0.85rem', color: 'var(--text-2)', marginTop: 4 }}>
                    {f.date} · {f.slot_time || f.time_slot}
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}
      </div>
    </AppShell>
  );
};

export const BookingConfirmationPage: React.FC = () => {
  const { id = '' } = useParams();
  const [booking, setBooking] = useState<any>(null);

  useEffect(() => {
    apiRequest(`/api/bookings/${encodeURIComponent(id)}`).then(setBooking).catch(() => {});
  }, [id]);

  return (
    <AppShell title="Digital Stay Pass">
      {!booking ? (
        <div className="card">Loading digital confirmation ticket...</div>
      ) : (
        <div className="card" style={{ maxWidth: 540, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 14, alignItems: 'center', textAlign: 'center' }}>
          <StatusPill status={booking.status} />
          <h1 style={{ margin: 0, fontSize: '2rem' }}>Booking #{booking.booking_no}</h1>
          <div style={{ color: 'var(--text-2)' }}>Room {booking.room_number} · {booking.room_type}</div>
          <div>{booking.check_in} → {booking.check_out}</div>
          {booking.qr_code && (
            <img src={booking.qr_code} alt="Booking Pass QR" style={{ width: 200, height: 200, borderRadius: 12, border: '1px solid var(--border)' }} />
          )}
          <div className="tabular" style={{ fontWeight: 700, fontSize: '1.35rem' }}>{formatInr(booking.total_price)}</div>
          <Link to="/my-bookings" className="btn btn-primary">View All My Bookings</Link>
        </div>
      )}
    </AppShell>
  );
};

export const GuestOrderTrackerPage: React.FC = () => {
  const { orderRef = 'active' } = useParams();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const [order, setOrder] = useState<any>(null);

  const load = () => apiRequest(`/api/dining/orders/${encodeURIComponent(orderRef)}`).then(setOrder).catch(() => {});
  useEffect(() => { load(); }, [orderRef]);

  const payBill = async () => {
    try {
      const res = await apiRequest<any>(`/api/dining/orders/${encodeURIComponent(order.id)}/pay`, { method: 'POST', body: { payment_method: 'upi' } });
      navigate(res.redirect_url || `/pay/${res.txn_id}/otp`, { state: { demoOtp: res.otp_code } });
    } catch (err: any) {
      pushToast(err?.message || 'Unable to initiate bill payment', 'error');
    }
  };

  return (
    <AppShell title="Live Kitchen Order">
      {!order ? (
        <div className="card">Loading order...</div>
      ) : (
        <div className="card" style={{ maxWidth: 620, display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
            <h1 style={{ margin: 0, fontSize: '1.8rem' }}>Order #{order.order_no}</h1>
            <StatusPill status={order.status} />
          </div>
          {order.delivery_otp && (
            <div className="card-muted" style={{ color: 'var(--teal)', fontWeight: 700 }}>
              Delivery Verification PIN: {order.delivery_otp}
            </div>
          )}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            {(order.items || []).map((i: any, idx: number) => (
              <div key={idx} style={{ display: 'flex', justifyContent: 'space-between' }}>
                <span>{i.qty}× {i.name}</span>
                <span className="tabular">{formatInr(i.line_total ?? i.price * i.qty)}</span>
              </div>
            ))}
          </div>
          <div style={{ borderTop: '1px solid var(--border)', paddingTop: 10, display: 'flex', justifyContent: 'space-between', fontWeight: 700, fontSize: '1.15rem' }}>
            <span>Grand Total</span>
            <span className="tabular">{formatInr(order.total)}</span>
          </div>
          {order.payment_status !== 'paid' && (
            <button type="button" className="btn btn-primary" onClick={payBill}>
              Settle Dining Bill Now
            </button>
          )}
        </div>
      )}
    </AppShell>
  );
};

export const GuestConciergePage: React.FC = () => {
  const { pushToast } = useToast();
  const [list, setList] = useState<any[]>([]);
  const [reqType, setReqType] = useState('Airport Chauffeur Transfer');
  const [roomNo, setRoomNo] = useState('101');
  const [notes, setNotes] = useState('');

  const load = () => apiRequest<any[]>('/api/concierge/requests').then(setList).catch(() => {});
  useEffect(() => { load(); }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/concierge/requests', {
        method: 'POST',
        body: { request_type: reqType, room_number: roomNo, notes },
      });
      pushToast(res.message || 'Concierge notified!', 'success');
      setNotes('');
      load();
    } catch (err: any) {
      pushToast(err?.message || 'Error submitting request', 'error');
    }
  };

  return (
    <AppShell title="Private Concierge">
      <div className="grid-2">
        <form onSubmit={submit} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <h2 style={{ margin: 0 }}>New Concierge Request</h2>
          <select className="select" value={reqType} onChange={(e) => setReqType(e.target.value)}>
            <option>Airport Chauffeur Transfer</option>
            <option>Heritage Candolim Guided Tour</option>
            <option>On-Call Luxury Physician</option>
            <option>Bespoke Celebration Setup</option>
          </select>
          <input className="input" value={roomNo} onChange={(e) => setRoomNo(e.target.value)} placeholder="Room Number" />
          <textarea className="textarea" rows={3} value={notes} onChange={(e) => setNotes(e.target.value)} placeholder="Flight time, preferences, special instructions..." />
          <button type="submit" className="btn btn-primary">Send to Chief Concierge</button>
        </form>

        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>My Requests</h2>
          {list.map((r) => (
            <div className="card-muted" key={r.id}>
              <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                <strong>{r.request_type}</strong>
                <StatusPill status={r.status} />
              </div>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)', marginTop: 4 }}>{r.notes}</div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const ServiceRequestPage: React.FC = () => {
  const { pushToast } = useToast();
  const [reqs, setReqs] = useState<any[]>([]);
  const [roomNo, setRoomNo] = useState('101');
  const [stype, setStype] = useState('cleaning');
  const [desc, setDesc] = useState('');

  const load = () => apiRequest<any[]>('/api/service-requests').then(setReqs).catch(() => {});
  useEffect(() => { load(); }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/services/request', {
        method: 'POST',
        body: { room_number: roomNo, service_type: stype, description: desc },
      });
      pushToast(res.message || 'Service request sent!', 'success');
      setDesc('');
      load();
    } catch (err: any) {
      pushToast(err?.message || 'Error sending request', 'error');
    }
  };

  return (
    <AppShell title="Housekeeping & Laundry Request">
      <div className="grid-2">
        <form onSubmit={submit} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <h2 style={{ margin: 0 }}>Request Room Service</h2>
          <input className="input" value={roomNo} onChange={(e) => setRoomNo(e.target.value)} placeholder="Room Number" />
          <select className="select" value={stype} onChange={(e) => setStype(e.target.value)}>
            <option value="cleaning">Room Turn-Down / Cleaning</option>
            <option value="laundry">Express Laundry Pickup</option>
            <option value="amenities">Extra Linen / Pillow Menu</option>
          </select>
          <textarea className="textarea" rows={3} value={desc} onChange={(e) => setDesc(e.target.value)} placeholder="Any specific instructions..." />
          <button type="submit" className="btn btn-primary">Dispatch Staff</button>
        </form>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Recent Requests</h2>
          {reqs.map((r) => (
            <div key={r.id} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <div>
                <strong>{r.service_type} · Room {r.room_number}</strong>
                <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{r.description}</div>
              </div>
              <StatusPill status={r.status} />
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const GuestLoyaltyPage: React.FC = () => {
  const { pushToast } = useToast();
  const [info, setInfo] = useState<any>({ points: 0, tier: 'Silver' });
  const load = () => apiRequest('/api/crm/loyalty').then(setInfo).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Loyalty Rewards">
      <div className="card" style={{ maxWidth: 560, display: 'flex', flexDirection: 'column', gap: 14 }}>
        <span className="pill pill-teal" style={{ alignSelf: 'flex-start' }}>{info.tier} Tier</span>
        <div className="kpi-value">{info.points} Points</div>
        <p style={{ margin: 0, color: 'var(--text-2)' }}>Redeem 500 points for complimentary airport transfer or royal spa credit.</p>
        <button
          type="button"
          className="btn btn-primary"
          onClick={async () => {
            try {
              const res = await apiRequest<any>('/api/crm/loyalty/redeem', { method: 'POST', body: { points: 500 } });
              pushToast(res.message, 'success');
              load();
            } catch (err: any) {
              pushToast(err?.message || 'Unable to redeem', 'error');
            }
          }}
        >
          Redeem 500 Points
        </button>
      </div>
    </AppShell>
  );
};

export const AccountPage: React.FC = () => {
  const { refresh } = useAuth();
  const { pushToast } = useToast();
  const [form, setForm] = useState<any>({ name: '', phone: '', city: '', dietary_preference: '' });

  useEffect(() => {
    apiRequest<any>('/api/user/profile').then((u) => setForm(u || {})).catch(() => {});
  }, []);

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/user/profile', { method: 'PUT', body: form });
      await refresh();
      pushToast(res.message || 'Profile saved!', 'success');
    } catch (err: any) {
      pushToast(err?.message || 'Update failed', 'error');
    }
  };

  return (
    <AppShell title="My Account">
      <form onSubmit={save} className="card" style={{ maxWidth: 560, display: 'flex', flexDirection: 'column', gap: 12 }}>
        <h1 style={{ margin: 0, fontSize: '1.8rem' }}>Profile & Preferences</h1>
        <div className="form-field">
          <label className="form-label">Full Name</label>
          <input className="input" value={form.name || ''} onChange={(e) => setForm({ ...form, name: e.target.value })} />
        </div>
        <div className="form-field">
          <label className="form-label">Mobile Phone</label>
          <input className="input" value={form.phone || ''} onChange={(e) => setForm({ ...form, phone: e.target.value })} />
        </div>
        <div className="form-field">
          <label className="form-label">City</label>
          <input className="input" value={form.city || ''} onChange={(e) => setForm({ ...form, city: e.target.value })} />
        </div>
        <div className="form-field">
          <label className="form-label">Dietary Preference</label>
          <input className="input" value={form.dietary_preference || ''} onChange={(e) => setForm({ ...form, dietary_preference: e.target.value })} placeholder="Vegetarian / Jain / No Nuts" />
        </div>
        <button type="submit" className="btn btn-primary">Save Changes</button>
      </form>
    </AppShell>
  );
};
