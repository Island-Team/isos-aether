/**
 * jsdom 环境补丁：vitest 的 jsdom 环境不会把 window.localStorage 暴露成全局，
 * 而组件与部分测试直接使用全局 localStorage，这里补一个内存实现。
 * 只在不存在的浏览器式环境里注入，node 环境的测试保持原样。
 */
if (typeof window !== 'undefined' && typeof globalThis.localStorage === 'undefined') {
  const store = new Map<string, string>();
  const storage: Storage = {
    get length(): number { return store.size; },
    clear(): void { store.clear(); },
    getItem(key: string): string | null { return store.has(key) ? store.get(key)! : null; },
    key(index: number): string | null { return [...store.keys()][index] ?? null; },
    removeItem(key: string): void { store.delete(key); },
    setItem(key: string, value: string): void { store.set(String(key), String(value)); },
  };
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: storage });
}
