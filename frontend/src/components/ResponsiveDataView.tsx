import React from 'react';

export interface ColumnDef<T> {
  key: string;
  header: string;
  render: (row: T) => React.ReactNode;
  hideOnMobileCard?: boolean;
}

interface ResponsiveDataViewProps<T> {
  rows: T[];
  columns: ColumnDef<T>[];
  keyField?: (row: T, idx: number) => string;
  mobileTitle: (row: T) => React.ReactNode;
  mobileSubtitle?: (row: T) => React.ReactNode;
  mobileActions?: (row: T) => React.ReactNode;
  emptyText?: string;
}

export function ResponsiveDataView<T>({
  rows,
  columns,
  keyField,
  mobileTitle,
  mobileSubtitle,
  mobileActions,
  emptyText = 'No records to display.',
}: ResponsiveDataViewProps<T>) {
  if (!rows.length) {
    return (
      <div className="card-muted" style={{ textAlign: 'center', padding: 28, color: 'var(--text-2)' }}>
        {emptyText}
      </div>
    );
  }

  return (
    <>
      <div className="table-wrap desktop-table-wrap">
        <table className="data-table">
          <thead>
            <tr>
              {columns.map((c) => (
                <th key={c.key}>{c.header}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, idx) => (
              <tr key={keyField ? keyField(row, idx) : idx}>
                {columns.map((c) => (
                  <td key={c.key}>{c.render(row)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="mobile-card-list">
        {rows.map((row, idx) => (
          <div className="card" key={keyField ? keyField(row, idx) : idx} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 8 }}>
              <div style={{ minWidth: 0 }}>
                <div style={{ fontWeight: 700, fontSize: '0.98rem', wordBreak: 'break-word' }}>{mobileTitle(row)}</div>
                {mobileSubtitle && (
                  <div style={{ fontSize: '0.8rem', color: 'var(--text-2)', marginTop: 2 }}>{mobileSubtitle(row)}</div>
                )}
              </div>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 8 }}>
              {columns
                .filter((c) => !c.hideOnMobileCard)
                .map((c) => (
                  <div key={c.key} style={{ minWidth: 0 }}>
                    <div style={{ fontSize: '0.7rem', textTransform: 'uppercase', color: 'var(--text-3)' }}>{c.header}</div>
                    <div style={{ fontSize: '0.86rem', wordBreak: 'break-word' }}>{c.render(row)}</div>
                  </div>
                ))}
            </div>
            {mobileActions && (
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, paddingTop: 6, borderTop: '1px solid var(--border)' }}>
                {mobileActions(row)}
              </div>
            )}
          </div>
        ))}
      </div>
    </>
  );
}
