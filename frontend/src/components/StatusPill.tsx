import React from 'react';
import { statusTone } from '../lib/format';

export const StatusPill: React.FC<{ status?: string | null; label?: string }> = ({ status, label }) => {
  const text = label || (status || 'unknown').replace(/_/g, ' ');
  const tone = statusTone(status);
  return <span className={`pill pill-${tone}`}>{text}</span>;
};
