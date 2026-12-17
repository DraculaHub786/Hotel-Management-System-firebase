import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';
import { apiRequest, setCsrfToken } from '../lib/api';

export interface UserInfo {
  id?: string;
  email: string;
  name?: string;
  role: string;
  staff_role?: string | null;
  phone?: string;
  loyalty_points?: number;
  membership_tier?: string;
  discount_percent?: number;
  property_id?: string;
}

export interface SessionState {
  loading: boolean;
  apiUnreachable: boolean;
  authenticated: boolean;
  readOnly: boolean;
  user: UserInfo | null;
  role: string;
  redirectUrl: string;
  demoMode: boolean;
  demoPassword: string | null;
  googleClientId: string;
  supportEmail: string;
  supportPhone: string;
  refresh: () => Promise<void>;
  logout: () => Promise<void>;
}

const AuthContext = createContext<SessionState>({
  loading: true,
  apiUnreachable: false,
  authenticated: false,
  readOnly: false,
  user: null,
  role: 'guest',
  redirectUrl: '/',
  demoMode: false,
  demoPassword: null,
  googleClientId: '',
  supportEmail: 'support@nur-e-haya.com',
  supportPhone: '+91 80105 72845',
  refresh: async () => {},
  logout: async () => {},
});

export const AuthProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [loading, setLoading] = useState(true);
  const [apiUnreachable, setApiUnreachable] = useState(false);
  const [data, setData] = useState<Omit<SessionState, 'loading' | 'apiUnreachable' | 'refresh' | 'logout'>>({
    authenticated: false,
    readOnly: false,
    user: null,
    role: 'guest',
    redirectUrl: '/',
    demoMode: false,
    demoPassword: null,
    googleClientId: '',
    supportEmail: 'support@nur-e-haya.com',
    supportPhone: '+91 80105 72845',
  });

  const refresh = useCallback(async () => {
    try {
      const res = await apiRequest<any>('/api/auth/session');
      setApiUnreachable(false);
      if (res?.csrf_token) setCsrfToken(res.csrf_token);
      setData({
        authenticated: Boolean(res?.authenticated),
        readOnly: Boolean(res?.read_only),
        user: res?.user ?? null,
        role: res?.role || res?.user?.role || 'guest',
        redirectUrl: res?.redirect_url || '/dashboard',
        demoMode: Boolean(res?.demo_mode),
        demoPassword: res?.demo_password ?? null,
        googleClientId: res?.google_client_id || '',
        supportEmail: res?.support_email || 'support@nur-e-haya.com',
        supportPhone: res?.support_phone || '+91 80105 72845',
      });
    } catch {
      setApiUnreachable(true);
      setData((prev) => ({ ...prev, authenticated: false, readOnly: false, user: null, role: 'guest' }));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const logout = useCallback(async () => {
    try {
      await apiRequest('/api/auth/logout', { method: 'POST' });
    } finally {
      await refresh();
    }
  }, [refresh]);

  return (
    <AuthContext.Provider value={{ ...data, loading, apiUnreachable, refresh, logout }}>
      {children}
    </AuthContext.Provider>
  );
};

export const useAuth = () => useContext(AuthContext);
