import React, { createContext, useCallback, useEffect, useRef, useState } from 'react';

function readOrder(key: string): string[] {
  try {
    const ids = JSON.parse(localStorage.getItem(key) ?? '[]');
    if (Array.isArray(ids) && ids.every((id) => typeof id === 'string')) return [...new Set(ids)];
  } catch {
    // Keep the stack usable with corrupt or unavailable storage.
  }
  return [];
}

export const MonitorStack = createContext<{
  order: string[];
  raise: (id: string, opening?: boolean) => void;
} | null>(null);

/** Keep DOM order stable so raising a window never remounts a camera or editor. */
export function MonitorStackProvider({
  storageKey,
  children,
}: React.PropsWithChildren<{ storageKey: string }>) {
  const key = storageKey + ':stack';
  const [order, setOrder] = useState(() => readOrder(key));
  const restoring = useRef(true);
  useEffect(() => {
    restoring.current = false;
    return () => {
      restoring.current = true;
    };
  }, []);
  const raise = useCallback((id: string, opening = false) => {
    // Initial mounts recover their saved positions. Later mounts are newly opened.
    const restore = opening && restoring.current;
    setOrder((previous) => {
      if (previous[previous.length - 1] === id || (restore && previous.includes(id)))
        return previous;
      return [...previous.filter((other) => other !== id), id];
    });
  }, []);
  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(order));
    } catch {
      // Optional persistence.
    }
  }, [key, order]);
  return <MonitorStack.Provider value={{ order, raise }}>{children}</MonitorStack.Provider>;
}
