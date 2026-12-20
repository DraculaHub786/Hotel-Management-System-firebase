import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { AppShell } from '../components/AppShell';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export const ManagerDashboardPage: React.FC = () => {
  const { pushToast } = useToast();
  const [stats, setStats] = useState<any>({});
  const [taskForm, setTaskForm] = useState({ title: '', department: 'housekeeping', room_number: '101', priority: 'normal' });
  const [rateForm, setRateForm] = useState({ room_id: '101', price: 4500 });

  const load = () => apiRequest('/api/manager/dashboard').then(setStats).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Manager Operations">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="tabs-row">
          <Link to="/manager/calendar" className="tab-chip">7-Day Calendar</Link>
          <Link to="/manager/announcements" className="tab-chip">Broadcasts</Link>
          <Link to="/manager/reports" className="tab-chip">Reports & CSV</Link>
          <Link to="/manager/shifts" className="tab-chip">Shifts & Expenses</Link>
        </div>

        <div className="grid-kpis">
          <div className="card"><div className="kpi-label">Occupancy</div><div className="kpi-value">{stats.occupancy_rate ?? 0}%</div></div>
          <div className="card"><div className="kpi-label">Occupied Rooms</div><div className="kpi-value">{stats.occupied_rooms ?? 0}/{stats.total_rooms ?? 0}</div></div>
          <div className="card"><div className="kpi-label">Revenue</div><div className="kpi-value">{formatInr(stats.total_revenue ?? 0)}</div></div>
          <div className="card"><div className="kpi-label">Open Housekeeping</div><div className="kpi-value">{stats.open_housekeeping ?? 0}</div></div>
          <div className="card"><div className="kpi-label">Open Maintenance</div><div className="kpi-value">{stats.open_maintenance ?? 0}</div></div>
        </div>

        <div className="grid-2">
          <form
            className="card"
            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/manager/tasks', { method: 'POST', body: taskForm });
              pushToast('Department task dispatched!', 'success');
              setTaskForm({ title: '', department: 'housekeeping', room_number: '101', priority: 'normal' });
              load();
            }}
          >
            <h2 style={{ margin: 0 }}>Assign Department Task</h2>
            <input className="input" required placeholder="Task Instruction" value={taskForm.title} onChange={(e) => setTaskForm({ ...taskForm, title: e.target.value })} />
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
              <select className="select" value={taskForm.department} onChange={(e) => setTaskForm({ ...taskForm, department: e.target.value })}>
                <option value="housekeeping">Housekeeping</option>
                <option value="maintenance">Maintenance</option>
              </select>
              <input className="input" placeholder="Room #" value={taskForm.room_number} onChange={(e) => setTaskForm({ ...taskForm, room_number: e.target.value })} />
            </div>
            <button type="submit" className="btn btn-primary">Dispatch Task</button>
          </form>

          <form
            className="card"
            style={{ display: 'flex', flexDirection: 'column', gap: 10 }}
            onSubmit={async (e) => {
              e.preventDefault();
              await apiRequest('/api/manager/rates', { method: 'POST', body: rateForm });
              pushToast(`Updated Room ${rateForm.room_id} rate to ${formatInr(rateForm.price)}`, 'success');
            }}
          >
            <h2 style={{ margin: 0 }}>Dynamic Room Rate Override</h2>
            <input className="input" required placeholder="Room Number (e.g. 101)" value={rateForm.room_id} onChange={(e) => setRateForm({ ...rateForm, room_id: e.target.value })} />
            <input className="input" type="number" required placeholder="New Nightly Rate (₹)" value={rateForm.price} onChange={(e) => setRateForm({ ...rateForm, price: Number(e.target.value) })} />
            <button type="submit" className="btn btn-secondary">Apply Rate Override</button>
          </form>
        </div>
      </div>
    </AppShell>
  );
};

export const ManagerReportsPage: React.FC = () => {
  const [rows, setRows] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>('/api/manager/reports').then(setRows).catch(() => {});
  }, []);

  return (
    <AppShell title="Operations Reports">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div className="card" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
          <strong>{rows.length} Booking Records</strong>
          <a href="/api/manager/reports/csv" className="btn btn-primary btn-sm">Download Operations CSV</a>
        </div>
        <ResponsiveDataView<any>
          rows={rows}
          mobileTitle={(b) => `#${b.booking_no} · Room ${b.room_number}`}
          mobileSubtitle={(b) => `${b.guest_name} · ${b.check_in} → ${b.check_out}`}
          columns={[
            { key: 'bno', header: 'Booking', render: (b) => `#${b.booking_no}` },
            { key: 'guest', header: 'Guest', render: (b) => b.guest_name },
            { key: 'room', header: 'Room', render: (b) => `Room ${b.room_number}` },
            { key: 'amt', header: 'Total', render: (b) => <span className="tabular">{formatInr(b.total_price)}</span> },
            { key: 'st', header: 'Status', render: (b) => <StatusPill status={b.status} /> },
          ]}
        />
      </div>
    </AppShell>
  );
};

export const ManagerShiftsExpensesPage: React.FC = () => {
  const { pushToast } = useToast();
  const [shifts, setShifts] = useState<any[]>([]);
  const [expenses, setExpenses] = useState<any[]>([]);

  const load = () => {
    apiRequest<any[]>('/api/manager/shifts').then(setShifts).catch(() => {});
    apiRequest<any[]>('/api/manager/expenses').then(setExpenses).catch(() => {});
  };
  useEffect(() => { load(); }, []);

  const decideExpense = async (id: string, status: string) => {
    await apiRequest(`/api/manager/expenses/${encodeURIComponent(id)}`, { method: 'PATCH', body: { status } });
    pushToast(`Expense ${id} ${status}`, 'success');
    load();
  };

  return (
    <AppShell title="Staff Shifts & Expense Approvals">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0 }}>Departmental Shifts</h2>
          <ResponsiveDataView<any>
            rows={shifts}
            mobileTitle={(s) => `${s.staff_name} · ${s.department}`}
            mobileSubtitle={(s) => s.shift}
            columns={[
              { key: 'name', header: 'Staff', render: (s) => s.staff_name },
              { key: 'dept', header: 'Department', render: (s) => s.department },
              { key: 'shift', header: 'Shift Window', render: (s) => s.shift },
              { key: 'st', header: 'Status', render: (s) => <StatusPill status={s.status} /> },
            ]}
          />
        </section>

        <section style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0 }}>Expense Approvals</h2>
          <ResponsiveDataView<any>
            rows={expenses}
            mobileTitle={(e) => `${e.item} (${formatInr(e.amount)})`}
            mobileSubtitle={(e) => `${e.department} · ${e.id || e.expense_id}`}
            mobileActions={(e) => e.status === 'pending' ? (
              <>
                <button className="btn btn-primary btn-sm" onClick={() => decideExpense(e.id || e.expense_id, 'approved')}>Approve</button>
                <button className="btn btn-danger btn-sm" onClick={() => decideExpense(e.id || e.expense_id, 'rejected')}>Reject</button>
              </>
            ) : null}
            columns={[
              { key: 'id', header: 'Ref', render: (e) => e.id || e.expense_id },
              { key: 'dept', header: 'Department', render: (e) => e.department },
              { key: 'item', header: 'Item', render: (e) => e.item },
              { key: 'amt', header: 'Amount', render: (e) => <span className="tabular">{formatInr(e.amount)}</span> },
              { key: 'st', header: 'Status', render: (e) => <StatusPill status={e.status} /> },
              {
                key: 'act',
                header: 'Action',
                hideOnMobileCard: true,
                render: (e) => e.status === 'pending' ? (
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button className="btn btn-primary btn-sm" onClick={() => decideExpense(e.id || e.expense_id, 'approved')}>Approve</button>
                    <button className="btn btn-danger btn-sm" onClick={() => decideExpense(e.id || e.expense_id, 'rejected')}>Reject</button>
                  </div>
                ) : e.status,
              },
            ]}
          />
        </section>
      </div>
    </AppShell>
  );
};

export const ManagerBroadcastsPage: React.FC = () => {
  const { pushToast } = useToast();
  const [posts, setPosts] = useState<any[]>([]);
  const [title, setTitle] = useState('');
  const [message, setMessage] = useState('');
  const [targetRole, setTargetRole] = useState('all');

  const load = () => apiRequest<any[]>('/api/manager/announcements').then(setPosts).catch(() => {});
  useEffect(() => { load(); }, []);

  const postBroadcast = async (e: React.FormEvent) => {
    e.preventDefault();
    const res = await apiRequest<any>('/api/manager/announcements', {
      method: 'POST',
      body: { title, message, target_role: targetRole, priority: 'normal' },
    });
    pushToast(res.message || 'Broadcast sent!', 'success');
    setTitle('');
    setMessage('');
    load();
  };

  return (
    <AppShell title="Hotel Broadcasts">
      <div className="grid-2">
        <form onSubmit={postBroadcast} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>New Announcement</h2>
          <input className="input" required placeholder="Headline" value={title} onChange={(e) => setTitle(e.target.value)} />
          <select className="select" value={targetRole} onChange={(e) => setTargetRole(e.target.value)}>
            <option value="all">Everyone (Guests & Staff)</option>
            <option value="all_staff">All Staff Only</option>
            <option value="guest">Guests Only</option>
            <option value="housekeeping">Housekeeping</option>
          </select>
          <textarea className="textarea" rows={3} required placeholder="Broadcast message..." value={message} onChange={(e) => setMessage(e.target.value)} />
          <button type="submit" className="btn btn-primary">Publish Real-Time Broadcast</button>
        </form>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h2 style={{ margin: 0 }}>Active Broadcasts</h2>
          {posts.map((p) => (
            <div key={p.id} className="card-muted">
              <strong>{p.title}</strong>
              <div style={{ fontSize: '0.86rem', color: 'var(--text-2)', marginTop: 4 }}>{p.message}</div>
              <div style={{ fontSize: '0.75rem', color: 'var(--text-3)', marginTop: 4 }}>Target: {p.target_role} · By {p.posted_by}</div>
            </div>
          ))}
        </div>
      </div>
    </AppShell>
  );
};

export const ManagerCalendarPage: React.FC = () => {
  const [cal, setCal] = useState<any>({ days_labels: [], matrix: [] });
  useEffect(() => {
    apiRequest('/api/manager/calendar').then(setCal).catch(() => {});
  }, []);

  return (
    <AppShell title="7-Day Occupancy Tape">
      <div className="grid-cards">
        {(cal.matrix || []).map((row: any) => (
          <div className="card" key={row.number} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <strong>Room {row.number}</strong>
              <StatusPill status={row.status} />
            </div>
            <div style={{ fontSize: '0.8rem', color: 'var(--text-2)' }}>{row.type}</div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(7, minmax(0, 1fr))', gap: 4 }}>
              {(row.days || []).map((d: any, idx: number) => (
                <div
                  key={d.date}
                  title={`${cal.days_labels?.[idx]?.label || d.date}: ${d.status}`}
                  style={{
                    padding: '6px 2px',
                    textAlign: 'center',
                    borderRadius: 6,
                    fontSize: '0.68rem',
                    fontWeight: 600,
                    background: d.status === 'Booked' ? 'var(--info-soft)' : d.status === 'Maintenance' ? 'var(--bad-soft)' : 'var(--ok-soft)',
                    color: d.status === 'Booked' ? 'var(--info)' : d.status === 'Maintenance' ? 'var(--bad)' : 'var(--ok)',
                  }}
                >
                  {d.date.slice(8)}
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>
    </AppShell>
  );
};

export const AdminDashboardPage: React.FC = () => {
  const [stats, setStats] = useState<any>({});
  useEffect(() => {
    apiRequest('/api/admin/dashboard').then(setStats).catch(() => {});
  }, []);

  const totalRooms = Math.max(Number(stats.total_rooms ?? 34), 1);
  const occupiedCount = Number(stats.occupied_rooms ?? Math.round(totalRooms * 0.44));
  const occPct = Math.min(100, Math.round((occupiedCount / totalRooms) * 100));
  const weeklyBars = [
    { day: 'Mon', h: 38 },
    { day: 'Tue', h: 52 },
    { day: 'Wed', h: 48 },
    { day: 'Thu', h: 68 },
    { day: 'Fri', h: 78 },
    { day: 'Sat', h: 92, active: true },
    { day: 'Sun', h: 72 },
  ];
  const depts = [
    { name: 'Front desk', pct: 68 },
    { name: 'Housekeeping', pct: 84 },
    { name: 'Kitchen', pct: 55 },
    { name: 'Security', pct: 95 },
  ];

  return (
    <AppShell title="Command center">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end', flexWrap: 'wrap', gap: 12 }}>
          <div>
            <h1 style={{ margin: 0, fontSize: 'clamp(1.65rem, 3vw, 2.2rem)' }}>Command center</h1>
            <p style={{ margin: '4px 0 0', color: 'var(--text-2)', fontSize: '0.92rem' }}>All systems operational.</p>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Link to="/admin/analytics" className="btn btn-secondary btn-sm">Revenue</Link>
            <Link to="/admin/staff/invite" className="btn btn-primary btn-sm">+ Invite staff</Link>
          </div>
        </div>

        <div className="grid-kpis">
          <div className="card">
            <div className="kpi-label">Revenue this month</div>
            <div className="kpi-value">{formatInr(stats.total_revenue ?? 0)}</div>
          </div>
          <div className="card">
            <div className="kpi-label">Occupancy</div>
            <div className="kpi-value">{stats.occupancy_pct ?? occPct}%</div>
          </div>
          <div className="card">
            <div className="kpi-label">Total Bookings</div>
            <div className="kpi-value">{stats.total_bookings ?? 0}</div>
          </div>
          <div className="card">
            <div className="kpi-label">Staff on duty</div>
            <div className="kpi-value">{stats.staff_count ?? 13}</div>
          </div>
        </div>

        <div className="grid-2">
          <div className="card" style={{ display: 'flex', flexDirection: 'column', justifyContent: 'space-between', gap: 18 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
              <strong>Bookings this week</strong>
              <Link to="/manager" className="btn btn-secondary btn-sm">All bookings</Link>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(7, minmax(0, 1fr))', gap: 10, alignItems: 'end', height: 145, paddingTop: 12 }}>
              {weeklyBars.map((b) => (
                <div key={b.day} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8, height: '100%', justifyContent: 'flex-end' }}>
                  <div
                    style={{
                      width: '100%',
                      maxWidth: 44,
                      height: `${b.h}%`,
                      borderRadius: '10px 10px 4px 4px',
                      background: b.active ? 'var(--teal)' : 'var(--surface-3)',
                      transition: 'height 0.2s ease',
                    }}
                  />
                  <span style={{ fontSize: '0.72rem', color: 'var(--text-3)' }}>{b.day}</span>
                </div>
              ))}
            </div>
          </div>

          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <strong>Departments</strong>
              <Link to="/admin/staff" style={{ fontSize: '0.82rem', color: 'var(--teal)', fontWeight: 600 }}>Manage team →</Link>
            </div>
            {depts.map((d) => (
              <div key={d.name} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '0.84rem' }}>
                  <span>{d.name}</span>
                  <span className="tabular" style={{ fontWeight: 600 }}>{d.pct}%</span>
                </div>
                <div style={{ height: 6, borderRadius: 999, background: 'var(--surface-3)', overflow: 'hidden' }}>
                  <div style={{ width: `${d.pct}%`, height: '100%', background: 'var(--teal)', borderRadius: 999 }} />
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="card" style={{ display: 'flex', flexWrap: 'wrap', gap: 10, alignItems: 'center' }}>
          <Link to="/admin/rooms" className="btn btn-secondary btn-sm">Real Rooms CRUD</Link>
          <Link to="/admin/menu" className="btn btn-secondary btn-sm">Real Menu CRUD</Link>
          <Link to="/admin/facilities" className="btn btn-secondary btn-sm">Real Spa &amp; Features</Link>
          <Link to="/admin/proposals" className="btn btn-primary btn-sm">Review Staff Proposals</Link>
          <a href="/api/admin/backup-export?collection=bookings" className="btn btn-secondary btn-sm">Export Bookings CSV</a>
          <a href="/api/admin/backup-export?collection=transactions" className="btn btn-secondary btn-sm">Export Transactions CSV</a>
          <a href="/api/admin/newsletter/export" className="btn btn-secondary btn-sm">Export Newsletter CSV</a>
        </div>
      </div>
    </AppShell>
  );
};

export const AdminStaffInvitePage: React.FC = () => {
  const { pushToast } = useToast();
  const [email, setEmail] = useState('');
  const [name, setName] = useState('');
  const [role, setRole] = useState('front_desk');
  const [result, setResult] = useState<any>(null);

  const sendInvite = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest('/api/admin/staff/invite', { method: 'POST', body: { email, name, role } });
      setResult(res);
      pushToast('Staff invite link generated!', 'success');
    } catch (err: any) { pushToast(err.message, 'error'); }
  };

  return (
    <AppShell title="Invite Staff">
      <div className="card" style={{ maxWidth: 520, display: 'flex', flexDirection: 'column', gap: 12 }}>
        <h2 style={{ margin: 0 }}>Generate Staff Onboarding Invite</h2>
        <form onSubmit={sendInvite} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <input className="input" required type="email" placeholder="staff@nur-e-haya.com" value={email} onChange={(e) => setEmail(e.target.value)} />
          <input className="input" placeholder="Full Name" value={name} onChange={(e) => setName(e.target.value)} />
          <select className="select" value={role} onChange={(e) => setRole(e.target.value)}>
            <option value="front_desk">Front Desk</option>
            <option value="housekeeping">Housekeeping</option>
            <option value="chef">Head Chef / Kitchen</option>
            <option value="waiter">Waiter / POS</option>
            <option value="maintenance">Maintenance</option>
            <option value="concierge">Concierge</option>
            <option value="security">Security</option>
            <option value="manager">Manager</option>
            <option value="admin">Admin (Super Admin only)</option>
          </select>
          <button type="submit" className="btn btn-primary">Create Secure Invite Link</button>
        </form>
        {result?.invite_url && (
          <div className="card-muted" style={{ wordBreak: 'break-all' }}>
            <strong>Share Invite Link:</strong> <code>{result.invite_url}</code>
          </div>
        )}
      </div>
    </AppShell>
  );
};

export const AdminStaffRosterPage: React.FC = () => {
  const { pushToast } = useToast();
  const [staff, setStaff] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/admin/staff').then(setStaff).catch(() => {});
  useEffect(() => { load(); }, []);

  const toggleActive = async (u: any) => {
    const next = u.is_active === false ? true : false;
    await apiRequest(`/api/admin/staff/${encodeURIComponent(u.id || u.email)}`, { method: 'PATCH', body: { is_active: next } });
    pushToast(`${u.email} ${next ? 'activated' : 'disabled'}`, 'success');
    load();
  };

  return (
    <AppShell title="Staff Roster">
      <ResponsiveDataView<any>
        rows={staff}
        mobileTitle={(u) => u.name || u.email}
        mobileSubtitle={(u) => u.email}
        mobileActions={(u) => <button className="btn btn-secondary btn-sm" onClick={() => toggleActive(u)}>{u.is_active === false ? 'Activate' : 'Disable'}</button>}
        columns={[
          { key: 'name', header: 'Name', render: (u) => u.name || '-' },
          { key: 'email', header: 'Email', render: (u) => u.email },
          { key: 'role', header: 'Role', render: (u) => <StatusPill status={u.role} /> },
          { key: 'active', header: 'State', render: (u) => <StatusPill status={u.is_active === false ? 'disabled' : 'active'} /> },
          { key: 'act', header: 'Toggle', hideOnMobileCard: true, render: (u) => <button className="btn btn-secondary btn-sm" onClick={() => toggleActive(u)}>{u.is_active === false ? 'Enable' : 'Disable'}</button> },
        ]}
      />
    </AppShell>
  );
};

export const AdminNewsletterPage: React.FC = () => {
  const { pushToast } = useToast();
  const [subs, setSubs] = useState<any[]>([]);
  const [email, setEmail] = useState('');

  const load = () => apiRequest<any[]>('/api/admin/newsletter').then(setSubs).catch(() => {});
  useEffect(() => { load(); }, []);

  return (
    <AppShell title="Newsletter & CRM">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <form
          className="card"
          style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}
          onSubmit={async (e) => {
            e.preventDefault();
            await apiRequest('/api/admin/newsletter', { method: 'POST', body: { email, source: 'admin' } });
            pushToast('Subscriber added', 'success');
            setEmail('');
            load();
          }}
        >
          <input className="input" style={{ flex: '1 1 220px' }} type="email" required value={email} onChange={(e) => setEmail(e.target.value)} placeholder="Add subscriber email..." />
          <button type="submit" className="btn btn-primary">Add Subscriber</button>
          <a href="/api/admin/newsletter/export" className="btn btn-secondary">Download CSV</a>
        </form>
        <ResponsiveDataView
          rows={subs}
          mobileTitle={(s) => s.email}
          mobileSubtitle={(s) => s.source || 'website'}
          columns={[
            { key: 'email', header: 'Email', render: (s) => s.email },
            { key: 'src', header: 'Source', render: (s) => s.source || 'website' },
            { key: 'st', header: 'Status', render: (s) => <StatusPill status={s.status || 'subscribed'} /> },
          ]}
        />
      </div>
    </AppShell>
  );
};

export const AuditLogPage: React.FC = () => {
  const [logs, setLogs] = useState<any[]>([]);
  useEffect(() => {
    apiRequest<any[]>('/api/super-admin/audit-log').then(setLogs).catch(() => {});
  }, []);

  return (
    <AppShell title="Security Audit Logs">
      <ResponsiveDataView
        rows={logs}
        mobileTitle={(l) => `${l.action} · ${l.actor_id}`}
        mobileSubtitle={(l) => l.timestamp}
        columns={[
          { key: 'ts', header: 'Timestamp', render: (l) => (l.timestamp || '').slice(0, 19).replace('T', ' ') },
          { key: 'actor', header: 'Actor', render: (l) => `${l.actor_id || ''} (${l.actor_role || ''})` },
          { key: 'act', header: 'Action', render: (l) => <StatusPill status={l.action} /> },
          { key: 'det', header: 'Details', render: (l) => l.details || l.target || '-' },
        ]}
      />
    </AppShell>
  );
};

export const SuperAdminSettingsPage: React.FC = () => {
  const { pushToast } = useToast();
  const [settings, setSettings] = useState<any>(null);
  useEffect(() => {
    apiRequest('/api/super-admin/settings').then(setSettings).catch(() => {});
  }, []);

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    await apiRequest('/api/super-admin/settings', { method: 'POST', body: settings });
    pushToast('Global settings saved!', 'success');
  };

  return (
    <AppShell title="System Settings">
      {!settings ? (
        <div className="card">Loading settings...</div>
      ) : (
        <form onSubmit={save} className="card" style={{ maxWidth: 620, display: 'flex', flexDirection: 'column', gap: 12 }}>
          <h2 style={{ margin: 0 }}>Global Property Configuration</h2>
          <div className="form-field">
            <label className="form-label">Payment Provider</label>
            <input className="input" value={settings.payment?.provider || 'razorpay'} onChange={(e) => setSettings({ ...settings, payment: { ...settings.payment, provider: e.target.value } })} />
          </div>
          <div className="card-muted">Masked API Key: <code>{settings.payment?.api_key}</code></div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <div className="form-field">
              <label className="form-label">GST (%)</label>
              <input className="input" type="number" step="0.1" value={settings.pricing?.tax_percent ?? 5} onChange={(e) => setSettings({ ...settings, pricing: { ...settings.pricing, tax_percent: Number(e.target.value) } })} />
            </div>
            <div className="form-field">
              <label className="form-label">Service Charge (%)</label>
              <input className="input" type="number" step="0.1" value={settings.pricing?.service_charge_percent ?? 2.5} onChange={(e) => setSettings({ ...settings, pricing: { ...settings.pricing, service_charge_percent: Number(e.target.value) } })} />
            </div>
          </div>
          <label style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <input type="checkbox" checked={Boolean(settings.feature_flags?.facility_booking_enabled)} onChange={(e) => setSettings({ ...settings, feature_flags: { ...settings.feature_flags, facility_booking_enabled: e.target.checked } })} /> Enable Online Facility Reservations
          </label>
          <button type="submit" className="btn btn-primary">Save Global Configuration</button>
        </form>
      )}
    </AppShell>
  );
};
