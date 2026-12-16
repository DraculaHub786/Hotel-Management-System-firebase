import React, { useEffect, useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { CheckCircle2, FileText, Printer, QrCode, Search } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { ResponsiveDataView } from '../components/ResponsiveDataView';
import { StatusPill } from '../components/StatusPill';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export const AccountsLedgerPage: React.FC = () => {
  const [data, setData] = useState<any>({ transactions: [], total_revenue: 0, pending_total: 0 });
  useEffect(() => {
    apiRequest('/api/accounts/ledger').then(setData).catch(() => {});
  }, []);

  return (
    <AppShell title="Financial Ledger">
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="tabs-row">
          <Link to="/accounts/settlement" className="tab-chip">Settlement Breakdown</Link>
          <Link to="/accounts/taxes" className="tab-chip">GST & Taxes</Link>
          <Link to="/accounts/qr-verify" className="tab-chip">QR Verifier</Link>
          <Link to="/admin/refunds" className="tab-chip">Refund Approvals</Link>
        </div>

        <div className="grid-kpis">
          <div className="card"><div className="kpi-label">Settled Revenue</div><div className="kpi-value">{formatInr(data.total_revenue)}</div></div>
          <div className="card"><div className="kpi-label">Pending Settlement</div><div className="kpi-value">{formatInr(data.pending_total)}</div></div>
          <div className="card"><div className="kpi-label">Transactions</div><div className="kpi-value">{data.transactions?.length || 0}</div></div>
        </div>

        <ResponsiveDataView<any>
          rows={data.transactions || []}
          mobileTitle={(t) => `${t.reference_no || t.id} · ${formatInr(t.amount)}`}
          mobileSubtitle={(t) => `${t.user_email} · ${t.payment_method}`}
          mobileActions={(t) => t.booking_id ? <Link to={`/accounts/invoices/${t.booking_id}`} className="btn btn-secondary btn-sm"><FileText size={14} /> Invoice</Link> : null}
          columns={[
            { key: 'ref', header: 'Reference', render: (t) => t.reference_no || t.id },
            { key: 'email', header: 'Guest', render: (t) => t.user_email },
            { key: 'amt', header: 'Amount', render: (t) => <span className="tabular">{formatInr(t.amount)}</span> },
            { key: 'method', header: 'Method', render: (t) => t.payment_method },
            { key: 'status', header: 'Status', render: (t) => <StatusPill status={t.status} /> },
            { key: 'inv', header: 'Folio', hideOnMobileCard: true, render: (t) => t.booking_id ? <Link to={`/accounts/invoices/${t.booking_id}`} className="btn btn-ghost btn-sm">Invoice</Link> : '—' },
          ]}
        />
      </div>
    </AppShell>
  );
};

export const InvoicePrintPage: React.FC = () => {
  const { bookingId = '' } = useParams();
  const [data, setData] = useState<any>(null);

  useEffect(() => {
    apiRequest(`/api/accounts/invoices/${encodeURIComponent(bookingId)}`).then(setData).catch(() => {});
  }, [bookingId]);

  const b = data?.booking;
  const txns = data?.transactions || [];

  return (
    <AppShell title="Guest Tax Invoice">
      {!b ? (
        <div className="card">Loading invoice details...</div>
      ) : (
        <div className="card" style={{ maxWidth: 680, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', gap: 10 }}>
            <div>
              <div style={{ fontFamily: 'var(--font-serif)', fontSize: '1.8rem', fontWeight: 700 }}>Nur-e-Haya Luxury Hotel</div>
              <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>Candolim Coast, Goa · GSTIN 30AAACN1234F1Z5</div>
            </div>
            <button type="button" className="btn btn-primary btn-sm no-print" onClick={() => window.print()}>
              <Printer size={15} /> Print Invoice
            </button>
          </div>

          <div className="card-muted" style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: 10 }}>
            <div><div className="kpi-label">Invoice / Booking #</div><strong>#{b.booking_no}</strong></div>
            <div><div className="kpi-label">Guest</div><strong>{b.guest_name}</strong></div>
            <div><div className="kpi-label">Room</div><strong>Room {b.room_number}</strong></div>
            <div><div className="kpi-label">Dates</div><strong>{b.check_in} → {b.check_out}</strong></div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 6, fontSize: '0.92rem' }}>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <span>Accommodation / Folio Base ({b.nights || 1} nights)</span>
              <span className="tabular">{formatInr(b.subtotal ?? Number(b.total_price || 0) / 1.075)}</span>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <span>GST (5%)</span>
              <span className="tabular">{formatInr(b.gst ?? Number(b.total_price || 0) * 0.05 / 1.075)}</span>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              <span>Service Charge (2.5%)</span>
              <span className="tabular">{formatInr(b.service_charge ?? Number(b.total_price || 0) * 0.025 / 1.075)}</span>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontWeight: 700, fontSize: '1.2rem', borderTop: '1px solid var(--border)', paddingTop: 8 }}>
              <span>Grand Total</span>
              <span className="tabular">{formatInr(b.total_price)}</span>
            </div>
          </div>

          {txns.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <strong>Linked Settlements</strong>
              {txns.map((t: any) => (
                <div key={t.id} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <span>{t.transaction_id} ({t.payment_method})</span>
                  <StatusPill status={t.status} />
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </AppShell>
  );
};

export const QrVerifyPage: React.FC = () => {
  const [txnId, setTxnId] = useState('txn_demo_init_01');
  const [res, setRes] = useState<any>(null);

  const verify = async (e: React.FormEvent) => {
    e.preventDefault();
    const out = await apiRequest(`/api/accounts/qr-verify?txn_id=${encodeURIComponent(txnId.trim())}`);
    setRes(out);
  };

  return (
    <AppShell title="QR Receipt Verifier">
      <div className="card" style={{ maxWidth: 540, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: 'var(--teal)' }}>
          <QrCode size={20} />
          <strong>Verify Transaction / QR Reference</strong>
        </div>
        <form onSubmit={verify} style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
          <input className="input" style={{ flex: '1 1 200px' }} required value={txnId} onChange={(e) => setTxnId(e.target.value)} placeholder="Enter Transaction ID..." />
          <button type="submit" className="btn btn-primary"><Search size={15} /> Verify</button>
        </form>
        {res && (
          <div className="card-muted">
            {res.found ? (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <strong>Verified: {res.transaction.transaction_id}</strong>
                  <StatusPill status={res.transaction.status} />
                </div>
                <div className="tabular">Amount: {formatInr(res.transaction.amount)} · Guest: {res.transaction.user_email}</div>
              </div>
            ) : (
              <div style={{ color: 'var(--bad)' }}>No matching transaction found for "{txnId}".</div>
            )}
          </div>
        )}
      </div>
    </AppShell>
  );
};

export const SettlementAndTaxPage: React.FC<{ mode: 'settlement' | 'taxes' }> = ({ mode }) => {
  const [settlement, setSettlement] = useState<Record<string, number>>({});
  const [taxes, setTaxes] = useState<any>({});

  useEffect(() => {
    apiRequest<any>('/api/accounts/settlement').then((d) => setSettlement(d.settlement_by_method || {})).catch(() => {});
    apiRequest<any>('/api/accounts/taxes').then(setTaxes).catch(() => {});
  }, []);

  return (
    <AppShell title={mode === 'settlement' ? 'Daily Settlement Report' : 'GST & Tax Reconciliation'}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div className="grid-kpis">
          <div className="card"><div className="kpi-label">Gross Settled</div><div className="kpi-value">{formatInr(taxes.gross_settled ?? 0)}</div></div>
          <div className="card"><div className="kpi-label">GST ({taxes.gst_rate ?? 5}%)</div><div className="kpi-value">{formatInr(taxes.gst_collected ?? 0)}</div></div>
          <div className="card"><div className="kpi-label">Service Charge ({taxes.service_charge_rate ?? 2.5}%)</div><div className="kpi-value">{formatInr(taxes.service_charge_collected ?? 0)}</div></div>
        </div>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h2 style={{ margin: 0 }}>Settlement by Tender Method</h2>
          {Object.entries(settlement).length === 0 ? (
            <div style={{ color: 'var(--text-2)' }}>No settled tenders recorded yet.</div>
          ) : (
            Object.entries(settlement).map(([method, amt]) => (
              <div key={method} className="card-muted" style={{ display: 'flex', justifyContent: 'space-between' }}>
                <strong style={{ textTransform: 'uppercase' }}>{method}</strong>
                <strong className="tabular">{formatInr(amt)}</strong>
              </div>
            ))
          )}
        </div>
      </div>
    </AppShell>
  );
};

export const RefundApprovalsPage: React.FC = () => {
  const { pushToast } = useToast();
  const [rows, setRows] = useState<any[]>([]);
  const load = () => apiRequest<any[]>('/api/admin/refunds').then(setRows).catch(() => {});
  useEffect(() => { load(); }, []);

  const approve = async (id: string) => {
    try {
      const res = await apiRequest<any>(`/api/admin/refunds/${encodeURIComponent(id)}/approve`, { method: 'POST' });
      pushToast(res.message || 'Refund approved!', 'success');
      load();
    } catch (e: any) { pushToast(e.message, 'error'); }
  };

  return (
    <AppShell title="Refund Approvals">
      <ResponsiveDataView<any>
        rows={rows}
        mobileTitle={(r) => `${r.reference_no || r.id} · ${formatInr(r.amount)}`}
        mobileSubtitle={(r) => `${r.user_email} · ${r.reason || r.payment_method}`}
        mobileActions={(r) => r.status !== 'refunded' ? <button className="btn btn-primary btn-sm" onClick={() => approve(r.id)}><CheckCircle2 size={14} /> Approve Refund</button> : null}
        columns={[
          { key: 'ref', header: 'Transaction', render: (r) => r.reference_no || r.id },
          { key: 'guest', header: 'Guest', render: (r) => r.user_email },
          { key: 'amt', header: 'Amount', render: (r) => <span className="tabular">{formatInr(r.amount)}</span> },
          { key: 'st', header: 'Status', render: (r) => <StatusPill status={r.status} /> },
          { key: 'act', header: 'Action', hideOnMobileCard: true, render: (r) => r.status !== 'refunded' ? <button className="btn btn-primary btn-sm" onClick={() => approve(r.id)}>Approve</button> : 'Approved' },
        ]}
      />
    </AppShell>
  );
};
