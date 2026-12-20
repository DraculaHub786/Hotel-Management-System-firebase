import React, { useRef, useState } from 'react';
import { ImagePlus, Trash2 } from 'lucide-react';

interface ImagePickerFieldProps {
  label?: string;
  value: string;
  onChange: (nextUrlOrDataUri: string) => void;
  placeholder?: string;
}

async function compressImageToDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error('Could not read selected file.'));
    reader.onload = () => {
      const rawDataUrl = String(reader.result || '');
      const img = new Image();
      img.onerror = () => resolve(rawDataUrl);
      img.onload = () => {
        try {
          const maxDim = 860;
          const scale = Math.min(1, maxDim / Math.max(img.width || 1, img.height || 1));
          const w = Math.max(1, Math.round((img.width || maxDim) * scale));
          const h = Math.max(1, Math.round((img.height || maxDim) * scale));
          const canvas = document.createElement('canvas');
          canvas.width = w;
          canvas.height = h;
          const ctx = canvas.getContext('2d');
          if (!ctx) {
            resolve(rawDataUrl);
            return;
          }
          ctx.drawImage(img, 0, 0, w, h);
          const jpeg = canvas.toDataURL('image/jpeg', 0.82);
          resolve(jpeg.length < rawDataUrl.length ? jpeg : rawDataUrl);
        } catch {
          resolve(rawDataUrl);
        }
      };
      img.src = rawDataUrl;
    };
    reader.readAsDataURL(file);
  });
}

export const ImagePickerField: React.FC<ImagePickerFieldProps> = ({
  label = 'Attach Photo (Upload File or Paste URL)',
  value,
  onChange,
  placeholder = 'https://... or attach photo below',
}) => {
  const fileRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [errMsg, setErrMsg] = useState('');

  const handleFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setErrMsg('');
    if (!file.type.startsWith('image/')) {
      setErrMsg('Please choose a valid image file (PNG, JPG, WebP).');
      return;
    }
    setBusy(true);
    try {
      const dataUri = await compressImageToDataUrl(file);
      if (dataUri.length > 850_000) {
        setErrMsg('Compressed image is still over 600 KB; please pick a smaller photo or paste an image URL.');
        return;
      }
      onChange(dataUri);
    } catch (err: any) {
      setErrMsg(err?.message || 'Unable to attach image.');
    } finally {
      setBusy(false);
      if (fileRef.current) fileRef.current.value = '';
    }
  };

  return (
    <div className="form-field" style={{ gap: 6 }}>
      <label className="form-label">{label}</label>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
        <input
          className="input"
          style={{ flex: '1 1 200px' }}
          placeholder={placeholder}
          value={value.startsWith('data:image/') ? 'Attached photo ready (data URI)' : value}
          readOnly={value.startsWith('data:image/')}
          onChange={(e) => {
            setErrMsg('');
            onChange(e.target.value);
          }}
        />
        <input
          ref={fileRef}
          type="file"
          accept="image/*"
          onChange={handleFile}
          style={{ display: 'none' }}
          aria-label={label}
        />
        <button
          type="button"
          className="btn btn-secondary btn-sm"
          disabled={busy}
          onClick={() => fileRef.current?.click()}
        >
          <ImagePlus size={15} /> {busy ? 'Processing...' : 'Attach Image'}
        </button>
        {value && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => {
              setErrMsg('');
              onChange('');
            }}
            aria-label="Remove attached image"
          >
            <Trash2 size={14} /> Clear
          </button>
        )}
      </div>

      {errMsg && <div style={{ fontSize: '0.78rem', color: 'var(--bad)' }}>{errMsg}</div>}

      {value && (
        <div style={{ marginTop: 4, display: 'flex', alignItems: 'center', gap: 10 }}>
          <img
            src={value}
            alt="Preview"
            style={{ width: 88, height: 60, objectFit: 'cover', borderRadius: 10, border: '1px solid var(--border)' }}
          />
          <span style={{ fontSize: '0.76rem', color: 'var(--text-3)' }}>Live thumbnail preview</span>
        </div>
      )}
    </div>
  );
};
