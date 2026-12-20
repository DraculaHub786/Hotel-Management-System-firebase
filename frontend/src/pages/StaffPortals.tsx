import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AppShell } from '../components/AppShell';
import { CatalogProposalSection } from '../components/CatalogProposalSection';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useToast } from '../context/ToastContext';
import { useSync } from '../hooks/useSync';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export const FrontDeskPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [queue, setQueue] = useState<any>({ arrivals: [], departures: [], in_house: [] });
  const [rooms, setRooms] = useState<any[]>([]);
  const [tab, setTab] = useState<'board' | 'arrivals' | 'in_house'>('board');
  const [floorFilter, setFloorFilter] = useState<string>('all');
  const [statusFilter, setStatusFilter] = useState<string>('all');

  const load = () => {
    apiRequest('/api/front-desk/queue').then(setQueue).catch(() => {});
    apiRequest<any[]>('/api/front-desk/board').then(setRooms).catch(() => {});
  };
  useEffect(() => { load(); }, []);
  useSync(['front_desk', 'housekeeping'], () => load());

  const checkin = async (b: any) => {
    try {
      await apiRequest('/api/front-desk/checkin', { method: 'POST', body: { booking_id: b.id, room_number: b.room_number } });
      pushToast(`Checked in Room ${b.room_number}`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  const checkout = async (b: any) => {
    try {
      await apiRequest('/api/front-desk/checkout', { method: 'POST', body: { booking_id: b.id, room_number: b.room_number } });
      pushToast(`Checked out Room ${b.room_number} — Housekeeping dispatched`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  const markClean = async (rm: any) => {
    try {
      await apiRequest('/api/front-desk/mark-clean', { method: 'POST', body: { room_number: rm.number } });
      pushToast(`Room ${rm.number} ready`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  const floors = Array.from(new Set(rooms.map((r) => String(r.floor ?? Math.floor((Number(r.number) || 100) / 100))))).sort();
  const filteredRooms = rooms.filter((rm) => {
    const rmFloor = String(rm.floor ?? Math.floor((Number(rm.number) || 100) / 100));
    if (floorFilter !== 'all' && rmFloor !== floorFilter) return false;
    if (statusFilter !== 'all' && (rm.status || 'available') !== statusFilter) return false;
    return true;
  });

  const accentFor = (status?: string) => {
    const s = (status || 'available').toLowerCase();
    if (s === 'maintenance' || s === 'blocked') return 'var(--bad)';
    if (s === 'cleaning' || s === 'dirty') return 'var(--warn)';
    if (s === 'occupied') return 'var(--clay)';
    return 'var(--teal)';
  };

  const roomStateLabel = (status?: string) => {
    const s = (status || 'available').toLowerCase();
    if (s === 'maintenance' || s === 'blocked') return 'Under Maintenance';
    if (s === 'cleaning' || s === 'dirty') return 'Needs Cleaning';
    if (s === 'occupied') return 'Occupied (In-House)';
    return 'Vacant & Ready';
  };

  return (
    <AppShell title="Front Desk">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 12 }}>
          <h1 style={{ margin: 0, fontSize: 'clamp(1.45rem, 2.5vw, 1.9rem)' }}>Live Room Status Board</h1>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/manager/calendar" className="btn btn-secondary btn-sm">Tape Chart Matrix</Link>
            <button
              type="button"
              className={`btn btn-sm ${tab === 'board' ? 'btn-secondary' : 'btn-primary'}`}
              onClick={() => setTab((prev) => (prev === 'board' ? 'arrivals' : 'board'))}
            >
              {tab === 'board' ? 'Arrivals / Departures' : 'Room Status Board'}
            </button>
          </div>
        </div>

        <div className="tabs-row" style={{ justifyContent: 'space-between' }}>
          <div className="tabs-row">
            <select
              aria-label="Filter by floor"
              className="select"
              style={{ width: 'auto', minHeight: 36, padding: '6px 12px', borderRadius: 999 }}
              value={floorFilter}
              onChange={(e) => setFloorFilter(e.target.value)}
            >
              <option value="all">All Floors</option>
              {floors.map((f) => <option key={f} value={f}>Floor {f}</option>)}
            </select>

            {[
              { id: 'all', label: 'All', dot: '' },
              { id: 'available', label: 'Available', dot: 'var(--teal)' },
              { id: 'occupied', label: 'Occupied', dot: 'var(--clay)' },
              { id: 'cleaning', label: 'Dirty / Cleaning', dot: 'var(--warn)' },
              { id: 'maintenance', label: 'Maintenance', dot: 'var(--bad)' },
            ].map((chip) => (
              <button
                key={chip.id}
                type="button"
                className={`tab-chip${statusFilter === chip.id ? ' active' : ''}`}
                onClick={() => { setStatusFilter(chip.id); setTab('board'); }}
              >
                {chip.dot && <span style={{ width: 8, height: 8, borderRadius: 999, background: chip.dot }} />}
                {chip.label}
              </button>
            ))}
          </div>

          {tab !== 'board' && (
            <div className="tabs-row">
              <button type="button" className={`tab-chip${tab === 'arrivals' ? ' active' : ''}`} onClick={() => setTab('arrivals')}>
                Arrivals ({queue.arrivals?.length || 0})
              </button>
              <button type="button" className={`tab-chip${tab === 'in_house' ? ' active' : ''}`} onClick={() => setTab('in_house')}>
                In-House ({queue.in_house?.length || 0})
              </button>
            </div>
          )}
        </div>

        {tab === 'arrivals' && (
          <ResponsiveDataView<any>
            rows={queue.arrivals || []}
            mobileTitle={(b) => `#${b.booking_no} · ${b.guest_name}`}
            mobileSubtitle={(b) => `Room ${b.room_number} · ${b.check_in} → ${b.check_out}`}
            mobileActions={(b) => b.status === 'confirmed' ? <button className="btn btn-primary btn-sm" onClick={() => checkin(b)}>Check In</button> : null}
            columns={[
              { key: 'bno', header: 'Booking', render: (b) => `#${b.booking_no}` },
              { key: 'guest', header: 'Guest', render: (b) => b.guest_name },
              { key: 'room', header: 'Room', render: (b) => `Room ${b.room_number}` },
              { key: 'status', header: 'Status', render: (b) => <StatusPill status={b.status} /> },
              { key: 'act', header: 'Action', hideOnMobileCard: true, render: (b) => b.status === 'confirmed' ? <button className="btn btn-primary btn-sm" onClick={() => checkin(b)}>Check In</button> : <StatusPill status={b.payment_status} /> },
            ]}
          />
        )}

        {tab === 'in_house' && (
          <ResponsiveDataView<any>
            rows={queue.in_house || []}
            mobileTitle={(b) => `Room ${b.room_number} · ${b.guest_name}`}
            mobileSubtitle={(b) => `#${b.booking_no} · Out ${b.check_out}`}
            mobileActions={(b) => <button className="btn btn-secondary btn-sm" onClick={() => checkout(b)}>Check Out & Turnover</button>}
            columns={[
              { key: 'room', header: 'Room', render: (b) => `Room ${b.room_number}` },
              { key: 'guest', header: 'Guest', render: (b) => b.guest_name },
              { key: 'cout', header: 'Departure', render: (b) => b.check_out },
              { key: 'act', header: 'Action', hideOnMobileCard: true, render: (b) => <button className="btn btn-secondary btn-sm" onClick={() => checkout(b)}>Check Out</button> },
            ]}
          />
        )}

        {tab === 'board' && (
          <div className="grid-room-board">
            {filteredRooms.map((rm) => {
              const status = (rm.status || 'available').toLowerCase();
              const rmFloor = rm.floor ?? Math.floor((Number(rm.number) || 100) / 100);
              const inHouseBooking = (queue.in_house || []).find((b: any) => String(b.room_number) === String(rm.number));
              const arrivalBooking = (queue.arrivals || []).find((b: any) => String(b.room_number) === String(rm.number));

              return (
                <div
                  className="card"
                  key={rm.id || rm.number}
                  style={{
                    borderTop: `3px solid ${accentFor(status)}`,
                    display: 'flex',
                    flexDirection: 'column',
                    justifyContent: 'space-between',
                    gap: 12,
                  }}
                >
                  <div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6, marginBottom: 8 }}>
                      <span style={{ fontSize: '0.7rem', fontWeight: 700, color: 'var(--text-3)', letterSpacing: '0.05em', textTransform: 'uppercase' }}>
                        Floor {rmFloor}
                      </span>
                      <StatusPill status={status} />
                    </div>
                    <div style={{ fontSize: '1.5rem', fontWeight: 800, letterSpacing: '-0.03em', lineHeight: 1.1 }}>
                      #{rm.number}
                    </div>
                    <div style={{ fontSize: '0.84rem', fontWeight: 600, color: 'var(--text-2)', marginTop: 2 }}>
                      {rm.type} · {formatInr(rm.price_per_night ?? rm.price)}
                    </div>
                    <div style={{ fontSize: '0.78rem', color: 'var(--text-3)', marginTop: 6 }}>
                      {roomStateLabel(status)}
                    </div>
                  </div>

                  {status === 'available' && (
                    arrivalBooking ? (
                      <button type="button" className="btn btn-primary btn-sm" style={{ width: '100%' }} onClick={() => checkin(arrivalBooking)}>
                        Check-in #{arrivalBooking.booking_no}
                      </button>
                    ) : (
                      <Link to="/frontdesk/walkin" className="btn btn-secondary btn-sm" style={{ width: '100%' }}>
                        Check-in
                      </Link>
                    )
                  )}

                  {status === 'occupied' && (
                    inHouseBooking ? (
                      <button type="button" className="btn btn-secondary btn-sm" style={{ width: '100%' }} onClick={() => checkout(inHouseBooking)}>
                        Check-out
                      </button>
                    ) : (
                      <button type="button" className="btn btn-secondary btn-sm" style={{ width: '100%' }} onClick={() => setTab('in_house')}>
                        Check-out
                      </button>
                    )
                  )}

                  {(status === 'cleaning' || status === 'dirty') && (
                    <button type="button" className="btn btn-primary btn-sm" style={{ width: '100%' }} onClick={() => markClean(rm)}>
                      Mark Clean
                    </button>
                  )}

                  {(status === 'maintenance' || status === 'blocked') && (
                    <Link to="/staff/maintenance" className="btn btn-secondary btn-sm" style={{ width: '100%' }}>
                      Maintenance
                    </Link>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </AppShell>
  );
};

export const WalkInPage: React.FC = () => {
  const { pushToast } = useToast();
  const [rooms, setRooms] = useState<any[]>([]);
  const [form, setForm] = useState({ guest_name: '', phone: '', email: '', room_number: '101', nights: 1 });

  useEffect(() => {
    apiRequest<any[]>('/api/rooms/available').then((r) => {
      setRooms(r);
      if (r[0]?.number) setForm((f) => ({ ...f, room_number: String(r[0].number) }));
    }).catch(() => {});
  }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/front-desk/walkin', { method: 'POST', body: form });
      pushToast(res.message || 'Walk-in checked in!', 'success');
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  return (
    <AppShell title="Walk-In Registration">
      <form onSubmit={submit} className="card" style={{ maxWidth: 520, display: 'flex', flexDirection: 'column', gap: 12 }}>
        <h2 style={{ margin: 0 }}>Direct Walk-In Check-In</h2>
        <input className="input" required placeholder="Guest Full Name" value={form.guest_name} onChange={(e) => setForm({ ...form, guest_name: e.target.value })} />
        <input className="input" placeholder="Mobile Phone" value={form.phone} onChange={(e) => setForm({ ...form, phone: e.target.value })} />
        <input className="input" type="email" placeholder="Guest Email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} />
        <select className="select" value={form.room_number} onChange={(e) => setForm({ ...form, room_number: e.target.value })}>
          {rooms.map((r) => <option key={r.id} value={r.number}>Room {r.number} — {r.type} ({formatInr(r.price)})</option>)}
        </select>
        <input className="input" type="number" min={1} max={30} value={form.nights} onChange={(e) => setForm({ ...form, nights: Number(e.target.value) })} />
        <button type="submit" className="btn btn-primary">Complete Walk-In Check-In</button>
      </form>
    </AppShell>
  );
};

export const NightAuditPage: React.FC = () => {
  const { pushToast } = useToast();
  const [audits, setAudits] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/front-desk/night-audit').then(setAudits).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Night Audit EOD">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 style={{ margin: 0 }}>End-of-Day Night Audit</h2>
            <div style={{ color: 'var(--text-2)', fontSize: '0.88rem' }}>Computes ADR, RevPAR, Occupancy & posts No-Shows.</div>
          </div>
          <button
            type="button"
            className="btn btn-primary"
            onClick={async () => {
              const res = await apiRequest<any>('/api/front-desk/night-audit', { method: 'POST' });
              pushToast(res.message || 'Audit completed', 'success');
              load();
            }}
          >
            Run EOD Audit Now
          </button>
        </div>

        <ResponsiveDataView
          rows={audits}
          mobileTitle={(a) => `Audit ${a.audit_date}`}
          mobileSubtitle={(a) => `Occupancy ${a.occupancy_rate}% · Revenue ${formatInr(a.total_revenue)}`}
          columns={[
            { key: 'date', header: 'Date', render: (a) => a.audit_date },
            { key: 'occ', header: 'Occupancy', render: (a) => `${a.occupancy_rate}%` },
            { key: 'rev', header: 'Revenue', render: (a) => <span className="tabular">{formatInr(a.total_revenue)}</span> },
            { key: 'adr', header: 'ADR / RevPAR', render: (a) => `${formatInr(a.average_daily_rate)} / ${formatInr(a.revpar)}` },
          ]}
        />
      </div>
    </AppShell>
  );
};

export const KitchenPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [orders, setOrders] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/kitchen/orders').then(setOrders).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['kitchen', 'pos'], () => load());

  const advance = async (o: any, status: string) => {
    try {
      await apiRequest(`/api/orders/${o.id}/status`, { method: 'POST', body: { status } });
      pushToast(`Order #${o.order_no} → ${status}`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Kitchen Display System">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="tabs-row">
          <Link to="/staff/kitchen/menu" className="tab-chip">Menu 86 Control</Link>
          <Link to="/dining/inventory" className="tab-chip">Pantry Inventory</Link>
          <Link to="/staff/room-service" className="tab-chip">Room Service Dispatch</Link>
          <Link to="/staff/proposals" className="tab-chip">All Proposals</Link>
        </div>
        <CatalogProposalSection
          defaultType="menu"
          title="Chef Recipes & New Dish Proposals"
          subtitle="Add new recipes with dish name, price, description, and photo — forwarded to Admin to publish live."
          buttonLabel="Propose New Recipe / Dish"
        />
        <div className="grid-cards">
          {orders.length === 0 ? (
            <div className="card">Kitchen queue is clear!</div>
          ) : (
            orders.map((o) => (
              <div className="card" key={o.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <strong>#{o.order_no} · {o.table_number ? `Table ${o.table_number}` : `Room ${o.room_number}`}</strong>
                  <StatusPill status={o.status} />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                  {(o.items || []).map((i: any, idx: number) => (
                    <div key={idx} style={{ fontSize: '0.88rem' }}>{i.qty}× {i.name}</div>
                  ))}
                </div>
                <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  {o.status === 'received' && <button className="btn btn-primary btn-sm" onClick={() => advance(o, 'preparing')}>Start Cooking</button>}
                  {o.status === 'preparing' && <button className="btn btn-primary btn-sm" onClick={() => advance(o, 'ready')}>Mark Ready</button>}
                  {o.status === 'ready' && <button className="btn btn-secondary btn-sm" onClick={() => advance(o, 'delivering')}>Dispatch Server</button>}
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </AppShell>
  );
};

export const DiningTablesPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [tables, setTables] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/dining/tables').then(setTables).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['pos', 'dining'], () => load());

  const setStatus = async (t: any, status: string) => {
    try {
      const res = await apiRequest<any>(`/api/dining/tables/${t.id}/status`, { method: 'POST', body: { status } });
      pushToast(res.message || `Table updated`, 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Dining Floorplan">
      <div className="grid-cards">
        {tables.map((t) => (
          <div className="card" key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <strong>Table {t.table_no} ({t.seats} seats)</strong>
              <StatusPill status={t.status} />
            </div>
            <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>{t.zone || 'Courtyard Dining'}</div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {t.status !== 'occupied' && <button className="btn btn-primary btn-sm" onClick={() => setStatus(t, 'occupied')}>Seat Guests</button>}
              {t.status === 'occupied' && <button className="btn btn-secondary btn-sm" onClick={() => setStatus(t, 'busing')}>Mark Busing</button>}
              {t.status !== 'available' && <button className="btn btn-ghost btn-sm" onClick={() => setStatus(t, 'available')}>Clear & Ready</button>}
            </div>
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const HousekeepingPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [tasks, setTasks] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/housekeeping/tasks').then(setTasks).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['housekeeping'], () => load());

  const setDone = async (t: any, status: string) => {
    await apiRequest(`/api/housekeeping/tasks/${t.id}`, { method: 'PATCH', body: { status } });
    pushToast(`Task for Room ${t.room_number} marked ${status}`, 'success');
    load();
  };

  const reportIssue = async (t: any) => {
    const desc = window.prompt(`Report maintenance issue in Room ${t.room_number}:`, 'AC thermostat fault');
    if (!desc) return;
    await apiRequest(`/api/housekeeping/tasks/${t.id}/report-issue`, { method: 'POST', body: { description: desc, issue_type: 'Inspection Fault' } });
    pushToast(`Room ${t.room_number} blocked in maintenance & ticket created`, 'success');
    load();
  };

  return (
    <AppShell title="Housekeeping Task Board">
      <div className="grid-cards">
        {tasks.map((t) => (
          <div className="card" key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <strong>{t.room_number?.startsWith('Table') ? t.room_number : `Room ${t.room_number}`}</strong>
              <StatusPill status={t.status} />
            </div>
            <div style={{ fontSize: '0.88rem', color: 'var(--text-2)' }}>{t.type} · {t.notes}</div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {t.status !== 'done' && <button className="btn btn-primary btn-sm" onClick={() => setDone(t, 'done')}>Mark Done & Clean</button>}
              <button className="btn btn-danger btn-sm" onClick={() => reportIssue(t)}>Report Fault</button>
            </div>
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const MaintenancePortal: React.FC = () => {
  const { pushToast } = useToast();
  const [tickets, setTickets] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/maintenance/tickets').then(setTickets).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['maintenance'], () => load());

  const resolve = async (t: any) => {
    const note = window.prompt('Enter resolution note (required to unblock room):', 'Replaced faulty component & tested');
    if (!note) return;
    try {
      await apiRequest(`/api/maintenance/tickets/${t.id}`, { method: 'PATCH', body: { status: 'resolved', resolution_note: note } });
      pushToast('Ticket resolved & room unblocked!', 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Engineering & Maintenance">
      <div className="grid-cards">
        {tickets.map((t) => (
          <div className="card" key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <strong>{t.issue_type} · {t.room_number ? `Room ${t.room_number}` : t.location}</strong>
              <StatusPill status={t.status} />
            </div>
            <p style={{ margin: 0, fontSize: '0.88rem', color: 'var(--text-2)' }}>{t.description}</p>
            {t.status !== 'resolved' && (
              <button type="button" className="btn btn-primary btn-sm" onClick={() => resolve(t)}>Resolve & Unblock Room</button>
            )}
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const ConciergeStaffPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [reqs, setReqs] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/concierge/requests').then(setReqs).catch(() => {});
  useEffect(() => { load(); }, []);
  useSync(['concierge'], () => load());

  const update = async (id: string, status: string) => {
    await apiRequest(`/api/concierge/${id}/status`, { method: 'POST', body: { status } });
    pushToast(`Request updated → ${status}`, 'success');
    load();
  };

  return (
    <AppShell title="Concierge Queue">
      <div className="grid-cards">
        {reqs.map((r) => (
          <div className="card" key={r.id} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <strong>{r.request_type}</strong>
              <StatusPill status={r.status} />
            </div>
            <div style={{ fontSize: '0.85rem', color: 'var(--text-2)' }}>Room {r.room_number} · {r.guest_email}</div>
            <div style={{ fontSize: '0.86rem' }}>{r.notes}</div>
            <div style={{ display: 'flex', gap: 6 }}>
              {r.status === 'pending' && <button className="btn btn-primary btn-sm" onClick={() => update(r.id, 'dispatched')}>Dispatch</button>}
              {r.status !== 'completed' && <button className="btn btn-secondary btn-sm" onClick={() => update(r.id, 'completed')}>Complete</button>}
            </div>
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const SecurityPortal: React.FC = () => {
  const { pushToast } = useToast();
  const [incidents, setIncidents] = useState<any[]>([]);
  const [type, setType] = useState('Access Alert');
  const [loc, setLoc] = useState('Main Lobby');
  const [desc, setDesc] = useState('');

  const load = () => apiRequest<any[]>('/api/security/incidents').then(setIncidents).catch(() => {});
  useEffect(() => { load(); }, []);

  const addIncident = async (e: React.FormEvent) => {
    e.preventDefault();
    await apiRequest('/api/security/incidents', { method: 'POST', body: { type, location_room_id: loc, description: desc } });
    pushToast('Incident logged', 'success');
    setDesc('');
    load();
  };

  return (
    <AppShell title="Security Command">
      <div className="grid-2">
        <form onSubmit={addIncident} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Log Security Incident</h2>
          <input className="input" value={type} onChange={(e) => setType(e.target.value)} placeholder="Incident Type" />
          <input className="input" value={loc} onChange={(e) => setLoc(e.target.value)} placeholder="Location / Room" />
          <textarea className="textarea" rows={3} required value={desc} onChange={(e) => setDesc(e.target.value)} placeholder="Details..." />
          <button type="submit" className="btn btn-primary">Record Incident</button>
        </form>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Active Incidents</h2>
          {incidents.map((i) => (
            <div key={i.id} className="card-muted">
              <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                <strong>{i.type} · {i.location_room_id}</strong>
                <StatusPill status={i.status} />
              </div>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)', marginTop: 4 }}>{i.description}</div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const SimpleStaffListPortal: React.FC<{ title: string; endpoint: string }> = ({ title, endpoint }) => {
  const [rows, setRows] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>(endpoint).then(setRows).catch(() => setRows([]));
  }, [endpoint]);

  return (
    <AppShell title={title}>
      <div className="grid-cards">
        {rows.length === 0 ? (
          <div className="card">All items up to date.</div>
        ) : (
          rows.map((r, idx) => (
            <div className="card" key={r.id || idx} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <strong>{r.name || r.order_no || r.item_name || r.room_guest || r.system || r.visitor_name || `#${idx + 1}`}</strong>
                {r.status && <StatusPill status={r.status} />}
              </div>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>
                {r.category || r.location_found || r.next_due || r.host_room || r.room_number || r.frequency || ''}
              </div>
            </div>
          ))
        )}
      </div>
    </AppShell>
  );
};

export const SpaStaffPortal: React.FC = () => {
  const [bookings, setBookings] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>('/api/wellness/spa').then(setBookings).catch(() => {});
  }, []);

  return (
    <AppShell title="Spa & Wellness Staff">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <CatalogProposalSection
          defaultType="facility"
          allowTypeSwitch
          title="Propose Spa Treatment or Wellness Experience"
          subtitle="Submit new therapies, cabanas, or wellness packages with pricing, description & photo for Admin acceptance."
          buttonLabel="Propose Spa / Wellness Service"
        />

        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <strong>Upcoming Spa Appointments ({bookings.length})</strong>
          {bookings.length === 0 ? (
            <div style={{ fontSize: '0.86rem', color: 'var(--text-2)' }}>No spa appointments booked yet.</div>
          ) : (
            <div className="grid-cards">
              {bookings.map((b, i) => (
                <div className="card-muted" key={b.id || i} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <strong>{b.facility_name || b.treatment || 'Spa Session'}</strong>
                    <StatusPill status={b.status || 'confirmed'} />
                  </div>
                  <div style={{ fontSize: '0.82rem', color: 'var(--text-2)' }}>
                    {b.guest_name || b.user_email} · {b.date} at {b.slot_time}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </AppShell>
  );
};

export const StaffProposalsPage: React.FC = () => (
  <AppShell title="Submit Catalog Proposal">
    <CatalogProposalSection
      defaultType="facility"
      allowTypeSwitch
      title="Department Catalog Proposals"
      subtitle="Chefs, Spa therapists, Front Desk & Engineering staff can propose new dishes, spa treatments, rooms, or features for Admin approval."
      buttonLabel="Propose New Catalog Item"
    />
  </AppShell>
);
