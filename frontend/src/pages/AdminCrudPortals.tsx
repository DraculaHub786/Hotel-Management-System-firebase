import React, { useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { Building2, Edit3, Plus, Shield, Tag, Trash2, UserCheck } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { Modal } from '../components/Modal';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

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
  const { pushToast } = useToast();
  const [rooms, setRooms] = useState<any[]>([]);
  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<any>(null);
  const [form, setForm] = useState({ number: '', type: 'Deluxe Double', price_per_night: 4000, capacity: 2, floor: 1, status: 'available' });

  const load = () => apiRequest<any[]>('/api/admin/rooms').then(setRooms).catch(() => {});
  useEffect(() => { load(); }, []);

  const openNew = () => {
    setEditing(null);
    setForm({ number: '', type: 'Deluxe Double', price_per_night: 4000, capacity: 2, floor: 1, status: 'available' });
    setModalOpen(true);
  };

  const openEdit = (r: any) => {
    setEditing(r);
    setForm({
      number: String(r.number || ''),
      type: r.type || 'Deluxe Double',
      price_per_night: Number(r.price_per_night ?? r.price ?? 4000),
      capacity: Number(r.capacity ?? 2),
      floor: Number(r.floor ?? 1),
      status: r.status || 'available',
    });
    setModalOpen(true);
  };

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      if (editing) {
        await apiRequest(`/api/admin/rooms/${encodeURIComponent(editing.id || editing.number)}`, { method: 'PATCH', body: form });
        pushToast(`Room ${form.number} updated!`, 'success');
      } else {
        await apiRequest('/api/admin/rooms', { method: 'POST', body: form });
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
          <strong>{rooms.length} Rooms Configured</strong>
          <button type="button" className="btn btn-primary btn-sm" onClick={openNew}><Plus size={15} /> Add Room</button>
        </div>
        <ResponsiveDataView<any>
          rows={rooms}
          mobileTitle={(r) => `Room ${r.number} · ${r.type}`}
          mobileSubtitle={(r) => `Floor ${r.floor ?? 1} · ${formatInr(r.price_per_night ?? r.price)}/night`}
          mobileActions={(r) => (
            <>
              <button className="btn btn-secondary btn-sm" onClick={() => openEdit(r)}><Edit3 size={14} /> Edit</button>
              <button className="btn btn-danger btn-sm" onClick={() => remove(r)}><Trash2 size={14} /> Delete</button>
            </>
          )}
          columns={[
            { key: 'num', header: 'Room', render: (r) => <strong>#{r.number}</strong> },
            { key: 'type', header: 'Category', render: (r) => r.type },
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

      <Modal open={modalOpen} title={editing ? `Edit Room ${editing.number}` : 'Add New Room'} onClose={() => setModalOpen(false)}>
        <form onSubmit={save} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {!editing && <input className="input" required placeholder="Room Number (e.g. 501)" value={form.number} onChange={(e) => setForm({ ...form, number: e.target.value })} />}
          <input className="input" required placeholder="Room Type" value={form.type} onChange={(e) => setForm({ ...form, type: e.target.value })} />
          <input className="input" type="number" required placeholder="Nightly Price (₹)" value={form.price_per_night} onChange={(e) => setForm({ ...form, price_per_night: Number(e.target.value) })} />
          <select className="select" value={form.status} onChange={(e) => setForm({ ...form, status: e.target.value })}>
            <option value="available">Available</option>
            <option value="occupied">Occupied</option>
            <option value="cleaning">Cleaning</option>
            <option value="maintenance">Maintenance</option>
          </select>
          <button type="submit" className="btn btn-primary">{editing ? 'Save Changes' : 'Create Room'}</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const AdminMenuCrudPage: React.FC = () => {
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [openAdd, setOpenAdd] = useState(false);
  const [form, setForm] = useState({ name: '', category: 'Mains', price: 450, is_veg: true, description: '' });

  const load = () => apiRequest<any[]>('/api/admin/menu').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    await apiRequest('/api/admin/menu', { method: 'POST', body: form });
    pushToast(`${form.name} added to menu!`, 'success');
    setOpenAdd(false);
    setForm({ name: '', category: 'Mains', price: 450, is_veg: true, description: '' });
    load();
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
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong>{items.length} Culinary Items</strong>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => setOpenAdd(true)}><Plus size={15} /> Add Dish</button>
        </div>
        <ResponsiveDataView<any>
          rows={items.slice(0, 80)}
          mobileTitle={(m) => m.name}
          mobileSubtitle={(m) => `${m.category} · ${formatInr(m.price)}`}
          mobileActions={(m) => (
            <>
              <button className="btn btn-secondary btn-sm" onClick={() => toggleAvail(m)}>{m.available === false ? 'Enable' : '86 Disable'}</button>
              <button className="btn btn-danger btn-sm" onClick={() => remove(m)}>Delete</button>
            </>
          )}
          columns={[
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
                  <button className="btn btn-secondary btn-sm" onClick={() => toggleAvail(m)}>{m.available === false ? 'Enable' : '86'}</button>
                  <button className="btn btn-danger btn-sm" onClick={() => remove(m)}>Delete</button>
                </div>
              ),
            },
          ]}
        />
      </div>

      <Modal open={openAdd} title="Add Menu Item" onClose={() => setOpenAdd(false)}>
        <form onSubmit={create} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <input className="input" required placeholder="Dish Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <select className="select" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })}>
            <option>Starters</option><option>Mains</option><option>Desserts</option><option>Beverages</option><option>Snacks</option>
          </select>
          <input className="input" type="number" required placeholder="Price (₹)" value={form.price} onChange={(e) => setForm({ ...form, price: Number(e.target.value) })} />
          <label style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <input type="checkbox" checked={form.is_veg} onChange={(e) => setForm({ ...form, is_veg: e.target.checked })} /> Pure Vegetarian
          </label>
          <button type="submit" className="btn btn-primary">Create Menu Item</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const AdminFacilitiesCrudPage: React.FC = () => {
  const { pushToast } = useToast();
  const [facs, setFacs] = useState<any[]>([]);
  const [promos, setPromos] = useState<any[]>([]);
  const [openAdd, setOpenAdd] = useState(false);
  const [form, setForm] = useState({ name: '', category: 'Wellness', price: 1500, description: '' });
  const [promoCode, setPromoCode] = useState('');
  const [promoDisc, setPromoDisc] = useState(10);

  const load = () => {
    apiRequest<any[]>('/api/admin/facilities').then(setFacs).catch(() => {});
    apiRequest<any[]>('/api/admin/promo-codes').then(setPromos).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Facilities & Promo Codes">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong>{facs.length} Property Facilities</strong>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => setOpenAdd(true)}><Plus size={15} /> Add Facility</button>
        </div>

        <div className="grid-cards">
          {facs.map((f) => (
            <div className="card" key={f.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
              <div>
                <strong>{f.name}</strong>
                <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{f.category} · {formatInr(f.price)}</div>
              </div>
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
          ))}
        </div>

        <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Tag size={18} /> Promo Codes & Seasonal Offers</h2>
          <form
            style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/admin/promo-codes', { method: 'POST', body: { code: promoCode.toUpperCase(), discount_pct: promoDisc, active: true } });
              pushToast('Promo code added', 'success');
              setPromoCode('');
              load();
            }}
          >
            <input className="input" style={{ flex: '1 1 160px' }} required placeholder="CODE (e.g. GOA20)" value={promoCode} onChange={(e) => setPromoCode(e.target.value)} />
            <input className="input" style={{ width: 120 }} type="number" min={1} max={80} value={promoDisc} onChange={(e) => setPromoDisc(Number(e.target.value))} />
            <button type="submit" className="btn btn-primary">Create Promo</button>
          </form>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            {promos.map((p, idx) => (
              <span key={idx} className="pill pill-teal">{p.code} · {p.discount_pct}% Off</span>
            ))}
          </div>
        </section>
      </div>

      <Modal open={openAdd} title="New Property Facility" onClose={() => setOpenAdd(false)}>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            await apiRequest('/api/admin/facilities', { method: 'POST', body: form });
            pushToast('Facility created!', 'success');
            setOpenAdd(false);
            load();
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
        >
          <input className="input" required placeholder="Facility Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <input className="input" placeholder="Category" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} />
          <input className="input" type="number" placeholder="Price (₹)" value={form.price} onChange={(e) => setForm({ ...form, price: Number(e.target.value) })} />
          <button type="submit" className="btn btn-primary">Create Facility</button>
        </form>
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
