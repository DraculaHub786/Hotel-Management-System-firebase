import React, { useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { Building2, Check, Edit3, Plus, Shield, Tag, Trash2, UserCheck, X } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { sanitizeDecimalInput } from '../components/CatalogProposalSection';
import { ImagePickerField } from '../components/ImagePickerField';
import { Modal } from '../components/Modal';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { useSync } from '../hooks/useSync';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';
import { diningImageUrl, facilityImageUrl, roomImageUrl } from '../lib/media';

export const AdminAnalyticsPage: React.FC = () => {
  const [analytics, setAnalytics] = useState<any>({ total_revenue: 0, revenue_by_category: {}, room_count: 0, transaction_count: 0 });
  useEffect(() => {
    apiRequest('/api/admin/analytics').then(setAnalytics).catch(() => {});
  }, []);

  const cats = Object.entries(analytics.revenue_by_category || {}) as [string, number][];
  return (
    <AppShell title="Revenue Analytics & BI">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="grid-kpis">
          <div className="card"><div className="kpi-label">Settled Revenue</div><div className="kpi-value">{formatInr(analytics.total_revenue)}</div></div>
          <div className="card"><div className="kpi-label">Property Keys</div><div className="kpi-value">{analytics.room_count}</div></div>
          <div className="card"><div className="kpi-label">Transactions</div><div className="kpi-value">{analytics.transaction_count}</div></div>
        </div>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Revenue by Stream</h2>
          {cats.map(([cat, amt]) => (
            <div key={cat} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between' }}>
              <strong style={{ textTransform: 'capitalize' }}>{cat.replace(/_/g, ' ')}</strong>
              <strong className="tabular">{formatInr(amt)}</strong>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const AdminRoomsCrudPage: React.FC = () => {
  const { readOnly } = useAuth();
  const { pushToast } = useToast();
  const [rooms, setRooms] = useState<any[]>([]);
  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<any>(null);
  const [form, setForm] = useState({
    number: '',
    type: 'Deluxe Double',
    wing: 'Heritage Wing',
    price_per_night: '4000',
    capacity: '2',
    floor: '1',
    amenities: 'WiFi, AC, Smart TV, Coffee Bar',
    description: '',
    image: '',
    status: 'available',
  });

  const load = () => apiRequest<any[]>('/api/admin/rooms').then(setRooms).catch(() => {});
  useEffect(() => { load(); }, []);

  const openNew = () => {
    setEditing(null);
    setForm({
      number: '',
      type: 'Deluxe Double',
      wing: 'Heritage Wing',
      price_per_night: '4000',
      capacity: '2',
      floor: '1',
      amenities: 'WiFi, AC, Smart TV, Coffee Bar',
      description: '',
      image: '',
      status: 'available',
    });
    setModalOpen(true);
  };

  const openEdit = (r: any) => {
    setEditing(r);
    setForm({
      number: String(r.number || ''),
      type: r.type || 'Deluxe Double',
      wing: r.wing || 'Heritage Wing',
      price_per_night: String(r.price_per_night ?? r.price ?? 4000),
      capacity: String(r.capacity ?? 2),
      floor: String(r.floor ?? 1),
      amenities: Array.isArray(r.amenities) ? r.amenities.join(', ') : String(r.amenities || 'WiFi, AC, Smart TV'),
      description: r.description || '',
      image: r.image || r.image_url || '',
      status: r.status || 'available',
    });
    setModalOpen(true);
  };

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const payload = {
        ...form,
        price_per_night: Number(form.price_per_night) || 0,
        capacity: Math.max(1, Number(form.capacity) || 2),
        floor: Math.max(1, Number(form.floor) || 1),
      };
      if (editing) {
        await apiRequest(`/api/admin/rooms/${encodeURIComponent(editing.id || editing.number)}`, { method: 'PATCH', body: payload });
        pushToast(`Room ${form.number} updated!`, 'success');
      } else {
        await apiRequest('/api/admin/rooms', { method: 'POST', body: payload });
        pushToast(`Room ${form.number} created!`, 'success');
      }
      setModalOpen(false);
      load();
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  const remove = async (r: any) => {
    if (!window.confirm(`Delete Room ${r.number}?`)) return;
    await apiRequest(`/api/admin/rooms/${encodeURIComponent(r.id || r.number)}`, { method: 'DELETE' });
    pushToast(`Room ${r.number} removed`, 'success');
    load();
  };

  return (
    <AppShell title="Rooms Inventory CRUD">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <strong>{rooms.length} Rooms Configured</strong>
            <div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>Add or update live rooms with rates, descriptions &amp; photography.</div>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/admin/proposals" className="btn btn-secondary btn-sm">Review Proposals</Link>
            <button type="button" className="btn btn-primary btn-sm" disabled={readOnly} onClick={openNew}><Plus size={15} /> Add Real Room</button>
          </div>
        </div>
        <ResponsiveDataView<any>
          rows={rooms}
          mobileTitle={(r) => `Room ${r.number} · ${r.type}`}
          mobileSubtitle={(r) => `${r.wing || `Floor ${r.floor ?? 1}`} · ${formatInr(r.price_per_night ?? r.price)}/night`}
          mobileActions={(r) => (
            <>
              <button className="btn btn-secondary btn-sm" onClick={() => openEdit(r)}><Edit3 size={14} /> Edit</button>
              <button className="btn btn-danger btn-sm" onClick={() => remove(r)}><Trash2 size={14} /> Delete</button>
            </>
          )}
          columns={[
            {
              key: 'img',
              header: 'Photo',
              hideOnMobileCard: true,
              render: (r) => (
                <img src={roomImageUrl(r)} alt={r.number} style={{ width: 52, height: 36, objectFit: 'cover', borderRadius: 8 }} />
              ),
            },
            { key: 'num', header: 'Room', render: (r) => <strong>#{r.number}</strong> },
            { key: 'type', header: 'Category & Wing', render: (r) => <span>{r.type} <span style={{ color: 'var(--text-3)', fontSize: '0.78rem' }}>· {r.wing || `Fl ${r.floor ?? 1}`}</span></span> },
            { key: 'rate', header: 'Nightly Rate', render: (r) => <span className="tabular">{formatInr(r.price_per_night ?? r.price)}</span> },
            { key: 'status', header: 'Status', render: (r) => <StatusPill status={r.status} /> },
            {
              key: 'act',
              header: 'Actions',
              hideOnMobileCard: true,
              render: (r) => (
                <div style={{ display: 'flex', gap: 6 }}>
                  <button className="btn btn-secondary btn-sm" onClick={() => openEdit(r)}>Edit</button>
                  <button className="btn btn-danger btn-sm" onClick={() => remove(r)}>Delete</button>
                </div>
              ),
            },
          ]}
        />
      </div>

      <Modal open={modalOpen} title={editing ? `Edit Room ${editing.number}` : 'Add Real Room'} onClose={() => setModalOpen(false)}>
        <form onSubmit={save} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {!editing && <input className="input" required placeholder="Room Number (e.g. 501)" value={form.number} onChange={(e) => setForm({ ...form, number: e.target.value })} />}
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <input className="input" required placeholder="Room Type (e.g. Royal Suite)" value={form.type} onChange={(e) => setForm({ ...form, type: e.target.value })} />
            <input className="input" placeholder="Wing (e.g. Skyline Wing)" value={form.wing} onChange={(e) => setForm({ ...form, wing: e.target.value })} />
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 8 }}>
            <input className="input" type="text" inputMode="decimal" required placeholder="Price (₹)" value={form.price_per_night} onChange={(e) => setForm({ ...form, price_per_night: sanitizeDecimalInput(e.target.value) })} />
            <input className="input" type="text" inputMode="numeric" placeholder="Capacity" value={form.capacity} onChange={(e) => setForm({ ...form, capacity: sanitizeDecimalInput(e.target.value).replace(/\./g, '') })} />
            <input className="input" type="text" inputMode="numeric" placeholder="Floor" value={form.floor} onChange={(e) => setForm({ ...form, floor: sanitizeDecimalInput(e.target.value).replace(/\./g, '') })} />
          </div>
          <textarea className="textarea" rows={2} placeholder="Room description & architectural highlights..." value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          <input className="input" placeholder="Amenities (comma-separated: WiFi, AC, Balcony)" value={form.amenities} onChange={(e) => setForm({ ...form, amenities: e.target.value })} />
          <select className="select" value={form.status} onChange={(e) => setForm({ ...form, status: e.target.value })}>
            <option value="available">Available</option>
            <option value="occupied">Occupied</option>
            <option value="cleaning">Cleaning</option>
            <option value="maintenance">Maintenance</option>
          </select>
          <ImagePickerField label="Room Photo (Attach or Paste URL)" value={form.image} onChange={(image) => setForm({ ...form, image })} />
          <button type="submit" className="btn btn-primary">{editing ? 'Save Changes' : 'Create Live Room'}</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const AdminMenuCrudPage: React.FC = () => {
  const { readOnly } = useAuth();
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [openModal, setOpenModal] = useState(false);
  const [editing, setEditing] = useState<any>(null);
  const [form, setForm] = useState({ name: '', category: 'Mains', price: '450', prep: '18 mins', is_veg: true, description: '', image: '' });

  const load = () => apiRequest<any[]>('/api/admin/menu').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  const openAdd = () => {
    setEditing(null);
    setForm({ name: '', category: 'Mains', price: '450', prep: '18 mins', is_veg: true, description: '', image: '' });
    setOpenModal(true);
  };

  const openEdit = (m: any) => {
    setEditing(m);
    setForm({
      name: m.name || '',
      category: m.category || 'Mains',
      price: String(m.price ?? 350),
      prep: m.prep || '18 mins',
      is_veg: Boolean(m.is_veg ?? true),
      description: m.description || m.desc || '',
      image: m.img || m.image_url || m.image || '',
    });
    setOpenModal(true);
  };

  const saveDish = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const payload = { ...form, price: Number(form.price) || 0 };
      if (editing) {
        await apiRequest(`/api/admin/menu/${encodeURIComponent(editing.id)}`, { method: 'PATCH', body: payload });
        pushToast(`${form.name} updated!`, 'success');
      } else {
        await apiRequest('/api/admin/menu', { method: 'POST', body: payload });
        pushToast(`${form.name} added to live menu!`, 'success');
      }
      setOpenModal(false);
      load();
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  const toggleAvail = async (m: any) => {
    const next = m.available === false ? true : false;
    await apiRequest(`/api/admin/menu/${encodeURIComponent(m.id)}`, { method: 'PATCH', body: { available: next } });
    load();
  };

  const remove = async (m: any) => {
    if (!window.confirm(`Delete ${m.name}?`)) return;
    await apiRequest(`/api/admin/menu/${encodeURIComponent(m.id)}`, { method: 'DELETE' });
    pushToast('Dish removed', 'success');
    load();
  };

  return (
    <AppShell title="Menu Catalog CRUD">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <strong>{items.length} Culinary Items</strong>
            <div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>Manage dishes with prices, descriptions &amp; photos or review Chef recipes.</div>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/admin/proposals" className="btn btn-secondary btn-sm">Chef Recipe Proposals</Link>
            <button type="button" className="btn btn-primary btn-sm" disabled={readOnly} onClick={openAdd}><Plus size={15} /> Add Live Dish</button>
          </div>
        </div>
        <ResponsiveDataView<any>
          rows={items.slice(0, 80)}
          mobileTitle={(m) => m.name}
          mobileSubtitle={(m) => `${m.category} · ${formatInr(m.price)}`}
          mobileActions={(m) => (
            <>
              <button className="btn btn-secondary btn-sm" onClick={() => openEdit(m)}>Edit</button>
              <button className="btn btn-secondary btn-sm" onClick={() => toggleAvail(m)}>{m.available === false ? 'Enable' : '86'}</button>
              <button className="btn btn-danger btn-sm" onClick={() => remove(m)}>Delete</button>
            </>
          )}
          columns={[
            {
              key: 'img',
              header: 'Photo',
              hideOnMobileCard: true,
              render: (m) => (
                <img src={diningImageUrl(m)} alt={m.name} style={{ width: 48, height: 36, objectFit: 'cover', borderRadius: 8 }} />
              ),
            },
            { key: 'name', header: 'Dish', render: (m) => m.name },
            { key: 'cat', header: 'Category', render: (m) => m.category },
            { key: 'price', header: 'Price', render: (m) => <span className="tabular">{formatInr(m.price)}</span> },
            { key: 'av', header: 'State', render: (m) => <StatusPill status={m.available === false ? 'out_of_order' : 'available'} label={m.available === false ? '86 Out' : 'Active'} /> },
            {
              key: 'act',
              header: 'Actions',
              hideOnMobileCard: true,
              render: (m) => (
                <div style={{ display: 'flex', gap: 6 }}>
                  <button className="btn btn-secondary btn-sm" onClick={() => openEdit(m)}>Edit</button>
                  <button className="btn btn-secondary btn-sm" onClick={() => toggleAvail(m)}>{m.available === false ? 'Enable' : '86'}</button>
                  <button className="btn btn-danger btn-sm" onClick={() => remove(m)}>Delete</button>
                </div>
              ),
            },
          ]}
        />
      </div>

      <Modal open={openModal} title={editing ? `Edit Dish · ${editing.name}` : 'Add Live Dish'} onClose={() => setOpenModal(false)}>
        <form onSubmit={saveDish} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <input className="input" required placeholder="Dish Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <select className="select" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })}>
              <option>Starters</option><option>Mains</option><option>Desserts</option><option>Beverages</option><option>Snacks</option>
            </select>
            <input className="input" type="text" inputMode="decimal" required placeholder="Price (₹)" value={form.price} onChange={(e) => setForm({ ...form, price: sanitizeDecimalInput(e.target.value) })} />
          </div>
          <div style={{ display: 'flex', gap: 12, alignItems: 'center', flexWrap: 'wrap' }}>
            <input className="input" style={{ flex: '1 1 120px' }} placeholder="Prep Time (e.g. 18 mins)" value={form.prep} onChange={(e) => setForm({ ...form, prep: e.target.value })} />
            <label style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <input type="checkbox" checked={form.is_veg} onChange={(e) => setForm({ ...form, is_veg: e.target.checked })} /> Pure Vegetarian
            </label>
          </div>
          <textarea className="textarea" rows={2} placeholder="Dish description & tasting notes..." value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          <ImagePickerField label="Dish Photo (Attach or Paste URL)" value={form.image} onChange={(image) => setForm({ ...form, image })} />
          <button type="submit" className="btn btn-primary">{editing ? 'Save Dish Changes' : 'Create Live Menu Item'}</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const AdminFacilitiesCrudPage: React.FC = () => {
  const { readOnly } = useAuth();
  const { pushToast } = useToast();
  const [facs, setFacs] = useState<any[]>([]);
  const [promos, setPromos] = useState<any[]>([]);
  const [openModal, setOpenModal] = useState(false);
  const [editing, setEditing] = useState<any>(null);
  const [form, setForm] = useState({
    name: '',
    category: 'Ayurvedic Spa & Wellness',
    price: '1500',
    duration: '60 mins',
    location: 'Floor 3, Wellness Wing',
    slots: '09:00 AM, 11:30 AM, 02:30 PM, 05:30 PM',
    description: '',
    image: '',
  });
  const [promoCode, setPromoCode] = useState('');
  const [promoDisc, setPromoDisc] = useState('10');

  const load = () => {
    apiRequest<any[]>('/api/admin/facilities').then(setFacs).catch(() => {});
    apiRequest<any[]>('/api/admin/promo-codes').then(setPromos).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  const openAdd = () => {
    setEditing(null);
    setForm({
      name: '',
      category: 'Ayurvedic Spa & Wellness',
      price: '1500',
      duration: '60 mins',
      location: 'Floor 3, Wellness Wing',
      slots: '09:00 AM, 11:30 AM, 02:30 PM, 05:30 PM',
      description: '',
      image: '',
    });
    setOpenModal(true);
  };

  const openEdit = (f: any) => {
    setEditing(f);
    setForm({
      name: f.name || '',
      category: f.category || 'Ayurvedic Spa & Wellness',
      price: String(f.price ?? 0),
      duration: f.duration || '60 mins',
      location: f.location || 'Floor 3, Wellness Wing',
      slots: Array.isArray(f.slots) ? f.slots.join(', ') : String(f.slots || '10:00 AM, 02:00 PM'),
      description: f.description || f.desc || '',
      image: f.image || f.image_url || '',
    });
    setOpenModal(true);
  };

  const saveFac = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const payload = { ...form, price: Number(form.price) || 0 };
      if (editing) {
        await apiRequest(`/api/admin/facilities/${encodeURIComponent(editing.id)}`, { method: 'PATCH', body: payload });
        pushToast(`${form.name} updated!`, 'success');
      } else {
        await apiRequest('/api/admin/facilities', { method: 'POST', body: payload });
        pushToast('Facility created!', 'success');
      }
      setOpenModal(false);
      load();
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  return (
    <AppShell title="Spa, Features & Promo Codes">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <strong>{facs.length} Property Spa &amp; Feature Experiences</strong>
            <div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>Add or customize wellness, pool, gym &amp; resort features with photos.</div>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/admin/proposals" className="btn btn-secondary btn-sm">Spa Proposals</Link>
            <button type="button" className="btn btn-primary btn-sm" disabled={readOnly} onClick={openAdd}><Plus size={15} /> Add Spa / Feature</button>
          </div>
        </div>

        <div className="grid-cards">
          {facs.map((f) => (
            <div className="card" key={f.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
                <img src={facilityImageUrl(f)} alt={f.name} style={{ width: 62, height: 48, objectFit: 'cover', borderRadius: 10, flexShrink: 0 }} />
                <div style={{ minWidth: 0, flex: 1 }}>
                  <strong style={{ display: 'block', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{f.name}</strong>
                  <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{f.category} · {f.price ? formatInr(f.price) : 'Complimentary'}</div>
                </div>
              </div>
              {f.description && (
                <div style={{ fontSize: '0.8rem', color: 'var(--text-3)' }}>{f.description}</div>
              )}
              <div style={{ display: 'flex', gap: 6, justifyContent: 'flex-end' }}>
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => openEdit(f)}>Edit</button>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={async () => {
                    await apiRequest(`/api/admin/facilities/${encodeURIComponent(f.id)}`, { method: 'DELETE' });
                    pushToast('Facility deleted', 'success');
                    load();
                  }}
                >
                  Delete
                </button>
              </div>
            </div>
          ))}
        </div>

        <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Tag size={18} /> Promo Codes & Seasonal Offers</h2>
          <form
            style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/admin/promo-codes', { method: 'POST', body: { code: promoCode.toUpperCase(), discount_pct: Number(promoDisc) || 10, active: true } });
              pushToast('Promo code added', 'success');
              setPromoCode('');
              load();
            }}
          >
            <input className="input" style={{ flex: '1 1 160px' }} required placeholder="CODE (e.g. GOA20)" value={promoCode} onChange={(e) => setPromoCode(e.target.value)} />
            <input className="input" style={{ width: 120 }} type="text" inputMode="numeric" value={promoDisc} onChange={(e) => setPromoDisc(sanitizeDecimalInput(e.target.value).replace(/\./g, ''))} />
            <button type="submit" className="btn btn-primary" disabled={readOnly}>Create Promo</button>
          </form>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            {promos.map((p, idx) => (
              <span key={idx} className="pill pill-teal">{p.code} · {p.discount_pct}% Off</span>
            ))}
          </div>
        </section>
      </div>

      <Modal open={openModal} title={editing ? `Edit Facility · ${editing.name}` : 'Add Real Spa / Feature'} onClose={() => setOpenModal(false)}>
        <form onSubmit={saveFac} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <input className="input" required placeholder="Facility / Service Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <input className="input" placeholder="Category (e.g. Ayurvedic Spa)" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} />
            <input className="input" type="text" inputMode="decimal" placeholder="Price (₹)" value={form.price} onChange={(e) => setForm({ ...form, price: sanitizeDecimalInput(e.target.value) })} />
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <input className="input" placeholder="Duration (e.g. 60 mins)" value={form.duration} onChange={(e) => setForm({ ...form, duration: e.target.value })} />
            <input className="input" placeholder="Location" value={form.location} onChange={(e) => setForm({ ...form, location: e.target.value })} />
          </div>
          <input className="input" placeholder="Time Slots (comma-separated)" value={form.slots} onChange={(e) => setForm({ ...form, slots: e.target.value })} />
          <textarea className="textarea" rows={2} placeholder="Description & benefits..." value={form.description} onChange={(e) => setForm({ ...form, description: e.target.value })} />
          <ImagePickerField label="Facility Photo (Attach or Paste URL)" value={form.image} onChange={(image) => setForm({ ...form, image })} />
          <button type="submit" className="btn btn-primary">{editing ? 'Save Feature Changes' : 'Create Live Feature'}</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const AdminCatalogProposalsPage: React.FC = () => {
  const { readOnly } = useAuth();
  const { pushToast } = useToast();
  const [proposals, setProposals] = useState<any[]>([]);
  const [filterStatus, setFilterStatus] = useState<'all' | 'pending' | 'approved' | 'rejected'>('pending');
  const [reviewTarget, setReviewTarget] = useState<any>(null);
  const [editPrice, setEditPrice] = useState<string>('0');
  const [editName, setEditName] = useState('');
  const [editDesc, setEditDesc] = useState('');
  const [adminNote, setAdminNote] = useState('');
  const [busy, setBusy] = useState(false);

  const load = () => {
    apiRequest<any[]>('/api/admin/proposals').then(setProposals).catch(() => {});
  };
  useEffect(() => { load(); }, []);
  useSync(['admin', 'proposals'], () => load());

  const openReview = (p: any) => {
    setReviewTarget(p);
    setEditName(p.name || '');
    setEditPrice(String(p.price ?? 0));
    setEditDesc(p.description || '');
    setAdminNote('');
  };

  const submitDecision = async (action: 'approve' | 'reject', target = reviewTarget) => {
    if (!target) return;
    setBusy(true);
    try {
      const payload =
        target.id === reviewTarget?.id
          ? { action, name: editName, price: Number(editPrice) || 0, description: editDesc, admin_note: adminNote }
          : { action, admin_note: '' };
      const res = await apiRequest<any>(`/api/admin/proposals/${encodeURIComponent(target.id)}/review`, {
        method: 'POST',
        body: payload,
      });
      pushToast(res.message || `Proposal ${action}d`, 'success');
      setReviewTarget(null);
      load();
    } catch (err: any) {
      pushToast(err?.message || 'Unable to review proposal', 'error');
    } finally {
      setBusy(false);
    }
  };

  const visible = proposals.filter((p) => filterStatus === 'all' || (p.status || 'pending') === filterStatus);
  const pendingCount = proposals.filter((p) => (p.status || 'pending') === 'pending').length;

  return (
    <AppShell title="Catalog Proposals & Approvals">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <strong>{pendingCount} Pending Chef Recipes, Spa Services &amp; Staff Proposals</strong>
            <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>
              Accepting a proposal immediately publishes the item (with price, description &amp; photo) to live guest catalogs.
            </div>
          </div>
          <div className="tabs-row">
            {(['pending', 'approved', 'rejected', 'all'] as const).map((st) => (
              <button key={st} type="button" className={`tab-chip${filterStatus === st ? ' active' : ''}`} onClick={() => setFilterStatus(st)}>
                <span style={{ textTransform: 'capitalize' }}>{st}</span>
              </button>
            ))}
          </div>
        </div>

        {visible.length === 0 ? (
          <div className="card">No {filterStatus === 'all' ? '' : filterStatus} catalog proposals right now.</div>
        ) : (
          <div className="grid-cards">
            {visible.map((p) => (
              <div className="card" key={p.id} style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between', gap: 12 }}>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  {p.image && (
                    <img
                      src={p.image}
                      alt={p.name}
                      style={{ width: '100%', height: 150, objectFit: 'cover', borderRadius: 12 }}
                    />
                  )}
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                    <span className="pill pill-teal" style={{ textTransform: 'capitalize' }}>{p.proposal_type}</span>
                    <StatusPill status={p.status || 'pending'} />
                  </div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', gap: 8 }}>
                    <strong style={{ fontSize: '1.05rem' }}>{p.name}</strong>
                    <strong className="tabular">{formatInr(p.price)}</strong>
                  </div>
                  <div style={{ fontSize: '0.78rem', color: 'var(--text-3)' }}>
                    By {p.submitted_by_name || p.submitted_by} ({p.submitted_role}) · {p.category}
                  </div>
                  {p.description && <p style={{ margin: 0, fontSize: '0.84rem', color: 'var(--text-2)' }}>{p.description}</p>}
                  {p.recipe_notes && (
                    <div className="card-muted" style={{ padding: 10, fontSize: '0.78rem', color: 'var(--text-2)' }}>
                      <strong>Recipe notes:</strong> {p.recipe_notes}
                    </div>
                  )}
                </div>

                {(p.status || 'pending') === 'pending' && (
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', paddingTop: 8, borderTop: '1px solid var(--border)' }}>
                    <button type="button" className="btn btn-primary btn-sm" disabled={readOnly} onClick={() => submitDecision('approve', p)}>
                      <Check size={14} /> Accept &amp; Publish
                    </button>
                    <button type="button" className="btn btn-secondary btn-sm" disabled={readOnly} onClick={() => openReview(p)}>
                      <Edit3 size={14} /> Edit &amp; Review
                    </button>
                    <button type="button" className="btn btn-danger btn-sm" disabled={readOnly} onClick={() => submitDecision('reject', p)}>
                      <X size={14} /> Reject
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      <Modal open={Boolean(reviewTarget)} title={`Review Proposal · ${reviewTarget?.name}`} onClose={() => setReviewTarget(null)}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="form-field">
            <label className="form-label">Published Name</label>
            <input className="input" value={editName} onChange={(e) => setEditName(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Published Price (₹)</label>
            <input className="input" type="text" inputMode="decimal" value={editPrice} onChange={(e) => setEditPrice(sanitizeDecimalInput(e.target.value))} />
          </div>
          <div className="form-field">
            <label className="form-label">Description</label>
            <textarea className="textarea" rows={2} value={editDesc} onChange={(e) => setEditDesc(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Admin Note (visible to staff)</label>
            <input className="input" placeholder="Approved for live menu / adjustment notes..." value={adminNote} onChange={(e) => setAdminNote(e.target.value)} />
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button type="button" className="btn btn-primary" disabled={busy} onClick={() => submitDecision('approve')}>
              Accept &amp; Publish to Live Catalog
            </button>
            <button type="button" className="btn btn-danger" disabled={busy} onClick={() => submitDecision('reject')}>
              Reject Proposal
            </button>
          </div>
        </div>
      </Modal>
    </AppShell>
  );
};

export const AdminAllBookingsPage: React.FC = () => {
  const [bookings, setBookings] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>('/api/admin/all-bookings').then(setBookings).catch(() => {});
  }, []);

  return (
    <AppShell title="All Property Bookings">
      <ResponsiveDataView<any>
        rows={bookings}
        mobileTitle={(b) => `#${b.booking_no} · Room ${b.room_number}`}
        mobileSubtitle={(b) => `${b.guest_name} · ${b.check_in} → ${b.check_out}`}
        mobileActions={(b) => <Link to={`/accounts/invoices/${b.id}`} className="btn btn-secondary btn-sm">Tax Invoice</Link>}
        columns={[
          { key: 'bno', header: 'Booking', render: (b) => `#${b.booking_no}` },
          { key: 'guest', header: 'Guest', render: (b) => b.guest_name },
          { key: 'room', header: 'Room', render: (b) => `Room ${b.room_number}` },
          { key: 'tot', header: 'Total', render: (b) => <span className="tabular">{formatInr(b.total_price)}</span> },
          { key: 'st', header: 'Status', render: (b) => <StatusPill status={b.status} /> },
          { key: 'inv', header: 'Invoice', hideOnMobileCard: true, render: (b) => <Link to={`/accounts/invoices/${b.id}`} className="btn btn-ghost btn-sm">Print</Link> },
        ]}
      />
    </AppShell>
  );
};

export const SuperAdminPortalExtras: React.FC = () => {
  const { refresh } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const [admins, setAdmins] = useState<any[]>([]);
  const [targetEmail, setTargetEmail] = useState('user@nur-e-haya.com');
  const [targetRole, setTargetRole] = useState('guest');

  useEffect(() => {
    apiRequest<any[]>('/api/super-admin/admins').then(setAdmins).catch(() => {});
  }, []);

  const impersonate = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/super-admin/impersonate', {
        method: 'POST',
        body: { target_user_email: targetEmail, target_role: targetRole },
      });
      await refresh();
      pushToast(res.message || 'Impersonation active', 'success');
      navigate('/dashboard');
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  return (
    <AppShell title="Super Admin Governance">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="grid-2">
          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Building2 size={18} /> Managed Properties</h2>
            <div className="card-muted">
              <strong>Nur-e-Haya Sanctuary & Spa (prop_1)</strong>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>Candolim Coast, Goa · 34 Active Keys · INR</div>
            </div>
          </div>

          <form onSubmit={impersonate} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><UserCheck size={18} /> Support Impersonation</h2>
            <input className="input" required type="email" value={targetEmail} onChange={(e) => setTargetEmail(e.target.value)} placeholder="Target user email" />
            <select className="select" value={targetRole} onChange={(e) => setTargetRole(e.target.value)}>
              <option value="guest">Guest</option>
              <option value="member">VIP Member</option>
              <option value="front_desk">Front Desk</option>
              <option value="manager">Manager</option>
              <option value="admin">Admin</option>
            </select>
            <button type="submit" className="btn btn-primary">Impersonate Session</button>
          </form>
        </div>

        <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Shield size={18} /> System Administrators</h2>
          <ResponsiveDataView<any>
            rows={admins}
            mobileTitle={(a) => a.name || a.email}
            mobileSubtitle={(a) => a.email}
            columns={[
              { key: 'name', header: 'Name', render: (a) => a.name },
              { key: 'email', header: 'Email', render: (a) => a.email },
              { key: 'role', header: 'Privilege', render: (a) => <StatusPill status={a.role} /> },
            ]}
          />
        </section>
      </div>
    </AppShell>
  );
};
