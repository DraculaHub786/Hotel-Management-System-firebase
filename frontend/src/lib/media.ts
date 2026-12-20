export function roomImageUrl(
  roomOrType?: string | { type?: string; image?: string; image_url?: string; img?: string } | null,
): string {
  if (roomOrType && typeof roomOrType === 'object') {
    const custom = roomOrType.image || roomOrType.image_url || roomOrType.img || '';
    if (custom.trim()) return custom;
  }
  const typeStr = typeof roomOrType === 'string' ? roomOrType : roomOrType?.type || '';
  const t = typeStr.toLowerCase();
  if (t.includes('luxury') || t.includes('villa')) {
    return '/static/images/luxury-room.jpg';
  }
  if (t.includes('suite') || t.includes('family')) {
    return '/static/images/suite-room.webp';
  }
  if (t.includes('royal')) {
    return '/static/images/luxury-room.jpg';
  }
  if (t.includes('double') || t.includes('deluxe')) {
    return '/static/images/double-room.webp';
  }
  if (t.includes('single') || t.includes('classic') || t.includes('heritage')) {
    return '/static/images/single-room.jpg';
  }
  return '/static/images/default-room.png';
}

export function diningImageUrl(item?: { img?: string; image_url?: string; image?: string } | null): string {
  const src = item?.img || item?.image_url || item?.image || '';
  return src.trim() ? src : '/static/images/dish-fallback.svg';
}

export function facilityImageUrl(fac?: { image?: string; image_url?: string; img?: string } | null): string {
  const src = fac?.image || fac?.image_url || fac?.img || '';
  return src.trim() ? src : '/static/images/spa-fallback.svg';
}

export const SPA_HERO_IMAGE =
  'https://images.unsplash.com/photo-1540555700478-4be289fbecef?auto=format&fit=crop&w=1600&q=80';

export const TRUST_BADGES = {
  pci: '/static/images/pci-compliant.svg',
  ssl: '/static/images/ssl-secure.svg',
};
