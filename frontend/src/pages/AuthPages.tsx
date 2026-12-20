import React, { useEffect, useRef, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { Compass, Eye, EyeOff, UserCheck, UserPlus } from 'lucide-react';
import { AppShell, BrandCrest } from '../components/AppShell';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';

const QUICK_CHIPS = [
  { label: 'Guest', email: 'user@nur-e-haya.com', isGuest: true },
  { label: 'VIP Member', email: 'member@nur-e-haya.com', isGuest: true },
  { label: 'Front Desk', email: 'frontdesk@nur-e-haya.com', isGuest: false },
  { label: 'Housekeeping', email: 'cleaning@nur-e-haya.com', isGuest: false },
  { label: 'Kitchen/Chef', email: 'chef@nur-e-haya.com', isGuest: false },
  { label: 'Waiter Desk', email: 'waiter@nur-e-haya.com', isGuest: false },
  { label: 'Laundry', email: 'laundry@nur-e-haya.com', isGuest: false },
  { label: 'Engineer', email: 'maintenance@nur-e-haya.com', isGuest: false },
  { label: 'Security', email: 'security@nur-e-haya.com', isGuest: false },
  { label: 'Concierge', email: 'concierge@nur-e-haya.com', isGuest: false },
  { label: 'Spa & Wellness', email: 'spa@nur-e-haya.com', isGuest: false },
  { label: 'Accounts', email: 'accountant@nur-e-haya.com', isGuest: false },
  { label: 'Manager', email: 'manager@nur-e-haya.com', isGuest: false },
  { label: 'Admin', email: 'admin@nur-e-haya.com', isGuest: false },
  { label: 'Super Admin', email: 'superadmin@nur-e-haya.com', isGuest: false },
];

export const LoginPage: React.FC = () => {
  const { demoMode, demoPassword, googleClientId, refresh } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const googleBtnRef = useRef<HTMLDivElement>(null);

  const [portal, setPortal] = useState<'guest' | 'staff'>('guest');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [showPw, setShowPw] = useState(false);
  const [busy, setBusy] = useState(false);

  const demoPreviewLogin = async (targetEmail?: string, targetPortal?: 'guest' | 'staff') => {
    setBusy(true);
    try {
      const p = targetPortal || portal;
      const chosenEmail = (targetEmail || email || (p === 'staff' ? 'frontdesk@nur-e-haya.com' : 'user@nur-e-haya.com')).trim();
      const res = await apiRequest<any>('/api/auth/demo-login', {
        method: 'POST',
        body: { email: chosenEmail, portal: p },
      });
      await refresh();
      pushToast(res.message || 'Entered read-only demo view', 'success');
      navigate(res.redirect_url || '/dashboard');
    } catch (err: any) {
      pushToast(err?.message || 'Unable to start demo preview', 'error');
    } finally {
      setBusy(false);
    }
  };

  const canGoogleSso =
    Boolean(googleClientId) &&
    !demoMode &&
    typeof window !== 'undefined' &&
    window.location.hostname !== '127.0.0.1';

  useEffect(() => {
    if (!canGoogleSso || !googleBtnRef.current) return;
    const w = window as any;
    const initGis = () => {
      if (!w.google?.accounts?.id || !googleBtnRef.current) return;
      w.google.accounts.id.initialize({
        client_id: googleClientId,
        callback: async (response: any) => {
          try {
            const res = await apiRequest<any>('/api/auth/google', {
              method: 'POST',
              body: { id_token: response.credential },
            });
            await refresh();
            pushToast('Signed in with Google!', 'success');
            navigate(res.redirect_url || '/dashboard');
          } catch (err: any) {
            pushToast(err?.message || 'Google sign-in failed', 'error');
          }
        },
      });
      w.google.accounts.id.renderButton(googleBtnRef.current, { theme: 'outline', size: 'large', width: 280 });
    };
    if (w.google?.accounts?.id) {
      initGis();
      return;
    }
    const script = document.createElement('script');
    script.src = 'https://accounts.google.com/gsi/client';
    script.async = true;
    script.onload = initGis;
    document.head.appendChild(script);
  }, [canGoogleSso, googleClientId, navigate, pushToast, refresh]);

  const doLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const res = await apiRequest<any>('/api/auth/login', {
        method: 'POST',
        body: { email, password, portal },
      });
      await refresh();
      pushToast(res.message || 'Signed in cleanly!', 'success');
      navigate(res.redirect_url || '/dashboard');
    } catch (err: any) {
      pushToast(err?.message || 'Sign in failed', 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <AppShell title="Sign in" publicLayout fullBleed>
      <div className="auth-split">
        <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 16, maxWidth: 460, width: '100%', margin: '0 auto' }}>
          <Link to="/" className="brand-mark">
            <BrandCrest />
            <span className="brand-title" style={{ fontSize: '1.15rem' }}>Nur-e-Haya</span>
          </Link>

          <h1 style={{ margin: 0, fontSize: '2.2rem' }}>Welcome back.</h1>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 4, background: 'var(--surface-2)', padding: 4, borderRadius: 999, border: '1px solid var(--border)' }}>
            <button
              type="button"
              className={`btn btn-sm ${portal === 'guest' ? 'btn-secondary' : 'btn-ghost'}`}
              style={{ border: 'none', background: portal === 'guest' ? 'var(--surface)' : 'transparent' }}
              onClick={() => setPortal('guest')}
            >
              Guest Portal
            </button>
            <button
              type="button"
              className={`btn btn-sm ${portal === 'staff' ? 'btn-secondary' : 'btn-ghost'}`}
              style={{ border: 'none', background: portal === 'staff' ? 'var(--surface)' : 'transparent' }}
              onClick={() => setPortal('staff')}
            >
              Staff &amp; Admin
            </button>
          </div>

          <div className="card-muted" style={{ display: 'flex', alignItems: 'center', gap: 10, padding: '12px 14px', fontSize: '0.84rem', color: 'var(--text-2)' }}>
            <Compass size={16} color="var(--teal)" style={{ flexShrink: 0 }} />
            <span>
              {portal === 'guest'
                ? 'Guest Portal: Access reservations, dining, amenities & billing.'
                : 'Staff & Admin Portal: Operational queues, room board & executive telemetry.'}
            </span>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 6, fontSize: '0.78rem' }}>
              <span style={{ color: 'var(--text-2)', fontWeight: 600 }}>Demo Accounts (Read-Only Preview)</span>
              <span className="pill pill-neutral" style={{ fontSize: '0.72rem' }}>
                {demoMode ? `View-only or Pw: ${demoPassword || 'Hotel@123'}` : 'Sample data · View only'}
              </span>
            </div>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
              {QUICK_CHIPS.map((c) => (
                <button
                  key={c.email}
                  type="button"
                  className="tab-chip"
                  disabled={busy}
                  style={{ minHeight: 32, padding: '4px 11px', fontSize: '0.77rem' }}
                  onClick={() => {
                    const targetPortal = c.isGuest ? 'guest' : 'staff';
                    setPortal(targetPortal);
                    setEmail(c.email);
                    if (demoMode) {
                      setPassword(demoPassword || 'Hotel@123');
                    } else {
                      demoPreviewLogin(c.email, targetPortal);
                    }
                  }}
                >
                  {c.label}
                </button>
              ))}
            </div>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={busy}
              onClick={() => demoPreviewLogin()}
              style={{ width: '100%' }}
            >
              Preview Read-Only Demo (No Writes)
            </button>
          </div>

          <form onSubmit={doLogin} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="form-field">
              <label className="form-label" htmlFor="login-email">Email address *</label>
              <input
                id="login-email"
                type="email"
                required
                className="input"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder={portal === 'guest' ? 'user@nur-e-haya.com' : 'frontdesk@nur-e-haya.com'}
              />
            </div>

            <div className="form-field">
              <label className="form-label" htmlFor="login-password">Password *</label>
              <div style={{ position: 'relative' }}>
                <input
                  id="login-password"
                  type={showPw ? 'text' : 'password'}
                  required
                  className="input"
                  style={{ paddingRight: 44 }}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="••••••••"
                />
                <button
                  type="button"
                  onClick={() => setShowPw((v) => !v)}
                  aria-label="Toggle password visibility"
                  style={{ position: 'absolute', right: 10, top: '50%', transform: 'translateY(-50%)', background: 'none', border: 'none', color: 'var(--text-2)', cursor: 'pointer', padding: 4 }}
                >
                  {showPw ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: '0.84rem' }}>
              <Link to="/signup" style={{ color: 'var(--text-2)' }}>Create account</Link>
              <Link to="/forgot-password" style={{ color: 'var(--teal)', fontWeight: 500 }}>Forgot password?</Link>
            </div>

            <button type="submit" className="btn btn-primary" disabled={busy} style={{ width: '100%', marginTop: 4 }}>
              {busy ? 'Signing in...' : portal === 'staff' ? 'Enter Staff Workspace' : 'Sign In'}
            </button>
          </form>

          {canGoogleSso && (
            <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8, paddingTop: 8, borderTop: '1px solid var(--border)' }}>
              <span style={{ fontSize: '0.78rem', color: 'var(--text-3)' }}>Or continue with Google</span>
              <div ref={googleBtnRef} />
            </div>
          )}
        </div>

        <div className="auth-photo-panel">
          <img src="/static/images/double-room.webp" alt="Nur-e-Haya Quiet Suite" />
        </div>
      </div>
    </AppShell>
  );
};

export const SignupPage: React.FC = () => {
  const { demoMode, refresh } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();

  const [mode, setMode] = useState<'guest' | 'staff'>('guest');
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [phone, setPhone] = useState('');
  const [password, setPassword] = useState('');
  const [inviteToken, setInviteToken] = useState('');
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const res = await apiRequest<any>('/api/auth/register', {
        method: 'POST',
        body: { name, email, phone, password },
      });
      await refresh();
      pushToast(res.message || 'Account created!', 'success');
      navigate(res.redirect_url || '/dashboard');
    } catch (err: any) {
      pushToast(err?.message || 'Registration failed', 'error');
    } finally {
      setBusy(false);
    }
  };

  const redeemInvite = async (e: React.FormEvent) => {
    e.preventDefault();
    const tok = inviteToken.trim();
    if (!tok) return;
    try {
      await apiRequest(`/api/invite/${encodeURIComponent(tok)}`);
      navigate(`/invite/${encodeURIComponent(tok)}`);
    } catch (err: any) {
      pushToast(err?.message || 'Invalid or expired invitation token', 'error');
    }
  };

  return (
    <AppShell title="Create account" publicLayout fullBleed>
      <div className="auth-split">
        <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 16, maxWidth: 460, width: '100%', margin: '0 auto' }}>
          <Link to="/" className="brand-mark">
            <BrandCrest />
            <span className="brand-title" style={{ fontSize: '1.15rem' }}>Nur-e-Haya</span>
          </Link>
          <h1 style={{ margin: 0, fontSize: '2.1rem' }}>Join Nur-e-Haya.</h1>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 4, background: 'var(--surface-2)', padding: 4, borderRadius: 999, border: '1px solid var(--border)' }}>
            <button type="button" className="btn btn-sm" style={{ border: 'none', background: mode === 'guest' ? 'var(--surface)' : 'transparent', color: mode === 'guest' ? 'var(--text)' : 'var(--text-2)' }} onClick={() => setMode('guest')}>
              <UserCheck size={15} /> Guest
            </button>
            <button type="button" className="btn btn-sm" style={{ border: 'none', background: mode === 'staff' ? 'var(--surface)' : 'transparent', color: mode === 'staff' ? 'var(--text)' : 'var(--text-2)' }} onClick={() => setMode('staff')}>
              <UserPlus size={15} /> Staff Invite
            </button>
          </div>

          {mode === 'guest' ? (
            <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div className="form-field">
                <label className="form-label">Full Name *</label>
                <input className="input" required value={name} onChange={(e) => setName(e.target.value)} placeholder="Aarav Sharma" />
              </div>
              <div className="form-field">
                <label className="form-label">Email Address *</label>
                <input className="input" type="email" required value={email} onChange={(e) => setEmail(e.target.value)} placeholder="aarav@example.com" />
              </div>
              <div className="form-field">
                <label className="form-label">Mobile Number</label>
                <input className="input" type="tel" value={phone} onChange={(e) => setPhone(e.target.value)} placeholder="+91 98765 43210" />
              </div>
              <div className="form-field">
                <label className="form-label">Password (8+ characters) *</label>
                <input className="input" type="password" minLength={8} required value={password} onChange={(e) => setPassword(e.target.value)} />
              </div>
              <button type="submit" className="btn btn-primary" disabled={busy}>
                {busy ? 'Creating...' : 'Create Guest Account'}
              </button>
            </form>
          ) : (
            <form onSubmit={redeemInvite} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <p style={{ margin: 0, fontSize: '0.88rem', color: 'var(--text-2)' }}>
                Staff roles are invite-only for security. Enter the token issued by your administrator.
              </p>
              <div className="form-field">
                <label className="form-label">Invitation Token</label>
                <input className="input" required value={inviteToken} onChange={(e) => setInviteToken(e.target.value)} placeholder="e.g. inv_demo_hsk_123" />
              </div>
              {demoMode && (
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => setInviteToken('inv_demo_hsk_123')}>
                  Use Demo Invite (Housekeeping: inv_demo_hsk_123)
                </button>
              )}
              <button type="submit" className="btn btn-primary">Verify Token &amp; Continue</button>
            </form>
          )}

          <div style={{ fontSize: '0.86rem', color: 'var(--text-2)' }}>
            Already have an account? <Link to="/login" style={{ color: 'var(--teal)', fontWeight: 600 }}>Sign in</Link>
          </div>
        </div>
        <div className="auth-photo-panel">
          <img src="/static/images/suite-room.webp" alt="Nur-e-Haya Royal Suite" />
        </div>
      </div>
    </AppShell>
  );
};

export const ForgotPasswordPage: React.FC = () => {
  const { pushToast } = useToast();
  const [step, setStep] = useState<'req' | 'reset'>('req');
  const [email, setEmail] = useState('');
  const [otp, setOtp] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [devOtp, setDevOtp] = useState<string | null>(null);

  const sendOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/auth/forgot-password', { method: 'POST', body: { email } });
      if (res.dev_otp) setDevOtp(res.dev_otp);
      pushToast(res.message || 'Reset OTP sent', 'success');
      setStep('reset');
    } catch (err: any) {
      pushToast(err?.message || 'Error sending reset code', 'error');
    }
  };

  const resetPw = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>('/api/auth/reset-password', {
        method: 'POST',
        body: { email, otp, new_password: newPassword },
      });
      pushToast(res.message || 'Password updated!', 'success');
    } catch (err: any) {
      pushToast(err?.message || 'Reset failed', 'error');
    }
  };

  return (
    <AppShell title="Password Recovery" publicLayout>
      <div className="card" style={{ maxWidth: 480, margin: '18px auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
        <h1 style={{ margin: 0, fontSize: '1.8rem' }}>Reset password.</h1>
        {devOtp && (
          <div className="card-muted" style={{ color: 'var(--teal)', fontWeight: 600 }}>
            Demo Reset OTP: {devOtp}
          </div>
        )}
        {step === 'req' ? (
          <form onSubmit={sendOtp} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="form-field">
              <label className="form-label">Registered Email</label>
              <input className="input" type="email" required value={email} onChange={(e) => setEmail(e.target.value)} />
            </div>
            <button type="submit" className="btn btn-primary">Send Reset Code</button>
          </form>
        ) : (
          <form onSubmit={resetPw} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="form-field">
              <label className="form-label">6-Digit Code</label>
              <input className="input" required value={otp} onChange={(e) => setOtp(e.target.value)} />
            </div>
            <div className="form-field">
              <label className="form-label">New Password (8+ chars)</label>
              <input className="input" type="password" minLength={8} required value={newPassword} onChange={(e) => setNewPassword(e.target.value)} />
            </div>
            <button type="submit" className="btn btn-primary">Update Password</button>
          </form>
        )}
      </div>
    </AppShell>
  );
};

export const StaffInviteAcceptPage: React.FC = () => {
  const { token = '' } = useParams();
  const { refresh } = useAuth();
  const { pushToast } = useToast();
  const navigate = useNavigate();
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const [confirm, setConfirm] = useState('');

  const accept = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      const res = await apiRequest<any>(`/api/invite/${encodeURIComponent(token)}/accept`, {
        method: 'POST',
        body: { name, password, confirm_password: confirm },
      });
      await refresh();
      pushToast(res.message || 'Staff account activated!', 'success');
      navigate(res.redirect_url || '/dashboard');
    } catch (err: any) {
      pushToast(err?.message || 'Unable to accept invite', 'error');
    }
  };

  return (
    <AppShell title="Staff Onboarding" publicLayout>
      <div className="card" style={{ maxWidth: 480, margin: '18px auto', display: 'flex', flexDirection: 'column', gap: 12 }}>
        <h1 style={{ margin: 0, fontSize: '1.8rem' }}>Activate staff account.</h1>
        <p style={{ margin: 0, color: 'var(--text-2)', fontSize: '0.88rem' }}>
          Password policy: minimum 10 characters with at least 1 digit and 1 symbol.
        </p>
        <form onSubmit={accept} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="form-field">
            <label className="form-label">Your Full Name</label>
            <input className="input" required value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Staff Password</label>
            <input className="input" type="password" minLength={10} required value={password} onChange={(e) => setPassword(e.target.value)} />
          </div>
          <div className="form-field">
            <label className="form-label">Confirm Password</label>
            <input className="input" type="password" minLength={10} required value={confirm} onChange={(e) => setConfirm(e.target.value)} />
          </div>
          <button type="submit" className="btn btn-primary">Activate &amp; Sign In</button>
        </form>
      </div>
    </AppShell>
  );
};
