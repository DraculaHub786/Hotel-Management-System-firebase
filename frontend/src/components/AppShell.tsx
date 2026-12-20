import React, { useEffect, useRef, useState } from 'react';
import { Link, NavLink, useLocation, useNavigate } from 'react-router-dom';
import {
  Activity, AlertTriangle, Award, BarChart3, BedDouble, Bell, BookOpen, Brush, Calendar,
  ChefHat, Clock, Compass, CreditCard, FileText, Home, KeyRound, LayoutDashboard, LogIn,
  LogOut, Mail, Megaphone, Menu, Moon, Package, Search, Settings, Shield, ShieldAlert,
  Shirt, ShoppingBag, Sparkles, Star, Sun, User, UserPlus, Users, Utensils, Wrench, X,
} from 'lucide-react';
import { useAuth } from '../context/AuthContext';
import { useCart } from '../context/CartContext';
import { useTheme } from '../context/ThemeContext';
import { useToast } from '../context/ToastContext';
import { apiRequest } from '../lib/api';
import { getNavForRole } from '../lib/navConfig';
import { ChatbotWidget } from './ChatbotWidget';

export const BrandCrest: React.FC = () => (
  <svg width="24" height="24" viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <path d="M5 20V11C5 6.8 8.1 4 12 4C15.9 4 19 6.8 19 11V20" stroke="var(--teal)" strokeWidth="2.1" strokeLinecap="round" />
    <path d="M8.5 20V11.5C8.5 9.2 10.1 7.6 12 7.6C13.9 7.6 15.5 9.2 15.5 11.5V20" stroke="var(--teal)" strokeWidth="1.7" strokeLinecap="round" opacity="0.7" />
  </svg>
);

function renderIcon(name: string, size = 17) {
  const map: Record<string, React.ReactNode> = {
    home: <Home size={size} />,
    bed: <BedDouble size={size} />,
    utensils: <Utensils size={size} />,
    sparkles: <Sparkles size={size} />,
    calendar: <Calendar size={size} />,
    star: <Star size={size} />,
    logIn: <LogIn size={size} />,
    layoutDashboard: <LayoutDashboard size={size} />,
    activity: <Activity size={size} />,
    barChart: <BarChart3 size={size} />,
    users: <Users size={size} />,
    userPlus: <UserPlus size={size} />,
    mail: <Mail size={size} />,
    creditCard: <CreditCard size={size} />,
    key: <KeyRound size={size} />,
    chefHat: <ChefHat size={size} />,
    brush: <Brush size={size} />,
    shieldAlert: <ShieldAlert size={size} />,
    settings: <Settings size={size} />,
    shield: <Shield size={size} />,
    megaphone: <Megaphone size={size} />,
    fileText: <FileText size={size} />,
    clock: <Clock size={size} />,
    wrench: <Wrench size={size} />,
    moon: <Moon size={size} />,
    bell: <Bell size={size} />,
    package: <Package size={size} />,
    bookOpen: <BookOpen size={size} />,
    shirt: <Shirt size={size} />,
    compass: <Compass size={size} />,
    search: <Search size={size} />,
    user: <User size={size} />,
    award: <Award size={size} />,
  };
  return map[name] ?? <Sparkles size={size} />;
}

const PUBLIC_NAV_PATHS = new Set([
  '/',
  '/landing',
  '/rooms',
  '/menu',
  '/menu/foods',
  '/menu/drinks',
  '/menu/snacks',
  '/facilities',
  '/events/banquets',
  '/reviews',
  '/help',
  '/support',
  '/login',
  '/signup',
  '/register',
  '/forgot-password',
  '/reset-password',
]);

interface AppShellProps {
  title: string;
  publicLayout?: boolean;
  fullBleed?: boolean;
  children: React.ReactNode;
}

export const AppShell: React.FC<AppShellProps> = ({ title, publicLayout, fullBleed, children }) => {
  const { authenticated, readOnly, demoMode, apiUnreachable, user, role, redirectUrl, logout } = useAuth();
  const { count: cartCount } = useCart();
  const { resolved, setPref } = useTheme();
  const { pushToast } = useToast();
  const location = useLocation();
  const navigate = useNavigate();

  const [drawerOpen, setDrawerOpen] = useState(false);
  const [mobileSearchOpen, setMobileSearchOpen] = useState(false);
  const [searchQ, setSearchQ] = useState('');
  const [clockedIn, setClockedIn] = useState(true);
  const closeDrawerRef = useRef<HTMLButtonElement>(null);

  const isPublicRoute =
    publicLayout !== undefined
      ? publicLayout
      : PUBLIC_NAV_PATHS.has(location.pathname) ||
        location.pathname.startsWith('/rooms/') ||
        location.pathname.startsWith('/facilities/') ||
        location.pathname.startsWith('/invite/') ||
        location.pathname.startsWith('/reset-password/');

  const { sections, bottomTabs } = getNavForRole(role, authenticated);
  const isStaff = authenticated && !['guest', 'user', 'member'].includes(role.toLowerCase());

  useEffect(() => {
    setDrawerOpen(false);
    setMobileSearchOpen(false);
  }, [location.pathname]);

  useEffect(() => {
    if (!drawerOpen) return;
    closeDrawerRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setDrawerOpen(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [drawerOpen]);

  const handleSearch = (e: React.FormEvent) => {
    e.preventDefault();
    const clean = searchQ.trim();
    if (clean) {
      navigate(`/search?q=${encodeURIComponent(clean)}`);
      setMobileSearchOpen(false);
    }
  };

  const handleClockToggle = async () => {
    const nextAction = clockedIn ? 'out' : 'in';
    try {
      const res = await apiRequest<any>('/api/staff/shift/clock', {
        method: 'POST',
        body: { action: nextAction },
      });
      setClockedIn(!clockedIn);
      pushToast(res.message || `Clocked ${nextAction}`, 'success');
    } catch (err: any) {
      pushToast(err?.message || 'Unable to punch shift clock', 'error');
    }
  };

  const themePill = (
    <div className="seg-pill" role="group" aria-label="Theme switcher">
      <button type="button" className={resolved === 'light' ? 'active' : ''} onClick={() => setPref('light')} aria-label="Light theme">
        <Sun size={14} />
      </button>
      <button type="button" className={resolved === 'dark' ? 'active' : ''} onClick={() => setPref('dark')} aria-label="Dark theme">
        <Moon size={14} />
      </button>
    </div>
  );

  const offlineBanner = apiUnreachable ? (
    <div
      role="alert"
      style={{
        background: 'var(--bad-soft)',
        color: 'var(--bad)',
        borderBottom: '1px solid var(--bad)',
        padding: '10px 18px',
        fontSize: '0.86rem',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 8,
        textAlign: 'center',
      }}
    >
      <AlertTriangle size={16} />
      <span>Backend API unreachable on port 5000. Run <code>.\start-demo.ps1</code> or start the Rust server on port 5000.</span>
    </div>
  ) : readOnly ? (
    <div
      role="status"
      style={{
        background: 'var(--warn-soft)',
        color: 'var(--warn)',
        borderBottom: '1px solid var(--border)',
        padding: '8px 14px',
        fontSize: '0.82rem',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexWrap: 'wrap',
        gap: 10,
        textAlign: 'center',
      }}
    >
      <span>Demo Preview (Read-Only) — Viewing sample demo data; edits &amp; submissions are disabled.</span>
      <button
        type="button"
        onClick={async () => {
          await logout();
          navigate('/login');
        }}
        style={{
          background: 'transparent',
          border: '1px solid currentColor',
          color: 'inherit',
          borderRadius: 999,
          padding: '2px 10px',
          fontSize: '0.75rem',
          fontWeight: 600,
          cursor: 'pointer',
        }}
      >
        Exit Demo
      </button>
    </div>
  ) : demoMode && authenticated ? (
    <div
      role="status"
      style={{
        background: 'var(--teal-soft)',
        color: 'var(--teal)',
        borderBottom: '1px solid var(--border)',
        padding: '6px 14px',
        fontSize: '0.78rem',
        textAlign: 'center',
      }}
    >
      In-Memory Demo Mode — Edits &amp; approvals affect temporary demo memory only (never Firebase).
    </div>
  ) : null;

  const renderDrawerContent = (mobile = false) => (
    <>
      <div className="sidebar-brand">
        <Link to="/" className="brand-mark">
          <BrandCrest />
          <span className="brand-title">Nur-e-Haya</span>
        </Link>
        {mobile && (
          <button ref={closeDrawerRef} type="button" className="icon-btn" onClick={() => setDrawerOpen(false)} aria-label="Close navigation menu">
            <X size={18} />
          </button>
        )}
      </div>

      {authenticated && user && (
        <div className="sidebar-identity">
          <div className="avatar-circle">{(user.name || user.email || 'U')[0].toUpperCase()}</div>
          <div style={{ minWidth: 0 }}>
            <div style={{ fontWeight: 600, fontSize: '0.86rem', textTransform: 'capitalize', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {role.replace(/_/g, ' ')}
            </div>
            <div style={{ fontSize: '0.73rem', color: 'var(--text-3)' }}>Heritage Wing</div>
          </div>
        </div>
      )}

      <nav className="sidebar-nav" aria-label="Primary navigation">
        {sections.map((sec) => (
          <div key={sec.title}>
            <div className="nav-group-label">{sec.title}</div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              {sec.items.map((item) => (
                <NavLink
                  key={item.to}
                  to={item.to}
                  end={item.to === '/' || item.to === '/admin' || item.to === '/manager'}
                  className={({ isActive }) => `nav-item${isActive ? ' active' : ''}`}
                >
                  {renderIcon(item.icon, 16)}
                  <span>{item.label}</span>
                </NavLink>
              ))}
            </div>
          </div>
        ))}
      </nav>

      <div className="sidebar-footer">
        {authenticated && user ? (
          <>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
              <div className="avatar-circle" style={{ width: 28, height: 28, fontSize: '0.76rem' }}>
                {(user.name || user.email || 'U')[0].toUpperCase()}
              </div>
              <div style={{ minWidth: 0 }}>
                <div style={{ fontSize: '0.8rem', fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {user.name || user.email}
                </div>
                <div style={{ fontSize: '0.7rem', color: 'var(--text-3)', textTransform: 'capitalize' }}>
                  {role.replace(/_/g, ' ')}
                </div>
              </div>
            </div>
            <button
              type="button"
              className="icon-btn"
              title="Sign Out"
              aria-label="Sign Out"
              onClick={async () => {
                await logout();
                navigate('/');
              }}
            >
              <LogOut size={15} />
            </button>
          </>
        ) : (
          <Link to="/login" className="btn btn-primary btn-sm" style={{ width: '100%' }}>
            <LogIn size={15} />
            <span>Sign in</span>
          </Link>
        )}
      </div>
    </>
  );

  const mobileBottomAndDrawer = (
    <>
      {drawerOpen && (
        <>
          <div className="drawer-backdrop" onClick={() => setDrawerOpen(false)} />
          <aside className="mobile-drawer" role="dialog" aria-modal="true" aria-label="Mobile menu">
            {renderDrawerContent(true)}
          </aside>
        </>
      )}

      <nav className="bottom-nav" aria-label="Quick thumb navigation">
        {bottomTabs.map((t) => (
          <NavLink
            key={t.to}
            to={t.to}
            end={t.to === '/' || t.to === '/admin' || t.to === '/manager'}
            className={({ isActive }) => `bottom-nav-item${isActive ? ' active' : ''}`}
          >
            {renderIcon(t.icon, 20)}
            <span>{t.label}</span>
          </NavLink>
        ))}
        <button type="button" className="bottom-nav-item" onClick={() => setDrawerOpen(true)} aria-label="Open full menu">
          <Menu size={20} />
          <span>Menu</span>
        </button>
      </nav>

      <ChatbotWidget />
    </>
  );

  if (isPublicRoute) {
    return (
      <div className="public-shell">
        <header className="public-nav">
          <div className="public-nav-inner">
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0, flexShrink: 0 }}>
              <button type="button" className="hamburger-btn" onClick={() => setDrawerOpen(true)} aria-label="Open navigation menu">
                <Menu size={20} />
              </button>
              <Link to="/" className="brand-mark">
                <BrandCrest />
                <span className="brand-title">Nur-e-Haya</span>
              </Link>
            </div>

            <nav className="public-nav-links" aria-label="Public navigation">
              <NavLink to="/rooms">Stay</NavLink>
              <NavLink to="/menu">Dining</NavLink>
              <NavLink to="/facilities">Spa &amp; wellness</NavLink>
              <NavLink to={authenticated ? '/concierge/request' : '/reviews'}>Concierge</NavLink>
            </nav>

            <div className="public-nav-actions">
              {themePill}
              {cartCount > 0 && (
                <Link to="/cart" className="icon-btn" aria-label="Cart">
                  <ShoppingBag size={16} />
                  <span style={{ position: 'absolute', top: -4, right: -4, background: 'var(--teal)', color: 'var(--teal-ink)', fontSize: '0.68rem', fontWeight: 700, minWidth: 18, height: 18, borderRadius: 999, display: 'grid', placeItems: 'center' }}>
                    {cartCount}
                  </span>
                </Link>
              )}
              {authenticated ? (
                <Link to={redirectUrl || '/dashboard'} className="btn btn-primary btn-sm">My Portal</Link>
              ) : (
                <>
                  <Link to="/login" className="desktop-only" style={{ fontSize: '0.88rem', fontWeight: 600, color: 'var(--teal)' }}>Sign in</Link>
                  <Link to="/rooms" className="btn btn-primary btn-sm public-nav-reserve-btn">Reserve</Link>
                </>
              )}
            </div>
          </div>
        </header>
        {offlineBanner}
        <main className={fullBleed ? '' : 'page-content'}>{children}</main>
        {mobileBottomAndDrawer}
      </div>
    );
  }

  return (
    <div className="app-shell">
      <aside className="sidebar">{renderDrawerContent(false)}</aside>

      <div className="main-area">
        <header className="topbar">
          <div className="topbar-left">
            <button type="button" className="hamburger-btn" onClick={() => setDrawerOpen(true)} aria-label="Open navigation menu">
              <Menu size={20} />
            </button>
            {authenticated && (
              <form onSubmit={handleSearch} className="search-inline desktop-only">
                <Search size={15} color="var(--text-3)" />
                <input value={searchQ} onChange={(e) => setSearchQ(e.target.value)} placeholder="Search rooms, guests, tasks" aria-label="Search property" />
                <span style={{ fontSize: '0.72rem', color: 'var(--text-3)' }}>⌘K</span>
              </form>
            )}
            <span className="mobile-only-title" style={{ fontWeight: 700, fontSize: '1rem' }}>{title}</span>
          </div>

          <div className="topbar-right">
            {authenticated && (
              <button type="button" className="icon-btn" onClick={() => setMobileSearchOpen((v) => !v)} aria-label="Toggle search">
                <Search size={17} />
              </button>
            )}
            {isStaff && (
              <div className="seg-pill desktop-only">
                <button type="button" className={clockedIn ? 'active' : ''} onClick={handleClockToggle}>
                  <span style={{ width: 6, height: 6, borderRadius: 999, background: clockedIn ? 'var(--teal)' : 'var(--text-3)' }} />
                  <span>{clockedIn ? 'On duty' : 'Off duty'}</span>
                </button>
                <button type="button" onClick={handleClockToggle}>
                  <span>{clockedIn ? 'Clock out' : 'Clock in'}</span>
                </button>
              </div>
            )}
            {themePill}
            {authenticated && (
              <Link to="/notifications" className="icon-btn" aria-label="Notifications">
                <Bell size={17} />
              </Link>
            )}
          </div>
        </header>

        {offlineBanner}

        {mobileSearchOpen && (
          <form onSubmit={handleSearch} style={{ padding: '10px 14px', background: 'var(--surface-2)', borderBottom: '1px solid var(--border)', display: 'flex', gap: 8 }}>
            <input className="input" autoFocus value={searchQ} onChange={(e) => setSearchQ(e.target.value)} placeholder="Search room, guest, task..." />
            <button type="submit" className="btn btn-primary btn-sm">Go</button>
          </form>
        )}

        <main className="page-content">{children}</main>
      </div>

      {mobileBottomAndDrawer}
    </div>
  );
};
