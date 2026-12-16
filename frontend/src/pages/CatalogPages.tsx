import React, { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { Clock, Minus, Plus, Search, ShoppingBag, Sparkles, Utensils } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useCart } from '../context/CartContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';
import { diningImageUrl, facilityImageUrl, roomImageUrl, SPA_HERO_IMAGE } from '../lib/media';

export const RoomsPage: React.FC = () => {
  const { addItem, count: cartCount } = useCart();
  const { pushToast } = useToast();
  const navigate = useNavigate();

  const [rooms, setRooms] = useState<any[]>([]);
  const [loading, setLoading] = useState(true);
  const [checkIn, setCheckIn] = useState(() => new Date().toISOString().slice(0, 10));
  const [checkOut, setCheckOut] = useState(() => new Date(Date.now() + 86400000).toISOString().slice(0, 10));
  const [filterCat, setFilterCat] = useState('all');
  const [searchQ, setSearchQ] = useState('');

  const load = async (filterAvail = false) => {
    setLoading(true);
    try {
      const url = filterAvail
        ? `/api/rooms/available?check_in=${encodeURIComponent(checkIn)}&check_out=${encodeURIComponent(checkOut)}`
        : '/api/rooms';
      const data = await apiRequest<any[]>(url);
      setRooms(Array.isArray(data) ? data : []);
    } catch (err: any) {
      pushToast(err?.message || 'Failed to load rooms', 'error');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load(false);
  }, []);

  const filtered = useMemo(() => {
    const q = searchQ.trim().toLowerCase();
    return rooms.filter((r) => {
      const ty = (r.type || '').toLowerCase();
      const wing = (r.wing || 'Heritage Wing').toLowerCase();
      if (filterCat !== 'all') {
        if (filterCat === 'suites' && !ty.includes('suite')) return false;
        if (filterCat === 'luxury' && !ty.includes('luxury')) return false;
        if (filterCat === 'heritage' && !wing.includes('heritage') && !ty.includes('single') && !ty.includes('double')) return false;
        if (filterCat === 'royal' && !wing.includes('royal') && !ty.includes('suite')) return false;
      }
      if (q && !String(r.number || '').toLowerCase().includes(q) && !ty.includes(q) && !wing.includes(q)) return false;
      return true;
    });
  }, [rooms, filterCat, searchQ]);

  const handleReserve = (rm: any) => {
    const nights = Math.max(1, Math.round((new Date(checkOut).getTime() - new Date(checkIn).getTime()) / 86400000) || 1);
    const price = Number(rm.price_per_night ?? rm.price ?? 3500);
    addItem({
      id: rm.id || `room_${rm.number}`,
      type: 'room',
      name: `Room ${rm.number} — ${rm.type || 'Suite'}`,
      unit_price: price,
      qty: 1,
      nights,
      check_in: checkIn,
      check_out: checkOut,
    });
    pushToast(`Added Room ${rm.number} (${nights} night${nights > 1 ? 's' : ''}) to folio`, 'success');
    navigate('/cart');
  };

  return (
    <AppShell title="Rooms & Suites" publicLayout>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 'clamp(2rem, 4.5vw, 3rem)' }}>Rooms &amp; suites.</h1>
          <p style={{ margin: '6px 0 0', color: 'var(--text-2)', maxWidth: 520 }}>
            Every room is quiet by design. Choose a wing, pick your dates, reserve in a minute.
          </p>
        </div>

        {/* Filter & Search Bar matching screenshots/rooms_explore.png */}
        <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
          <div className="tabs-row">
            {[
              { id: 'all', label: 'All' },
              { id: 'heritage', label: 'Heritage' },
              { id: 'royal', label: 'Royal' },
              { id: 'luxury', label: 'Skyline' },
              { id: 'suites', label: 'Suites' },
            ].map((t) => (
              <button key={t.id} type="button" className={`tab-chip${filterCat === t.id ? ' active' : ''}`} onClick={() => setFilterCat(t.id)}>
                {t.label}
              </button>
            ))}
          </div>

          <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
            <div className="search-inline" style={{ width: 220 }}>
              <Search size={14} color="var(--text-3)" />
              <input value={searchQ} onChange={(e) => setSearchQ(e.target.value)} placeholder="Search suite, wing, room" />
            </div>
            <Link to="/cart" className="btn btn-secondary btn-sm">
              <ShoppingBag size={14} /> Cart <span className="pill pill-teal" style={{ padding: '2px 7px' }}>{cartCount}</span>
            </Link>
          </div>
        </div>

        {/* Compact Date Picker Row */}
        <div className="card" style={{ padding: '12px 14px', display: 'flex', flexWrap: 'wrap', gap: 10, alignItems: 'flex-end' }}>
          <div className="form-field" style={{ flex: '1 1 150px' }}>
            <label className="form-label">Check-In</label>
            <input className="input" type="date" value={checkIn} onChange={(e) => setCheckIn(e.target.value)} />
          </div>
          <div className="form-field" style={{ flex: '1 1 150px' }}>
            <label className="form-label">Check-Out</label>
            <input className="input" type="date" value={checkOut} onChange={(e) => setCheckOut(e.target.value)} />
          </div>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => load(true)}>Check Date Availability</button>
        </div>

        {loading ? (
          <div className="card">Loading rooms...</div>
        ) : (
          <div className="grid-cards">
            {filtered.map((rm) => {
              const price = Number(rm.price_per_night ?? rm.price ?? 3500);
              return (
                <div className="card" key={rm.id || rm.number} style={{ padding: 14, display: 'flex', flexDirection: 'column', gap: 12 }}>
                  <div style={{ position: 'relative' }}>
                    <img
                      src={roomImageUrl(rm.type)}
                      alt={`Room ${rm.number} — ${rm.type || 'Suite'}`}
                      className="room-photo"
                      loading="lazy"
                      onError={(e) => { (e.currentTarget as HTMLImageElement).src = '/static/images/default-room.png'; }}
                    />
                    <span style={{ position: 'absolute', top: 10, left: 10, background: 'rgba(21,15,12,0.82)', color: '#F1E8D8', fontSize: '0.74rem', fontWeight: 600, padding: '4px 10px', borderRadius: 999 }}>
                      Room {rm.number}
                    </span>
                  </div>

                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 8 }}>
                    <div>
                      <strong style={{ fontSize: '1.05rem' }}>{rm.type || 'Deluxe Room'}</strong>
                      <div style={{ color: 'var(--text-2)', fontSize: '0.82rem' }}>{rm.wing || `Floor ${rm.floor ?? 1}`}</div>
                    </div>
                    <div style={{ textAlign: 'right' }}>
                      <strong className="tabular" style={{ fontSize: '1.12rem' }}>{formatInr(price)}</strong>
                      <div style={{ fontSize: '0.74rem', color: 'var(--text-3)' }}>night</div>
                    </div>
                  </div>

                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, paddingTop: 6, borderTop: '1px solid var(--border)' }}>
                    <StatusPill status={rm.status || 'available'} />
                    <div style={{ display: 'flex', gap: 6 }}>
                      <Link to={`/rooms/${rm.id || rm.number}`} className="btn btn-secondary btn-sm">Details</Link>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => handleReserve(rm)}>Reserve</button>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </AppShell>
  );
};

export const RoomDetailPage: React.FC = () => {
  const { id = '' } = useParams();
  const { addItem } = useCart();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const [room, setRoom] = useState<any>(null);

  useEffect(() => {
    apiRequest(`/api/rooms/${encodeURIComponent(id)}`).then(setRoom).catch(() => setRoom(null));
  }, [id]);

  if (!room) {
    return (
      <AppShell title="Room Detail" publicLayout>
        <div className="card">Loading suite details...</div>
      </AppShell>
    );
  }

  const price = Number(room.price_per_night ?? room.price ?? 3500);
  return (
    <AppShell title={`Room ${room.number}`} publicLayout>
      <div className="card" style={{ maxWidth: 680, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
        <img
          src={roomImageUrl(room.type)}
          alt={`Room ${room.number}`}
          className="room-photo"
          onError={(e) => { (e.currentTarget as HTMLImageElement).src = '/static/images/default-room.png'; }}
        />
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
          <h1 style={{ margin: 0, fontSize: '1.9rem' }}>Room {room.number} — {room.type}</h1>
          <StatusPill status={room.status} />
        </div>
        <div className="tabular" style={{ fontSize: '1.45rem', fontWeight: 700, color: 'var(--teal)' }}>
          {formatInr(price)} <span style={{ fontSize: '0.85rem', fontWeight: 400, color: 'var(--text-2)' }}>/ night</span>
        </div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
          {(room.amenities || ['WiFi', 'AC', 'Smart TV', 'Minibar']).map((a: string) => (
            <span key={a} className="pill pill-neutral">{a}</span>
          ))}
        </div>
        <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => {
              addItem({ id: room.id, type: 'room', name: `Room ${room.number} — ${room.type}`, unit_price: price, qty: 1, nights: 1 });
              pushToast(`Room ${room.number} added to folio`, 'success');
              navigate('/cart');
            }}
          >
            Reserve Suite
          </button>
          <Link to="/rooms" className="btn btn-secondary">All Rooms</Link>
        </div>
      </div>
    </AppShell>
  );
};

export const MenuPage: React.FC<{ initialCategory?: string }> = ({ initialCategory = 'all' }) => {
  const { authenticated } = useAuth();
  const { addItem, count: cartCount } = useCart();
  const { pushToast } = useToast();
  const navigate = useNavigate();

  const [items, setItems] = useState<any[]>([]);
  const [cat, setCat] = useState(initialCategory);
  const [diet, setDiet] = useState<'all' | 'veg' | 'nonveg'>('all');
  const [q, setQ] = useState('');
  const [roomNo, setRoomNo] = useState('101');
  const [qtyMap, setQtyMap] = useState<Record<string, number>>({});

  useEffect(() => {
    apiRequest<any[]>('/api/menu').then(setItems).catch(() => setItems([]));
  }, []);

  const counts = useMemo(() => {
    const c = { all: items.length, starters: 0, mains: 0, desserts: 0, beverages: 0, snacks: 0 };
    for (const m of items) {
      const k = (m.category || '').toLowerCase();
      if (k === 'starters') c.starters++;
      else if (k === 'mains' || k === 'food') c.mains++;
      else if (k === 'desserts') c.desserts++;
      else if (k === 'beverages' || k === 'drinks') c.beverages++;
      else if (k === 'snacks') c.snacks++;
    }
    return c;
  }, [items]);

  const visible = useMemo(() => {
    const query = q.trim().toLowerCase();
    return items.filter((m) => {
      if (diet === 'veg' && !m.is_veg) return false;
      if (diet === 'nonveg' && m.is_veg) return false;
      const mc = (m.category || '').toLowerCase();
      if (cat === 'foods' && !['starters', 'mains', 'desserts', 'food'].includes(mc)) return false;
      if (cat === 'drinks' && !['beverages', 'drinks'].includes(mc)) return false;
      if (cat === 'snacks' && !['snacks', 'desserts'].includes(mc)) return false;
      if (!['all', 'foods', 'drinks', 'snacks'].includes(cat.toLowerCase()) && mc !== cat.toLowerCase()) return false;
      if (query && !(m.name || '').toLowerCase().includes(query) && !(m.desc || m.description || '').toLowerCase().includes(query)) return false;
      return true;
    });
  }, [items, cat, diet, q]);

  const orderNow = async (item: any) => {
    const qty = qtyMap[item.id || item.name] || 1;
    if (!authenticated) {
      addItem({ id: item.id || item.name, type: 'dining', name: item.name, unit_price: Number(item.price || 0), qty });
      pushToast(`Added ${qty}× ${item.name} to cart`, 'success');
      return;
    }
    try {
      const res = await apiRequest<any>('/api/orders', {
        method: 'POST',
        body: { room_number: roomNo, items: [{ id: item.id, name: item.name, qty }] },
      });
      pushToast(res.message || `Order #${res.order_no} sent to kitchen!`, 'success');
      navigate(`/dining/order/${res.order_id}`);
    } catch (err: any) {
      pushToast(err?.message || 'Unable to place order', 'error');
    }
  };

  return (
    <AppShell title="Dining" publicLayout>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h1 style={{ margin: 0, fontSize: 'clamp(2rem, 4.5vw, 3rem)' }}>Dining.</h1>
            <p style={{ margin: '6px 0 0', color: 'var(--text-2)' }}>
              Order to your room or reserve a table. Prepared fresh, tracked live.
            </p>
          </div>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            <input className="input" style={{ width: 110, minHeight: 38 }} value={roomNo} onChange={(e) => setRoomNo(e.target.value)} aria-label="Room number" placeholder="Room #" />
            <Link to="/cart" className="btn btn-primary btn-sm">
              <ShoppingBag size={14} /> Cart {cartCount}
            </Link>
          </div>
        </div>

        <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
          <div className="search-inline" style={{ width: 'min(360px, 100%)' }}>
            <Search size={14} color="var(--text-3)" />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search dishes and ingredients" />
          </div>

          <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            <div className="seg-pill">
              <button type="button" className={diet === 'all' ? 'active' : ''} onClick={() => setDiet('all')}>All</button>
              <button type="button" className={diet === 'veg' ? 'active' : ''} onClick={() => setDiet('veg')}>Veg</button>
              <button type="button" className={diet === 'nonveg' ? 'active' : ''} onClick={() => setDiet('nonveg')}>Non-veg</button>
            </div>
            <span className="pill pill-neutral">• {visible.length} dishes</span>
          </div>
        </div>

        <div className="tabs-row">
          {[
            { id: 'all', label: `All ${counts.all}` },
            { id: 'starters', label: `Starters ${counts.starters}` },
            { id: 'mains', label: `Mains ${counts.mains}` },
            { id: 'desserts', label: `Desserts ${counts.desserts}` },
            { id: 'beverages', label: `Drinks ${counts.beverages}` },
            { id: 'snacks', label: `Snacks ${counts.snacks}` },
          ].map((t) => (
            <button key={t.id} type="button" className={`tab-chip${cat === t.id ? ' active' : ''}`} onClick={() => setCat(t.id)}>
              {t.label}
            </button>
          ))}
        </div>

        <div className="grid-cards">
          {visible.slice(0, 60).map((m, idx) => {
            const key = m.id || m.name;
            const qty = qtyMap[key] || 1;
            return (
              <div className="card" key={key} style={{ padding: 14, display: 'flex', flexDirection: 'column', gap: 12, justifyContent: 'space-between' }}>
                <div>
                  <div style={{ position: 'relative', height: 170, borderRadius: 14, overflow: 'hidden', background: 'var(--surface-2)', marginBottom: 12 }}>
                    <img
                      src={diningImageUrl(m)}
                      alt={m.name}
                      loading={idx < 8 ? 'eager' : 'lazy'}
                      onError={(e) => {
                        const el = e.currentTarget as HTMLImageElement;
                        if (!el.dataset.fb) {
                          el.dataset.fb = '1';
                          el.src = '/static/images/dish-fallback.svg';
                        }
                      }}
                      style={{ width: '100%', height: '100%', objectFit: 'cover', display: 'block', filter: 'var(--img-filter)' }}
                    />
                    <span
                      style={{
                        position: 'absolute',
                        top: 10,
                        left: 10,
                        background: 'rgba(21,15,12,0.82)',
                        color: m.is_veg ? '#63C2B8' : '#E7A396',
                        fontSize: '0.73rem',
                        fontWeight: 600,
                        padding: '4px 10px',
                        borderRadius: 999,
                      }}
                    >
                      • {m.is_veg ? 'Veg' : 'Non-veg'}
                    </span>
                    <span
                      style={{
                        position: 'absolute',
                        top: 10,
                        right: 10,
                        background: 'rgba(21,15,12,0.82)',
                        color: '#F1E8D8',
                        fontSize: '0.73rem',
                        fontWeight: 600,
                        padding: '4px 10px',
                        borderRadius: 999,
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 4,
                      }}
                    >
                      <Clock size={12} /> {m.prep || '15 min'}
                    </span>
                  </div>

                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', gap: 10 }}>
                    <strong style={{ fontSize: '1.02rem' }}>{m.name}</strong>
                    <strong className="tabular">{formatInr(m.price)}</strong>
                  </div>
                  <div style={{ fontSize: '0.82rem', color: 'var(--text-2)', marginTop: 4 }}>
                    {m.desc || m.description || 'Prepared fresh by our chefs.'}
                  </div>
                </div>

                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                  <div className="seg-pill">
                    <button type="button" onClick={() => setQtyMap((p) => ({ ...p, [key]: Math.max(1, (p[key] || 1) - 1) }))} aria-label="Decrease quantity">
                      <Minus size={13} />
                    </button>
                    <span className="tabular" style={{ minWidth: 20, textAlign: 'center', fontWeight: 700, fontSize: '0.84rem' }}>{qty}</span>
                    <button type="button" onClick={() => setQtyMap((p) => ({ ...p, [key]: Math.min(25, (p[key] || 1) + 1) }))} aria-label="Increase quantity">
                      <Plus size={13} />
                    </button>
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() => {
                        addItem({ id: key, type: 'dining', name: m.name, unit_price: Number(m.price || 0), qty });
                        pushToast(`${qty}× ${m.name} added to cart`, 'success');
                      }}
                      aria-label={`Add ${m.name} to cart`}
                    >
                      <ShoppingBag size={15} />
                    </button>
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => orderNow(m)}>
                      <Utensils size={13} /> Order now
                    </button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </AppShell>
  );
};

export const FacilitiesPage: React.FC = () => {
  const [data, setData] = useState<any>({ sections: [], facilities: [] });
  const [cat, setCat] = useState('all');

  useEffect(() => {
    apiRequest<any>('/api/facilities').then(setData).catch(() => {});
  }, []);

  const list = (data.facilities || []).filter((f: any) =>
    cat === 'all' ? true : (f.category || '').toLowerCase().includes(cat),
  );

  return (
    <AppShell title="Spa & Wellness" publicLayout>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <section
          className="card"
          style={{
            position: 'relative',
            overflow: 'hidden',
            padding: 28,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          <img
            src={SPA_HERO_IMAGE}
            alt=""
            aria-hidden="true"
            onError={(e) => {
              const el = e.currentTarget as HTMLImageElement;
              if (!el.dataset.fb) {
                el.dataset.fb = '1';
                el.src = '/static/images/spa-fallback.svg';
              }
            }}
            style={{
              position: 'absolute',
              inset: 0,
              width: '100%',
              height: '100%',
              objectFit: 'cover',
              opacity: 0.22,
              pointerEvents: 'none',
            }}
          />
          <div style={{ position: 'relative', zIndex: 1, display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ fontSize: '0.82rem', color: 'var(--teal)', fontWeight: 600, display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <Sparkles size={14} /> The Royal Sanctuaries
            </div>
            <h1 style={{ margin: 0, fontSize: 'clamp(1.75rem, 4vw, 2.5rem)' }}>Spa, Wellness &amp; Exclusive Experiences</h1>
            <p style={{ margin: 0, color: 'var(--text-2)', maxWidth: 680 }}>
              Indulge in holistic Ayurvedic therapies, temperature-controlled rooftop infinity hydrotherapy, TechnoGym conditioning, and bespoke gatherings.
            </p>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10 }}>
              <Link to="/facilities/fac_spa_abhyanga" className="btn btn-primary btn-sm">Reserve Spa Slot</Link>
              <Link to="/my-bookings" className="btn btn-secondary btn-sm">My Activity &amp; Bookings</Link>
            </div>
          </div>
        </section>

        <div className="tabs-row">
          {[
            { id: 'all', label: `All Experiences (${(data.facilities || []).length})` },
            { id: 'spa', label: 'Ayurvedic Spa' },
            { id: 'pool', label: 'Pool & Cabanas' },
            { id: 'fitness', label: 'Fitness & Sauna' },
            { id: 'yoga', label: 'Yoga & Sound' },
            { id: 'salon', label: 'Salon & Grooming' },
          ].map((t) => (
            <button key={t.id} type="button" className={`tab-chip${cat === t.id ? ' active' : ''}`} onClick={() => setCat(t.id)}>
              {t.label}
            </button>
          ))}
        </div>

        <div className="grid-cards">
          {list.map((f: any, idx: number) => (
            <div className="card" key={f.id || f.name} style={{ padding: 14, display: 'flex', flexDirection: 'column', justifyContent: 'space-between', gap: 12 }}>
              <div>
                <div style={{ position: 'relative', height: 175, borderRadius: 14, overflow: 'hidden', background: 'var(--surface-2)', marginBottom: 12 }}>
                  <img
                    src={facilityImageUrl(f)}
                    alt={f.name}
                    loading={idx < 8 ? 'eager' : 'lazy'}
                    onError={(e) => {
                      const el = e.currentTarget as HTMLImageElement;
                      if (!el.dataset.fb) {
                        el.dataset.fb = '1';
                        el.src = '/static/images/spa-fallback.svg';
                      }
                    }}
                    style={{ width: '100%', height: '100%', objectFit: 'cover', display: 'block', filter: 'var(--img-filter)' }}
                  />
                  <span
                    style={{
                      position: 'absolute',
                      top: 10,
                      left: 10,
                      background: 'rgba(21,15,12,0.82)',
                      color: '#63C2B8',
                      fontSize: '0.73rem',
                      fontWeight: 600,
                      padding: '4px 10px',
                      borderRadius: 999,
                    }}
                  >
                    {f.category || 'Wellness'}
                  </span>
                  {f.duration && (
                    <span
                      style={{
                        position: 'absolute',
                        top: 10,
                        right: 10,
                        background: 'rgba(21,15,12,0.82)',
                        color: '#F1E8D8',
                        fontSize: '0.73rem',
                        fontWeight: 600,
                        padding: '4px 10px',
                        borderRadius: 999,
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 4,
                      }}
                    >
                      <Clock size={12} /> {f.duration}
                    </span>
                  )}
                </div>
                <h3 style={{ margin: '0 0 4px', fontSize: '1.12rem' }}>{f.name}</h3>
                <p style={{ margin: 0, fontSize: '0.84rem', color: 'var(--text-2)' }}>{f.description || f.desc || 'Curated luxury guest facility.'}</p>
              </div>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', paddingTop: 10, borderTop: '1px solid var(--border)' }}>
                <strong className="tabular">{f.price ? formatInr(f.price) : 'Complimentary'}</strong>
                <Link to={`/facilities/${f.id || 'fac_spa_abhyanga'}`} className="btn btn-primary btn-sm">Reserve Slot</Link>
              </div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const FacilityDetailPage: React.FC = () => {
  const { id = 'royal_spa' } = useParams();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const [fac, setFac] = useState<any>(null);
  const [date, setDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [slot, setSlot] = useState('10:00 AM');
  const [guests, setGuests] = useState(1);

  useEffect(() => {
    apiRequest(`/api/facilities/${encodeURIComponent(id)}`).then(setFac).catch(() => setFac({ name: id, slots: ['10:00 AM', '02:00 PM', '05:00 PM'] }));
  }, [id]);

  const book = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/facilities/book', {
        method: 'POST',
        body: {
          facility_id: id,
          facility_name: fac?.name || id,
          facility_type: fac?.category || 'spa',
          date,
          slot_time: slot,
          guests,
        },
      });
      pushToast(res.message || 'Session booked!', 'success');
      navigate('/my-bookings');
    } catch (err: any) {
      pushToast(err?.message || 'Please sign in to book facilities', 'error');
    }
  };

  return (
    <AppShell title={fac?.name || 'Facility Booking'} publicLayout>
      <div className="card" style={{ maxWidth: 620, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div style={{ height: 220, borderRadius: 14, overflow: 'hidden', background: 'var(--surface-2)' }}>
          <img
            src={facilityImageUrl(fac)}
            alt={fac?.name || 'Royal Sanctuary'}
            onError={(e) => {
              const el = e.currentTarget as HTMLImageElement;
              if (!el.dataset.fb) {
                el.dataset.fb = '1';
                el.src = '/static/images/spa-fallback.svg';
              }
            }}
            style={{ width: '100%', height: '100%', objectFit: 'cover', display: 'block', filter: 'var(--img-filter)' }}
          />
        </div>
        <h1 style={{ margin: 0, fontSize: '1.8rem' }}>{fac?.name || id}</h1>
        <p style={{ margin: 0, color: 'var(--text-2)' }}>{fac?.description || 'Schedule a private session with our sanctuary specialists.'}</p>
        <form onSubmit={book} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="form-field">
            <label className="form-label">Preferred Date</label>
            <input className="input" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Session Slot</label>
            <select className="select" value={slot} onChange={(e) => setSlot(e.target.value)}>
              {(fac?.slots || ['10:00 AM', '02:00 PM', '05:00 PM']).map((s: string) => (
                <option key={s} value={s}>{s}</option>
              ))}
            </select>
          </div>
          <div className="form-field">
            <label className="form-label">Guests</label>
            <input className="input" type="number" min={1} max={10} value={guests} onChange={(e) => setGuests(Number(e.target.value))} />
          </div>
          <button type="submit" className="btn btn-primary">Confirm Reservation</button>
        </form>
      </div>
    </AppShell>
  );
};
