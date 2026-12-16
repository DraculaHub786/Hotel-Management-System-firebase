import React, { useEffect, useState } from 'react';
import { Link, useLocation, useNavigate, useParams } from 'react-router-dom';
import { CheckCircle2, QrCode, ShieldCheck } from 'lucide-react';
import { AppShell } from '../components/AppShell';
import { StatusPill } from '../components/StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export const PayOtpPage: React.FC = () => {
  const { txnId = '' } = useParams();
  const { demoMode } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const location = useLocation();

  const [otp, setOtp] = useState((location.state as any)?.demoOtp || '');
  const [busy, setBusy] = useState(false);

  const verify = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const res = await apiRequest<any>('/api/auth/verify-otp', {
        method: 'POST',
        body: { txn_id: txnId, otp },
      });
      pushToast(res.message || 'Mobile verified!', 'success');
      navigate(`/pay/${encodeURIComponent(txnId)}`);
    } catch (err: any) {
      pushToast(err?.message || 'Incorrect OTP code', 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title="Verify Mobile OTP">
      <div className="card" style={{ maxWidth: 460, margin: '8px auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: 'var(--teal)' }}>
          <ShieldCheck size={20} />
          <strong>Step 1 of 2 · Phone Verification</strong>
        </div>
        <div style={{ fontSize: '0.88rem', color: 'var(--text-2)' }}>Transaction: {txnId}</div>
        {demoMode && (
          <div className="card-muted" style={{ fontSize: '0.86rem', color: 'var(--teal)' }}>
            Demo Mode Active — Universal test code <strong>482913</strong> is also accepted.
          </div>
        )}
        <form onSubmit={verify} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="form-field">
            <label className="form-label">6-Digit OTP</label>
            <input className="input" required maxLength={6} value={otp} onChange={(e) => setOtp(e.target.value)} placeholder="Enter 6-digit code" />
          </div>
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? 'Verifying...' : 'Verify & Continue to QR Settlement'}
          </button>
        </form>
      </div>
    </AppShell>
  );
};

export const PayQrPage: React.FC = () => {
  const { txnId = '' } = useParams();
  const { demoMode, role } = useAuth();
  const { pushToast } = useToast();
  const [txn, setTxn] = useState<any>(null);
  const [qr, setQr] = useState<any>(null);
  const [paid, setPaid] = useState(false);

  const canSimulate = demoMode || ['admin', 'super_admin', 'manager', 'front_desk', 'accountant', 'cashier'].includes(role.toLowerCase());

  const loadStatus = () => {
    apiRequest<any>(`/api/transactions/${encodeURIComponent(txnId)}/status`)
      .then((t) => {
        setTxn(t);
        if (t?.status === 'paid') setPaid(true);
      })
      .catch(() => {});
  };

  useEffect(() => {
    loadStatus();
    apiRequest<any>('/api/payment/create-qr', { method: 'POST', body: { txn_id: txnId } })
      .then(setQr)
      .catch((err) => pushToast(err?.message || 'QR gateway not configured', 'error'));
  }, [txnId]);

  const simulatePay = async () => {
    try {
      const res = await apiRequest<any>(`/api/transactions/${encodeURIComponent(txnId)}/simulate-pay`, {
        method: 'POST',
        body: { payment_method: 'upi' },
      });
      setPaid(true);
      setTxn(res.transaction);
      pushToast(res.message || 'Payment confirmed!', 'success');
    } catch (err: any) {
      pushToast(err?.message || 'Unable to settle payment', 'error');
    }
  };

  return (
    <AppShell title="UPI QR Settlement">
      <div className="card" style={{ maxWidth: 500, margin: '8px auto', display: 'flex', flexDirection: 'column', gap: 14, alignItems: 'center', textAlign: 'center' }}>
        {paid ? (
          <>
            <CheckCircle2 size={44} color="var(--ok)" />
            <h1 style={{ margin: 0, fontSize: '2rem' }}>Payment Settled</h1>
            <div className="tabular" style={{ fontWeight: 700, fontSize: '1.35rem' }}>{formatInr(txn?.amount || qr?.amount || 0)}</div>
            <StatusPill status="paid" />
            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', justifyContent: 'center' }}>
              {txn?.booking_id && <Link to={`/confirmation/${txn.booking_id}`} className="btn btn-primary">View Room Ticket QR</Link>}
              <Link to="/my-bookings" className="btn btn-secondary">My Bookings</Link>
            </div>
          </>
        ) : (
          <>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: 'var(--teal)' }}>
              <QrCode size={20} />
              <strong>Scan & Pay via Any UPI App</strong>
            </div>
            <div className="tabular" style={{ fontSize: '1.8rem', fontFamily: 'var(--font-serif)', fontWeight: 700 }}>
              {formatInr(qr?.amount || txn?.amount || 0)}
            </div>
            {qr?.qr_code && (
              <img src={qr.qr_code} alt="UPI Payment QR" style={{ width: 220, height: 220, borderRadius: 12, border: '1px solid var(--border)' }} />
            )}
            <div style={{ fontSize: '0.84rem', color: 'var(--text-2)' }}>
              Payee VPA: <strong>{qr?.upi_vpa || 'Configuring...'}</strong> · Ref: {txnId}
            </div>
            {canSimulate && (
              <button type="button" className="btn btn-primary" style={{ width: '100%' }} onClick={simulatePay}>
                {demoMode ? 'Simulate Instant UPI Settlement' : 'Staff: Confirm Payment Received'}
              </button>
            )}
            <button type="button" className="btn btn-secondary btn-sm" onClick={loadStatus}>Refresh Status</button>
          </>
        )}
      </div>
    </AppShell>
  );
};
