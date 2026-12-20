import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { formatInr, statusTone } from './lib/format';
import { sanitizeDecimalInput } from './components/CatalogProposalSection';
import { diningImageUrl, facilityImageUrl, roomImageUrl } from './lib/media';
import { getNavForRole } from './lib/navConfig';
import App from './App';

describe('INR formatter & status helpers', () => {
  it('formats Indian digit grouping accurately', () => {
    expect(formatInr(2500)).toBe('₹2,500');
    expect(formatInr(1234567.5)).toBe('₹12,34,567.50');
    expect(formatInr(-50000)).toBe('-₹50,000');
  });

  it('maps operational statuses to Quiet tones', () => {
    expect(statusTone('available')).toBe('ok');
    expect(statusTone('cleaning')).toBe('warn');
    expect(statusTone('maintenance')).toBe('bad');
  });

  it('resolves room, dining, and spa photography paths with local fallbacks', () => {
    expect(roomImageUrl('Single Room')).toBe('/static/images/single-room.jpg');
    expect(roomImageUrl('Deluxe Double')).toBe('/static/images/double-room.webp');
    expect(roomImageUrl('Royal Suite')).toBe('/static/images/suite-room.webp');
    expect(roomImageUrl('Luxury Villa')).toBe('/static/images/luxury-room.jpg');
    expect(roomImageUrl({ type: 'Deluxe Double', image: 'data:image/jpeg;base64,xyz' })).toBe('data:image/jpeg;base64,xyz');
    expect(roomImageUrl(undefined)).toBe('/static/images/default-room.png');
    expect(diningImageUrl({ img: 'https://images.unsplash.com/photo-1544025162-d76694265947' })).toContain('unsplash');
    expect(diningImageUrl(null)).toBe('/static/images/dish-fallback.svg');
    expect(facilityImageUrl({ image: 'https://images.unsplash.com/photo-1544161515-4ab6ce6db874' })).toContain('unsplash');
    expect(facilityImageUrl(null)).toBe('/static/images/spa-fallback.svg');
  });
});

describe('Role-based navigation & Mobile Bottom Tabs', () => {
  it('always provides 4 bottom tabs for every role plus drawer menu trigger', () => {
    for (const r of ['guest', 'front_desk', 'chef', 'housekeeping', 'spa', 'manager', 'admin', 'super_admin']) {
      const nav = getNavForRole(r, true);
      expect(nav.bottomTabs.length).toBe(4);
      expect(nav.sections.length).toBeGreaterThan(0);
    }
  });
});

describe('SPA Landing & Mobile Shell', () => {
  beforeEach(() => {
    globalThis.fetch = vi.fn().mockResolvedValue({
      ok: true,
      headers: new Headers(),
      text: async () => JSON.stringify({
        ok: true,
        data: { authenticated: false, role: 'guest', demo_mode: true, demo_password: 'Hotel@123', csrf_token: 'abc' },
      }),
    }) as any;
  });

  it('renders Nur-e-Haya landing page and mobile bottom thumb navigation', async () => {
    render(<App />);
    expect(await screen.findByText(/A quieter way to stay\./i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Quick thumb navigation/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Toggle Concierge Assistant/i)).toBeInTheDocument();
  });

  it('opens and closes accessible mobile navigation drawer', async () => {
    window.history.pushState({}, '', '/');
    render(<App />);
    const openBtn = await screen.findByLabelText(/Open navigation menu/i);
    fireEvent.click(openBtn);
    expect(screen.getByRole('dialog', { name: /Mobile menu/i })).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText(/Close navigation menu/i));
    expect(screen.queryByRole('dialog', { name: /Mobile menu/i })).not.toBeInTheDocument();
  });

  it('supports Staff Invite tab on /signup with pre-filled demo invite token', async () => {
    window.history.pushState({}, '', '/signup');
    render(<App />);
    const staffTab = await screen.findByRole('button', { name: /Staff Invite/i });
    fireEvent.click(staffTab);
    const demoBtn = await screen.findByRole('button', { name: /Use Demo Invite/i });
    fireEvent.click(demoBtn);
    expect(screen.getByDisplayValue('inv_demo_hsk_123')).toBeInTheDocument();
  });

  it('opens Concierge Chatbot and handles message responses without falling back to error text', async () => {
    window.history.pushState({}, '', '/');
    globalThis.fetch = vi.fn().mockImplementation(async (input: RequestInfo | URL) => {
      const url = String(input);
      if (url.includes('/api/chatbot/history')) {
        return { ok: true, headers: new Headers(), text: async () => JSON.stringify({ success: true, history: [] }) };
      }
      if (url.includes('/api/chatbot/message')) {
        return {
          ok: true,
          headers: new Headers(),
          text: async () => JSON.stringify({
            success: true,
            response: 'Abhyanga Full-Body Warm Herbal Oil Massage is ₹3,500 (75 mins).',
            intent: 'catalog_facilities',
            suggest_transfer: false,
            suggestions: ['Heated rooftop pool hours'],
          }),
        };
      }
      return {
        ok: true,
        headers: new Headers(),
        text: async () => JSON.stringify({
          ok: true,
          data: { authenticated: false, role: 'guest', demo_mode: true, demo_password: 'Hotel@123', csrf_token: 'abc' },
        }),
      };
    }) as any;

    render(<App />);
    const toggleBtn = await screen.findByLabelText(/Toggle Concierge Assistant/i);
    fireEvent.click(toggleBtn);
    const input = await screen.findByPlaceholderText(/Ask concierge.../i);
    fireEvent.change(input, { target: { value: 'Abhyanga massage' } });
    fireEvent.click(screen.getByLabelText(/Send message/i));
    expect(await screen.findByText(/Abhyanga Full-Body Warm Herbal Oil Massage/i)).toBeInTheDocument();
  });

  it('normalizes decimal inputs without leaving a leading zero before digits', () => {
    expect(sanitizeDecimalInput('')).toBe('');
    expect(sanitizeDecimalInput('0')).toBe('0');
    expect(sanitizeDecimalInput('0200')).toBe('200');
    expect(sanitizeDecimalInput('0045.50')).toBe('45.50');
  });

  it('shows read-only demo accounts on /login even when demo_mode is false', async () => {
    window.history.pushState({}, '', '/login');
    globalThis.fetch = vi.fn().mockResolvedValue({
      ok: true,
      headers: new Headers(),
      text: async () => JSON.stringify({
        ok: true,
        data: { authenticated: false, read_only: false, role: 'guest', demo_mode: false, csrf_token: 'abc' },
      }),
    }) as any;

    render(<App />);
    expect(await screen.findByText(/Demo Accounts \(Read-Only Preview\)/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Preview Read-Only Demo/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^Guest$/ })).toBeInTheDocument();
  });
});
