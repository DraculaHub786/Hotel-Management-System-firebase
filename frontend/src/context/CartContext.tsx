import React, { createContext, useContext, useEffect, useState } from 'react';

export interface CartItem {
  id: string;
  type: 'room' | 'dining' | 'facility';
  name: string;
  unit_price: number;
  qty: number;
  nights?: number;
  check_in?: string;
  check_out?: string;
  meta?: string;
}

interface CartCtx {
  items: CartItem[];
  count: number;
  subtotal: number;
  addItem: (item: CartItem) => void;
  updateQty: (id: string, type: string, qty: number) => void;
  removeItem: (id: string, type: string) => void;
  clearCart: () => void;
}

const CartContext = createContext<CartCtx>({
  items: [],
  count: 0,
  subtotal: 0,
  addItem: () => {},
  updateQty: () => {},
  removeItem: () => {},
  clearCart: () => {},
});

const STORAGE_KEY = 'nh_cart_v2';

export const CartProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [items, setItems] = useState<CartItem[]>(() => {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      return raw ? JSON.parse(raw) : [];
    } catch {
      return [];
    }
  });

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
    } catch {}
  }, [items]);

  const addItem = (item: CartItem) => {
    setItems((prev) => {
      const idx = prev.findIndex((i) => i.id === item.id && i.type === item.type);
      if (idx >= 0) {
        const next = [...prev];
        next[idx] = { ...next[idx], qty: Math.min(25, next[idx].qty + item.qty), nights: item.nights ?? next[idx].nights };
        return next;
      }
      return [...prev, item];
    });
  };

  const updateQty = (id: string, type: string, qty: number) => {
    if (qty <= 0) {
      removeItem(id, type);
      return;
    }
    setItems((prev) => prev.map((i) => (i.id === id && i.type === type ? { ...i, qty: Math.min(25, qty) } : i)));
  };

  const removeItem = (id: string, type: string) => {
    setItems((prev) => prev.filter((i) => !(i.id === id && i.type === type)));
  };

  const clearCart = () => setItems([]);

  const count = items.reduce((sum, i) => sum + i.qty, 0);
  const subtotal = items.reduce((sum, i) => sum + i.unit_price * i.qty * (i.type === 'room' ? (i.nights || 1) : 1), 0);

  return (
    <CartContext.Provider value={{ items, count, subtotal, addItem, updateQty, removeItem, clearCart }}>
      {children}
    </CartContext.Provider>
  );
};

export const useCart = () => useContext(CartContext);
