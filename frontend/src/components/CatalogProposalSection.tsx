import React, { useEffect, useState } from 'react';
import { CheckCircle2, Clock, Plus, Sparkles, Utensils, XCircle } from 'lucide-react';
import { ImagePickerField } from './ImagePickerField';
import { Modal } from './Modal';
import { StatusPill } from './StatusPill';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import { useSync } from '../hooks/useSync';
import { apiRequest } from '../lib/api';
import { formatInr } from '../lib/format';

export function sanitizeDecimalInput(raw: string): string {
  const cleaned = raw.replace(/[^0-9.]/g, '');
  const parts = cleaned.split('.');
  const normalized = parts.length > 2 ? `${parts[0]}.${parts.slice(1).join('')}` : cleaned;
  if (normalized.length > 1 && normalized[0] === '0' && normalized[1] !== '.') {
    return normalized.replace(/^0+/, '') || '0';
  }
  return normalized;
}

export type ProposalKind = 'menu' | 'facility' | 'room';

interface CatalogProposalSectionProps {
  defaultType: ProposalKind;
  allowTypeSwitch?: boolean;
  title?: string;
  subtitle?: string;
  buttonLabel?: string;
}

export const CatalogProposalSection: React.FC<CatalogProposalSectionProps> = ({
  defaultType,
  allowTypeSwitch = false,
  title = 'Propose New Catalog Addition',
  subtitle = 'Submitted items are forwarded directly to Admin & Super Admin for acceptance before going live.',
  buttonLabel,
}) => {
  const { readOnly } = useAuth();
  const { pushToast } = useToast();
  const [proposals, setProposals] = useState<any[]>([]);
  const [open, setOpen] = useState(false);
  const [ptype, setPtype] = useState<ProposalKind>(defaultType);
  const [busy, setBusy] = useState(false);

  const [form, setForm] = useState({
    name: '',
    number: '',
    category: defaultType === 'facility' ? 'Ayurvedic Spa & Wellness' : defaultType === 'room' ? 'Deluxe Suite' : 'Mains',
    price: defaultType === 'room' ? '4500' : defaultType === 'facility' ? '3200' : '480',
    description: '',
    recipe_notes: '',
    prep: '20 mins',
    is_veg: true,
    duration: '60 mins',
    location: 'Floor 3, Wellness Wing',
    slots: '09:00 AM, 11:30 AM, 03:00 PM, 06:00 PM',
    wing: 'Heritage Wing',
    floor: '2',
    capacity: '2',
    amenities: 'WiFi, AC, Smart TV, Rain Shower',
    image: '',
  });

  const load = () => {
    apiRequest<any[]>('/api/proposals')
      .then(setProposals)
      .catch(() => {});
  };

  useEffect(() => {
    load();
  }, []);
  useSync(['proposals', 'catalog'], () => load());

  const resetForType = (nextType: ProposalKind) => {
    setPtype(nextType);
    setForm((prev) => ({
      ...prev,
      name: '',
      number: '',
      description: '',
      recipe_notes: '',
      image: '',
      category: nextType === 'facility' ? 'Ayurvedic Spa & Wellness' : nextType === 'room' ? 'Deluxe Suite' : 'Mains',
      price: nextType === 'room' ? '4500' : nextType === 'facility' ? '3200' : '480',
    }));
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const res = await apiRequest<any>('/api/proposals', {
        method: 'POST',
        body: {
          ...form,
          price: Number(form.price) || 0,
          capacity: Math.max(1, Number(form.capacity) || 2),
          floor: Math.max(1, Number(form.floor) || 1),
          proposal_type: ptype,
        },
      });
      pushToast(res.message || 'Proposal sent to Admin!', 'success');
      setOpen(false);
      resetForType(ptype);
      load();
    } catch (err: any) {
      pushToast(err?.message || 'Unable to submit proposal', 'error');
    } finally {
      setBusy(false);
    }
  };

  const ctaText =
    buttonLabel ||
    (defaultType === 'menu'
      ? 'Propose New Recipe / Dish'
      : defaultType === 'facility'
        ? 'Propose Spa / Wellness Service'
        : 'Propose Room / Feature');

  return (
    <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
        <div>
          <strong style={{ fontSize: '1.05rem', display: 'inline-flex', alignItems: 'center', gap: 8 }}>
            {defaultType === 'menu' ? <Utensils size={17} color="var(--teal)" /> : <Sparkles size={17} color="var(--teal)" />}
            {title}
          </strong>
          <div style={{ fontSize: '0.84rem', color: 'var(--text-2)', marginTop: 2 }}>{subtitle}</div>
        </div>
        <button
          type="button"
          className="btn btn-primary btn-sm"
          disabled={readOnly}
          title={readOnly ? 'Disabled in read-only demo preview' : undefined}
          onClick={() => {
            resetForType(defaultType);
            setOpen(true);
          }}
        >
          <Plus size={15} /> {ctaText}
        </button>
      </div>

      {proposals.length > 0 && (
        <div className="grid-cards">
          {proposals.slice(0, 6).map((p) => (
            <div key={p.id} className="card-muted" style={{ display: 'flex', gap: 12, alignItems: 'flex-start' }}>
              {p.image && (
                <img
                  src={p.image}
                  alt={p.name}
                  style={{ width: 64, height: 64, objectFit: 'cover', borderRadius: 10, flexShrink: 0 }}
                />
              )}
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                  <strong style={{ fontSize: '0.92rem', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {p.name}
                  </strong>
                  <StatusPill status={p.status || 'pending'} />
                </div>
                <div style={{ fontSize: '0.8rem', color: 'var(--text-2)', marginTop: 2 }}>
                  <span style={{ textTransform: 'capitalize' }}>{p.proposal_type}</span> · {formatInr(p.price)}
                </div>
                {p.description && (
                  <div style={{ fontSize: '0.78rem', color: 'var(--text-3)', marginTop: 4 }}>{p.description}</div>
                )}
                {p.admin_note && (
                  <div style={{ fontSize: '0.76rem', color: 'var(--teal)', marginTop: 4, display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                    {p.status === 'approved' ? <CheckCircle2 size={12} /> : p.status === 'rejected' ? <XCircle size={12} /> : <Clock size={12} />}
                    Admin note: {p.admin_note}
                  </div>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      <Modal open={open} title={ctaText} onClose={() => setOpen(false)}>
        <form onSubmit={submit} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {allowTypeSwitch && (
            <div className="form-field">
              <label className="form-label">Proposal Category</label>
              <select className="select" value={ptype} onChange={(e) => resetForType(e.target.value as ProposalKind)}>
                <option value="menu">Dining Dish / Chef Recipe</option>
                <option value="facility">Spa, Wellness or Property Feature</option>
                <option value="room">Suite / Room Inventory</option>
              </select>
            </div>
          )}

          {ptype === 'room' && (
            <div className="form-field">
              <label className="form-label">Room Number *</label>
              <input
                className="input"
                required
                placeholder="e.g. 505"
                value={form.number}
                onChange={(e) => setForm({ ...form, number: e.target.value })}
              />
            </div>
          )}

          <div className="form-field">
            <label className="form-label">
              {ptype === 'menu' ? 'Dish / Recipe Name *' : ptype === 'facility' ? 'Spa / Feature Name *' : 'Room Type / Suite Title *'}
            </label>
            <input
              className="input"
              required
              placeholder={
                ptype === 'menu'
                  ? 'e.g. Saffron Kashmiri Pulao'
                  : ptype === 'facility'
                    ? 'e.g. Ayurvedic Shirodhara Detox'
                    : 'e.g. Royal Terrace Suite'
              }
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
            />
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
            <div className="form-field">
              <label className="form-label">Category</label>
              {ptype === 'menu' ? (
                <select className="select" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })}>
                  <option>Starters</option>
                  <option>Mains</option>
                  <option>Desserts</option>
                  <option>Beverages</option>
                  <option>Snacks</option>
                </select>
              ) : (
                <input
                  className="input"
                  value={form.category}
                  onChange={(e) => setForm({ ...form, category: e.target.value })}
                />
              )}
            </div>

            <div className="form-field">
              <label className="form-label" htmlFor="proposal-price">Price (₹) *</label>
              <input
                id="proposal-price"
                className="input"
                type="text"
                inputMode="decimal"
                required
                placeholder="e.g. 200"
                value={form.price}
                onChange={(e) => setForm({ ...form, price: sanitizeDecimalInput(e.target.value) })}
              />
            </div>
          </div>

          {ptype === 'menu' && (
            <div style={{ display: 'flex', gap: 12, alignItems: 'center', flexWrap: 'wrap' }}>
              <div className="form-field" style={{ flex: '1 1 130px' }}>
                <label className="form-label">Prep Time</label>
                <input className="input" value={form.prep} onChange={(e) => setForm({ ...form, prep: e.target.value })} />
              </div>
              <label style={{ display: 'flex', alignItems: 'center', gap: 8, paddingTop: 18 }}>
                <input type="checkbox" checked={form.is_veg} onChange={(e) => setForm({ ...form, is_veg: e.target.checked })} />
                Pure Vegetarian
              </label>
            </div>
          )}

          {ptype === 'facility' && (
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
              <div className="form-field">
                <label className="form-label">Duration</label>
                <input className="input" value={form.duration} onChange={(e) => setForm({ ...form, duration: e.target.value })} />
              </div>
              <div className="form-field">
                <label className="form-label">Location</label>
                <input className="input" value={form.location} onChange={(e) => setForm({ ...form, location: e.target.value })} />
              </div>
            </div>
          )}

          {ptype === 'room' && (
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
              <div className="form-field">
                <label className="form-label">Wing</label>
                <input className="input" value={form.wing} onChange={(e) => setForm({ ...form, wing: e.target.value })} />
              </div>
              <div className="form-field">
                <label className="form-label">Floor / Capacity</label>
                <input
                  className="input"
                  type="text"
                  inputMode="numeric"
                  value={form.capacity}
                  onChange={(e) => setForm({ ...form, capacity: sanitizeDecimalInput(e.target.value).replace(/\./g, '') })}
                />
              </div>
            </div>
          )}

          <div className="form-field">
            <label className="form-label">Description *</label>
            <textarea
              className="textarea"
              rows={2}
              required
              placeholder="Guest-facing description, key highlights..."
              value={form.description}
              onChange={(e) => setForm({ ...form, description: e.target.value })}
            />
          </div>

          {ptype === 'menu' && (
            <div className="form-field">
              <label className="form-label">Recipe Notes &amp; Key Ingredients (for Admin Review)</label>
              <textarea
                className="textarea"
                rows={2}
                placeholder="Ingredients, allergens, plating notes..."
                value={form.recipe_notes}
                onChange={(e) => setForm({ ...form, recipe_notes: e.target.value })}
              />
            </div>
          )}

          <ImagePickerField
            label="Attach Photo (Optional)"
            value={form.image}
            onChange={(url) => setForm({ ...form, image: url })}
          />

          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? 'Sending to Admin...' : 'Submit Proposal to Admin'}
          </button>
        </form>
      </Modal>
    </section>
  );
};
