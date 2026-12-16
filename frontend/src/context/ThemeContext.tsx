import React, { createContext, useContext, useEffect, useState } from 'react';

export type ThemePref = 'light' | 'dark' | 'auto';

interface ThemeCtx {
  pref: ThemePref;
  resolved: 'light' | 'dark';
  setPref: (p: ThemePref) => void;
  cycleTheme: () => void;
}

const ThemeContext = createContext<ThemeCtx>({
  pref: 'auto',
  resolved: 'light',
  setPref: () => {},
  cycleTheme: () => {},
});

function resolveTheme(pref: ThemePref): 'light' | 'dark' {
  if (pref === 'dark') return 'dark';
  if (pref === 'light') return 'light';
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'light';
}

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [pref, setPrefState] = useState<ThemePref>(() => {
    const saved = localStorage.getItem('nh_theme_mode') || 'dark';
    return saved === 'light' || saved === 'dark' || saved === 'auto' ? saved : 'dark';
  });
  const [resolved, setResolved] = useState<'light' | 'dark'>(() => resolveTheme(pref));

  useEffect(() => {
    const update = () => {
      const next = resolveTheme(pref);
      setResolved(next);
      document.documentElement.setAttribute('data-theme', next);
      const meta = document.querySelector('meta[name="theme-color"]');
      if (meta) meta.setAttribute('content', next === 'dark' ? '#1B1410' : '#F7F2EA');
    };
    update();
    localStorage.setItem('nh_theme_mode', pref);
    const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
    mq?.addEventListener?.('change', update);
    return () => mq?.removeEventListener?.('change', update);
  }, [pref]);

  const setPref = (p: ThemePref) => setPrefState(p);
  const cycleTheme = () => {
    setPrefState((cur) => (cur === 'light' ? 'dark' : cur === 'dark' ? 'auto' : 'light'));
  };

  return (
    <ThemeContext.Provider value={{ pref, resolved, setPref, cycleTheme }}>
      {children}
    </ThemeContext.Provider>
  );
};

export const useTheme = () => useContext(ThemeContext);
