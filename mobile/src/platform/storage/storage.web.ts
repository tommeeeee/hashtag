/**
 * Web Platform Storage Implementation
 * File: mobile/src/platform/storage/storage.web.ts
 */
import { StorageAdapter, STORAGE_KEYS } from './types';

const memoryCache = new Map<string, string>();

/**
 * Safe accessor for window.localStorage that never throws in SSR, Node,
 * or restricted iframe environments.
 */
function safeGetLocalStorage(): Storage | null {
  if (typeof window !== 'undefined' && window.localStorage) {
    try {
      return window.localStorage;
    } catch {
      // In restricted iframes or strict privacy modes, localStorage may throw SecurityError
      return null;
    }
  }
  return null;
}

/**
 * Pre-hydrates the in-memory cache synchronously from localStorage on module initialization.
 */
function initWebCache(): void {
  const storageEngine = safeGetLocalStorage();
  if (storageEngine) {
    try {
      const token = storageEngine.getItem(STORAGE_KEYS.AUTH_TOKEN);
      if (token !== null) {
        memoryCache.set(STORAGE_KEYS.AUTH_TOKEN, token);
      }
      const user = storageEngine.getItem(STORAGE_KEYS.CURRENT_USER);
      if (user !== null) {
        memoryCache.set(STORAGE_KEYS.CURRENT_USER, user);
      }
    } catch {
      // Fallback silently if storage access is restricted
    }
  }
}
initWebCache();

export const storage: StorageAdapter = {
  getItemSync(key: string): string | null {
    const storageEngine = safeGetLocalStorage();
    if (storageEngine) {
      try {
        const val = storageEngine.getItem(key);
        if (val !== null) {
          memoryCache.set(key, val);
          return val;
        } else {
          // If deleted in localStorage externally (e.g. by Playwright or logout), sync memory cache
          memoryCache.delete(key);
          return null;
        }
      } catch {
        return memoryCache.get(key) ?? null;
      }
    }
    return memoryCache.get(key) ?? null;
  },

  setItemSync(key: string, value: string): void {
    memoryCache.set(key, value);
    const storageEngine = safeGetLocalStorage();
    if (storageEngine) {
      try {
        storageEngine.setItem(key, value);
      } catch {
        // Fallback silently if storage quota exceeded or restricted
      }
    }
  },

  removeItemSync(key: string): void {
    memoryCache.delete(key);
    const storageEngine = safeGetLocalStorage();
    if (storageEngine) {
      try {
        storageEngine.removeItem(key);
      } catch {
        // Fallback silently
      }
    }
  },

  clearSync(): void {
    memoryCache.clear();
    const storageEngine = safeGetLocalStorage();
    if (storageEngine) {
      try {
        storageEngine.clear();
      } catch {
        // Fallback silently
      }
    }
  },

  async getItemAsync(key: string): Promise<string | null> {
    return this.getItemSync(key);
  },

  async setItemAsync(key: string, value: string): Promise<void> {
    this.setItemSync(key, value);
  },

  async removeItemAsync(key: string): Promise<void> {
    this.removeItemSync(key);
  },

  async clearAsync(): Promise<void> {
    this.clearSync();
  },

  async initAsync(): Promise<void> {
    initWebCache();
  },

  isHydrated(): boolean {
    return true;
  },
};

export async function initPlatformStorage(): Promise<void> {
  initWebCache();
}

export function isStorageHydrated(): boolean {
  return true;
}
