import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AlertTriangle, Calendar, Car, CheckCircle2, PhoneCall, Plus, ShieldAlert, Shirt, Truck, Utensils, Wrench } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { Modal } from '../components/Modal';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { useSync } from '../hooks/useSync';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export const KitchenMenuAvailabilityPage: React.FC = () => {
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [q, setQ] = useState('');

  const load = () => apiRequest<any[]>('/api/menu').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  const toggle86 = async (item: any) => {
    const nextAvail = !(item.available ?? item.is_available ?? true);
    try {
      await apiRequest(`/api/admin/menu/${encodeURIComponent(item.id)}`, {
        method: 'PATCH',
        body: { available: nextAvail, is_available: nextAvail },
      });
      pushToast(`${item.name} marked ${nextAvail ? 'Available' : '86 (Out of Stock)'}`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  const filtered = items.filter((i) => !q.trim() || (i.name || '').toLowerCase().includes(q.toLowerCase()));

  return (
    <AppShell title="Kitchen Menu 86 Control">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', flexWrap: 'wrap', gap: 8, justifyContent: 'space-between', alignItems: 'center' }}>
          <input className="input" style={{ flex: '1 1 220px' }} placeholder="Filter menu dishes..." value={q} onChange={(e) => setQ(e.target.value)} />
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/staff/proposals" className="btn btn-primary btn-sm">Propose New Recipe</Link>
            <Link to="/staff/kitchen" className="btn btn-secondary btn-sm">Back to Kitchen KDS</Link>
          </div>
        </div>
        <div className="grid-cards">
          {filtered.slice(0, 60).map((m) => {
            const avail = m.available !== false && m.is_available !== false;
            return (
              <div className="card" key={m.id || m.name} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
                <div style={{ minWidth: 0 }}>
                  <strong style={{ display: 'block', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{m.name}</strong>
                  <div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>{m.category} · {formatInr(m.price)}</div>
                </div>
                <button type="button" className={`btn btn-sm ${avail ? 'btn-secondary' : 'btn-danger'}`} onClick={() => toggle86(m)}>
                  {avail ? 'In Stock' : '86 Out'}
                </button>
              </div>
            );
          })}
        </div>
      </div>
    </AppShell>
  );
};

export const RoomServiceQueuePage: React.FC = () => {
  const { role } = useAuth();
  const { pushToast } = useToast();
  const [orders, setOrders] = useState<any[]>([]);
  const [deliverTarget, setDeliverTarget] = useState<any>(null);
  const [otpInput, setOtpInput] = useState('');

  const isMgr = ['admin', 'super_admin', 'manager'].includes(role.toLowerCase());
  const load = () => apiRequest<any[]>('/api/orders').then(setOrders).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['kitchen', 'pos'], () => load());

  const updateOrder = async (id: string, status: string, delivery_otp?: string) => {
    try {
      await apiRequest(`/api/orders/${encodeURIComponent(id)}/status`, {
        method: 'POST',
        body: { status, delivery_otp },
      });
      pushToast(`Order updated to ${status}`, 'success');
      setDeliverTarget(null);
      setOtpInput('');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Room Service Dispatch">
      <div className="grid-cards">
        {orders.map((o) => (
          <div className="card" key={o.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <strong>#{o.order_no} · {o.room_number ? `Room ${o.room_number}` : `Table ${o.table_number}`}</strong>
              <StatusPill status={o.status} />
            </div>
            <div style={{ fontSize: '0.85rem', color: 'var(--text-2)' }}>
              {(o.items || []).map((i: any) => `${i.qty}× ${i.name}`).join(', ')}
            </div>
            <div className="tabular" style={{ fontWeight: 700 }}>{formatInr(o.total)} · {o.payment_method}</div>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              {o.status === 'ready' && (
                <button className="btn btn-secondary btn-sm" onClick={() => updateOrder(o.id, 'delivering')}>Pick Up & Deliver</button>
              )}
              {['ready', 'delivering'].includes(o.status) && (
                <button className="btn btn-primary btn-sm" onClick={() => { setDeliverTarget(o); setOtpInput(''); }}>Confirm Handoff (OTP)</button>
              )}
            </div>
          </div>
        ))}
      </div>

      <Modal open={Boolean(deliverTarget)} title={`Verify Delivery · #${deliverTarget?.order_no}`} onClose={() => setDeliverTarget(null)}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            updateOrder(deliverTarget.id, 'delivered', otpInput);
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 12 }}
        >
          <p style={{ margin: 0, fontSize: '0.88rem', color: 'var(--text-2)' }}>
            Ask the guest for their 6-digit delivery PIN{isMgr ? ' (or leave blank for Manager override)' : ''}.
          </p>
          <input
            className="input"
            required={!isMgr}
            maxLength={6}
            placeholder="6-digit Guest PIN"
            value={otpInput}
            onChange={(e) => setOtpInput(e.target.value)}
          />
          <button type="submit" className="btn btn-primary">Complete Delivery & Post Folio</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const KitchenInventoryPage: React.FC = () => {
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [openAdd, setOpenAdd] = useState(false);
  const [form, setForm] = useState({ name: '', category: 'Grains', stock: 25, unit: 'kg', reorder_level: 10 });

  const load = () => apiRequest<any[]>('/api/dining/inventory').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  const addItem = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await apiRequest('/api/dining/inventory', { method: 'POST', body: form });
      pushToast('Inventory stock saved!', 'success');
      setOpenAdd(false);
      setForm({ name: '', category: 'Grains', stock: 25, unit: 'kg', reorder_level: 10 });
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Kitchen Inventory">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <strong>Pantry & Cold Storage</strong>
            <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>Items below reorder threshold trigger low-stock alerts.</div>
          </div>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => setOpenAdd(true)}>
            <Plus size={15} /> Add Stock Item
          </button>
        </div>

        <ResponsiveDataView<any>
          rows={items}
          mobileTitle={(i) => i.name}
          mobileSubtitle={(i) => i.category}
          columns={[
            { key: 'name', header: 'Ingredient', render: (i) => i.name },
            { key: 'cat', header: 'Category', render: (i) => i.category },
            { key: 'stk', header: 'Stock', render: (i) => <strong className="tabular">{i.stock} {i.unit}</strong> },
            { key: 'min', header: 'Reorder At', render: (i) => `${i.reorder_level} ${i.unit}` },
            { key: 'st', header: 'Alert', render: (i) => <StatusPill status={Number(i.stock) <= Number(i.reorder_level) ? 'low_stock' : 'active'} label={Number(i.stock) <= Number(i.reorder_level) ? 'Low Stock' : 'Healthy'} /> },
          ]}
        />
      </div>

      <Modal open={openAdd} title="Add Kitchen Stock" onClose={() => setOpenAdd(false)}>
        <form onSubmit={addItem} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <input className="input" required placeholder="Ingredient Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <input className="input" placeholder="Category" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} />
          <input className="input" type="number" required value={form.stock} onChange={(e) => setForm({ ...form, stock: Number(e.target.value) })} />
          <input className="input" placeholder="Unit (kg / liters / pcs)" value={form.unit} onChange={(e) => setForm({ ...form, unit: e.target.value })} />
          <input className="input" type="number" value={form.reorder_level} onChange={(e) => setForm({ ...form, reorder_level: Number(e.target.value) })} />
          <button type="submit" className="btn btn-primary">Save Stock Entry</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const LaundryPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [tasks, setTasks] = useState<any[]>([]);
  const [openAdd, setOpenAdd] = useState(false);
  const [roomGuest, setRoomGuest] = useState('');
  const [itemText, setItemText] = useState('Formal Shirt Press ×2');

  const load = () => apiRequest<any[]>('/api/laundry/tasks').then(setTasks).catch(() => {});
  useEffect(() => { load(); }, []);

  const advance = async (id: string, status: string) => {
    await apiRequest(`/api/laundry/tasks/${encodeURIComponent(id)}`, { method: 'PATCH', body: { status } });
    pushToast(`Laundry batch → ${status}`, 'success');
    load();
  };

  const createBatch = async (e: React.FormEvent) => {
    e.preventDefault();
    await apiRequest('/api/laundry/tasks', {
      method: 'POST',
      body: { room_guest: roomGuest, items: [{ name: itemText, qty: 1 }], status: 'received' },
    });
    pushToast('Laundry batch created', 'success');
    setOpenAdd(false);
    setRoomGuest('');
    load();
  };

  return (
    <AppShell title="Laundry Operations">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <Shirt size={18} color="var(--teal)" />
            <strong>Valet Garment & Linen Cycle</strong>
          </div>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => setOpenAdd(true)}>
            <Plus size={15} /> Log Laundry Batch
          </button>
        </div>

        <div className="grid-cards">
          {tasks.map((t) => (
            <div className="card" key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <strong>{t.room_guest}</strong>
                <StatusPill status={t.status} />
              </div>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>
                {(t.items || []).map((i: any) => `${i.qty || 1}× ${i.name}`).join(', ') || 'Laundry Batch'}
              </div>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {t.status !== 'washing' && t.status !== 'ready' && t.status !== 'delivered' && (
                  <button className="btn btn-secondary btn-sm" onClick={() => advance(t.id, 'washing')}>Start Wash</button>
                )}
                {t.status === 'washing' && (
                  <button className="btn btn-primary btn-sm" onClick={() => advance(t.id, 'ready')}>Mark Pressed & Ready</button>
                )}
                {t.status === 'ready' && (
                  <button className="btn btn-primary btn-sm" onClick={() => advance(t.id, 'delivered')}>Mark Delivered</button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>

      <Modal open={openAdd} title="New Laundry Batch" onClose={() => setOpenAdd(false)}>
        <form onSubmit={createBatch} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <input className="input" required placeholder="Room & Guest (e.g. Room 204)" value={roomGuest} onChange={(e) => setRoomGuest(e.target.value)} />
          <input className="input" required placeholder="Items summary" value={itemText} onChange={(e) => setItemText(e.target.value)} />
          <button type="submit" className="btn btn-primary">Create Laundry Ticket</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const LostFoundPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [itemName, setItemName] = useState('');
  const [loc, setLoc] = useState('');
  const [desc, setDesc] = useState('');

  const load = () => apiRequest<any[]>('/api/housekeeping/lost-found').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    await apiRequest('/api/housekeeping/lost-found', {
      method: 'POST',
      body: { item_name: itemName, location_found: loc, description: desc },
    });
    pushToast('Item registered in Lost & Found', 'success');
    setItemName('');
    setLoc('');
    setDesc('');
    load();
  };

  return (
    <AppShell title="Lost & Found Register">
      <div className="grid-2">
        <form onSubmit={submit} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Log Found Item</h2>
          <input className="input" required placeholder="Item Name (e.g. Ray-Ban Sunglasses)" value={itemName} onChange={(e) => setItemName(e.target.value)} />
          <input className="input" required placeholder="Location Found (e.g. Poolside Cabana 3)" value={loc} onChange={(e) => setLoc(e.target.value)} />
          <textarea className="textarea" rows={2} placeholder="Identifying notes..." value={desc} onChange={(e) => setDesc(e.target.value)} />
          <button type="submit" className="btn btn-primary">Register Item</button>
        </form>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Vault Inventory</h2>
          {items.length === 0 ? <div style={{ color: 'var(--text-2)' }}>No unclaimed items logged.</div> : items.map((i) => (
            <div key={i.id} className="card-muted">
              <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                <strong>{i.item_name}</strong>
                <StatusPill status={i.status || 'stored'} />
              </div>
              <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{i.location_found} · {i.description}</div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const LinenTrackerPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [items, setItems] = useState<any[]>([]);
  const [name, setName] = useState('');
  const [clean, setClean] = useState(50);

  const load = () => apiRequest<any[]>('/api/housekeeping/linen').then(setItems).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Linen Stock Tracker">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <form
          className="card"
          style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}
          onSubmit={async (e) => {
            e.preventDefault();
            await apiRequest('/api/housekeeping/linen', { method: 'POST', body: { name, clean, in_use: 0, laundry: 0 } });
            pushToast('Linen stock recorded', 'success');
            setName('');
            load();
          }}
        >
          <input className="input" style={{ flex: '1 1 200px' }} required placeholder="Linen Category" value={name} onChange={(e) => setName(e.target.value)} />
          <input className="input" style={{ width: 120 }} type="number" value={clean} onChange={(e) => setClean(Number(e.target.value))} />
          <button type="submit" className="btn btn-primary">Add Linen Batch</button>
        </form>
        <ResponsiveDataView<any>
          rows={items}
          mobileTitle={(l) => l.name}
          columns={[
            { key: 'name', header: 'Linen Type', render: (l) => l.name },
            { key: 'clean', header: 'Clean Vault', render: (l) => <span className="tabular">{l.clean}</span> },
            { key: 'use', header: 'In Rooms', render: (l) => <span className="tabular">{l.in_use}</span> },
            { key: 'lnd', header: 'In Laundry', render: (l) => <span className="tabular">{l.laundry}</span> },
          ]}
        />
      </div>
    </AppShell>
  );
};

export const MaintenanceExtrasPage: React.FC = () => {
  const { pushToast } = useToast();
  const [preventive, setPreventive] = useState<any[]>([]);
  const [assets, setAssets] = useState<any[]>([]);
  const [openAdd, setOpenAdd] = useState(false);
  const [form, setForm] = useState({ asset_id: '', name: '', location: '', serial: '' });

  const load = () => {
    apiRequest<any[]>('/api/maintenance/preventive').then(setPreventive).catch(() => {});
    apiRequest<any[]>('/api/maintenance/assets').then(setAssets).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Preventive & Asset Register">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <section style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Wrench size={18} /> Preventive Maintenance Schedule</h2>
          <ResponsiveDataView<any>
            rows={preventive}
            mobileTitle={(p) => p.system}
            mobileSubtitle={(p) => `${p.frequency} · Next ${p.next_due}`}
            columns={[
              { key: 'sys', header: 'System', render: (p) => p.system },
              { key: 'freq', header: 'Frequency', render: (p) => p.frequency },
              { key: 'due', header: 'Next Due', render: (p) => p.next_due },
              { key: 'lead', header: 'Lead', render: (p) => p.assigned_lead },
              { key: 'st', header: 'Status', render: (p) => <StatusPill status={p.status} /> },
            ]}
          />
        </section>

        <section style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <h2 style={{ margin: 0 }}>Critical Property Assets</h2>
            <button type="button" className="btn btn-primary btn-sm" onClick={() => setOpenAdd(true)}><Plus size={14} /> Register Asset</button>
          </div>
          <ResponsiveDataView<any>
            rows={assets}
            mobileTitle={(a) => `${a.asset_id || ''} · ${a.name}`}
            mobileSubtitle={(a) => a.location}
            columns={[
              { key: 'id', header: 'Asset ID', render: (a) => a.asset_id || a.id },
              { key: 'name', header: 'Equipment', render: (a) => a.name },
              { key: 'loc', header: 'Location', render: (a) => a.location },
              { key: 'ser', header: 'Serial', render: (a) => a.serial },
            ]}
          />
        </section>
      </div>

      <Modal open={openAdd} title="Register Engineering Asset" onClose={() => setOpenAdd(false)}>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            await apiRequest('/api/maintenance/assets', { method: 'POST', body: form });
            pushToast('Asset saved', 'success');
            setOpenAdd(false);
            load();
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
        >
          <input className="input" required placeholder="Asset ID (e.g. AST-004)" value={form.asset_id} onChange={(e) => setForm({ ...form, asset_id: e.target.value })} />
          <input className="input" required placeholder="Equipment Name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
          <input className="input" required placeholder="Location" value={form.location} onChange={(e) => setForm({ ...form, location: e.target.value })} />
          <input className="input" placeholder="Serial Number" value={form.serial} onChange={(e) => setForm({ ...form, serial: e.target.value })} />
          <button type="submit" className="btn btn-primary">Save Asset</button>
        </form>
      </Modal>
    </AppShell>
  );
};

export const SecurityExtrasPage: React.FC = () => {
  const { pushToast } = useToast();
  const [flags, setFlags] = useState<any[]>([]);
  const [visitors, setVisitors] = useState<any[]>([]);
  const [parking, setParking] = useState<any[]>([]);
  const [vName, setVName] = useState('');
  const [vRoom, setVRoom] = useState('');

  const load = () => {
    apiRequest<any[]>('/api/security/flags').then(setFlags).catch(() => {});
    apiRequest<any[]>('/api/security/visitors').then(setVisitors).catch(() => {});
    apiRequest<any[]>('/api/security/parking').then(setParking).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Gate, Visitors & Security Flags">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div className="grid-2">
          <form
            className="card"
            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/security/visitors', { method: 'POST', body: { visitor_name: vName, host_room: vRoom } });
              pushToast('Visitor checked in at gate', 'success');
              setVName('');
              setVRoom('');
              load();
            }}
          >
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><ShieldAlert size={18} /> Visitor Gate Log</h2>
            <input className="input" required placeholder="Visitor Full Name" value={vName} onChange={(e) => setVName(e.target.value)} />
            <input className="input" required placeholder="Host Room (e.g. Suite 103)" value={vRoom} onChange={(e) => setVRoom(e.target.value)} />
            <button type="submit" className="btn btn-primary">Record Visitor Entry</button>
          </form>

          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><AlertTriangle size={18} /> Verification Flags</h2>
            {flags.map((f, idx) => (
              <div key={idx} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <div><strong>{f.flag_type}</strong><div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>{f.room}</div></div>
                <StatusPill status={f.status} />
              </div>
            ))}
          </div>
        </div>

        <ResponsiveDataView<any>
          rows={visitors}
          mobileTitle={(v) => v.visitor_name}
          mobileSubtitle={(v) => `Visiting ${v.host_room}`}
          mobileActions={(v) => !v.out_time ? <button className="btn btn-secondary btn-sm" onClick={async () => { await apiRequest(`/api/security/visitors/${v.id}/checkout`, { method: 'POST' }); load(); }}>Check Out</button> : null}
          columns={[
            { key: 'name', header: 'Visitor', render: (v) => v.visitor_name },
            { key: 'room', header: 'Host Room', render: (v) => v.host_room },
            { key: 'in', header: 'In Time', render: (v) => (v.in_time || '').slice(11, 16) },
            { key: 'out', header: 'Out Time', render: (v) => v.out_time ? v.out_time.slice(11, 16) : <button className="btn btn-secondary btn-sm" onClick={async () => { await apiRequest(`/api/security/visitors/${v.id}/checkout`, { method: 'POST' }); load(); }}>Check Out</button> },
          ]}
        />

        <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Car size={18} /> Valet Parking Slots</h2>
          <div className="grid-kpis">
            {parking.map((p) => (
              <div key={p.slot_no} className="card">
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <strong>{p.slot_no}</strong>
                  <StatusPill status={p.status} />
                </div>
                <div style={{ fontSize: '0.82rem', color: 'var(--text-2)', marginTop: 4 }}>{p.type}</div>
                {p.vehicle_no && <div style={{ fontSize: '0.82rem', marginTop: 2 }}>{p.vehicle_no} ({p.room})</div>}
              </div>
            ))}
          </div>
        </section>
      </div>
    </AppShell>
  );
};

export const EmergencyBoardPage: React.FC = () => {
  const [contacts, setContacts] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>('/api/security/emergency').then(setContacts).catch(() => {});
  }, []);

  return (
    <AppShell title="Emergency & Safety">
      <div className="grid-cards">
        {contacts.map((c, idx) => (
          <div className="card" key={idx} style={{ borderLeft: '4px solid var(--bad)', display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
            <div>
              <strong>{c.department}</strong>
              <div style={{ fontSize: '1.05rem', fontWeight: 700, color: 'var(--bad)', marginTop: 4 }}>{c.number}</div>
            </div>
            <PhoneCall size={22} color="var(--bad)" />
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const ConciergeTransfersPage: React.FC = () => {
  const { pushToast } = useToast();
  const [transfers, setTransfers] = useState<any[]>([]);
  const [form, setForm] = useState({ guest: '', flight: '', pickup: 'GOI Airport', drop: 'Hotel Lobby', vehicle: 'Mercedes E-Class', time: '04:00 PM' });

  const load = () => apiRequest<any[]>('/api/concierge/transfers').then(setTransfers).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Airport Chauffeur Transfers">
      <div className="grid-2">
        <form
          className="card"
          style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
          onSubmit={async (e) => {
            e.preventDefault();
            await apiRequest('/api/concierge/transfers', { method: 'POST', body: form });
            pushToast('Chauffeur scheduled', 'success');
            load();
          }}
        >
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Truck size={18} /> Dispatch Transfer</h2>
          <input className="input" required placeholder="Guest Name" value={form.guest} onChange={(e) => setForm({ ...form, guest: e.target.value })} />
          <input className="input" placeholder="Flight No. (e.g. UK-855)" value={form.flight} onChange={(e) => setForm({ ...form, flight: e.target.value })} />
          <input className="input" placeholder="Pickup" value={form.pickup} onChange={(e) => setForm({ ...form, pickup: e.target.value })} />
          <input className="input" placeholder="Vehicle" value={form.vehicle} onChange={(e) => setForm({ ...form, vehicle: e.target.value })} />
          <button type="submit" className="btn btn-primary">Schedule Chauffeur</button>
        </form>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Fleet Schedule</h2>
          {transfers.map((t) => (
            <div key={t.id} className="card-muted">
              <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                <strong>{t.guest} ({t.flight || 'Private'})</strong>
                <StatusPill status={t.status} />
              </div>
              <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{t.pickup} → {t.drop} · {t.vehicle} at {t.time}</div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const EventsHubPage: React.FC = () => {
  const { pushToast } = useToast();
  const [events, setEvents] = useState<any[]>([]);
  const [enquiries, setEnquiries] = useState<any[]>([]);
  const [form, setForm] = useState({ hall_name: 'Grand Kohinoor Ballroom', event_type: 'Private Gala', event_date: '', guest_count: 80 });
  const [quoteTarget, setQuoteTarget] = useState<any>(null);
  const [quoteAmt, setQuoteAmt] = useState(150000);
  const [quoteNotes, setQuoteNotes] = useState('Includes sound, floral decor & custom three-course banquet.');

  const load = () => {
    apiRequest<any[]>('/api/events/calendar').then(setEvents).catch(() => {});
    apiRequest<any[]>('/api/events/enquiries').then(setEnquiries).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Events Calendar & Enquiries">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div className="grid-2">
          <form
            className="card"
            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/events/calendar', { method: 'POST', body: form });
              pushToast('Event scheduled on calendar!', 'success');
              load();
            }}
          >
            <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Calendar size={18} /> Schedule Venue Event</h2>
            <select className="select" value={form.hall_name} onChange={(e) => setForm({ ...form, hall_name: e.target.value })}>
              <option>Grand Kohinoor Ballroom</option>
              <option>Palm Lawn & Poolside Deck</option>
              <option>Sapphire Conference Suite</option>
            </select>
            <input className="input" required placeholder="Event Title" value={form.event_type} onChange={(e) => setForm({ ...form, event_type: e.target.value })} />
            <input className="input" required type="date" value={form.event_date} onChange={(e) => setForm({ ...form, event_date: e.target.value })} />
            <input className="input" type="number" value={form.guest_count} onChange={(e) => setForm({ ...form, guest_count: Number(e.target.value) })} />
            <button type="submit" className="btn btn-primary">Confirm Calendar Block</button>
          </form>

          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <h2 style={{ margin: 0 }}>Banquet Enquiries Inbox</h2>
            {enquiries.map((q) => (
              <div key={q.id} className="card-muted" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <strong>{q.event_type} ({q.guest_count} pax)</strong>
                  <StatusPill status={q.status} />
                </div>
                <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{q.hall_name} · {q.event_date} · {q.guest_name || q.user_email}</div>
                {q.status === 'enquiry' && (
                  <button type="button" className="btn btn-primary btn-sm" style={{ alignSelf: 'flex-start' }} onClick={() => setQuoteTarget(q)}>
                    <CheckCircle2 size={14} /> Send Quote Proposal
                  </button>
                )}
              </div>
            ))}
          </div>
        </div>

        <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0, display: 'flex', alignItems: 'center', gap: 8 }}><Utensils size={18} /> Scheduled Property Events</h2>
          <ResponsiveDataView<any>
            rows={events}
            mobileTitle={(e) => `${e.event_type} · ${e.hall}`}
            mobileSubtitle={(e) => `${e.date} · ${e.guests} pax`}
            columns={[
              { key: 'date', header: 'Date', render: (e) => e.date },
              { key: 'hall', header: 'Hall', render: (e) => e.hall },
              { key: 'type', header: 'Event', render: (e) => e.event_type },
              { key: 'pax', header: 'Guests', render: (e) => e.guests },
              { key: 'st', header: 'Status', render: (e) => <StatusPill status={e.status} /> },
            ]}
          />
        </section>
      </div>

      <Modal open={Boolean(quoteTarget)} title={`Proposal for ${quoteTarget?.event_type}`} onClose={() => setQuoteTarget(null)}>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            const res = await apiRequest<any>(`/api/events/enquiries/${encodeURIComponent(quoteTarget.id)}/respond`, {
              method: 'POST',
              body: { quote_amount: quoteAmt, notes: quoteNotes },
            });
            pushToast(res.message || 'Proposal sent!', 'success');
            setQuoteTarget(null);
            load();
          }}
          style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
        >
          <input className="input" type="number" required value={quoteAmt} onChange={(e) => setQuoteAmt(Number(e.target.value))} />
          <textarea className="textarea" rows={3} value={quoteNotes} onChange={(e) => setQuoteNotes(e.target.value)} />
          <button type="submit" className="btn btn-primary">Dispatch Client Proposal</button>
        </form>
      </Modal>
    </AppShell>
  );
};
