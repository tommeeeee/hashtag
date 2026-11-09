/**
 * Native Platform Storage Implementation
 * File: mobile/src/platform/storage/storage.native.ts
 */
import { StorageAdapter, STORAGE_KEYS, NativePersistenceProvider } from './types';

const memoryCache = new Map<string, string>();
let hydrated = false;

// Fallback in-memory persistence provider (used if native storage package is omitted or during tests)
const inMemoryProvider: NativePersistenceProvider = {
  async getItem(key: string): Promise<string | null> {
    return memoryCache.get(key) ?? null;
  },
  async setItem(key: string, value: string): Promise<void> {
    memoryCache.set(key, value);
  },
  async removeItem(key: string): Promise<void> {
    memoryCache.delete(key);
  },
  async clear(): Promise<void> {
    memoryCache.clear();
  },
};

// Pluggable persistence provider with resilient dynamic binding
let persistenceProvider: NativePersistenceProvider = inMemoryProvider;

try {
  // Dynamically resolve @react-native-async-storage/async-storage if installed
  // Using standard require to prevent bundler errors when the package is not installed
  // eslint-disable-next-line @typescript-eslint/no-var-requires
  const req = typeof require !== 'undefined' ? require : null;
  if (req) {
    const asyncStoragePkg = req('@react-native-async-storage/async-storage');
    const AsyncStorage = asyncStoragePkg?.default || asyncStoragePkg;
    if (AsyncStorage && typeof AsyncStorage.getItem === 'function') {
      persistenceProvider = AsyncStorage;
    }
  }
} catch {
  // Native storage package not installed; fallback gracefully to inMemoryProvider
}

/**
 * Allows custom injection of persistence providers (e.g. SecureStore or mock engines in tests)
 */
export function setNativePersistenceProvider(provider: NativePersistenceProvider): void {
  persistenceProvider = provider;
}

export const storage: StorageAdapter = {
  getItemSync(key: string): string | null {
    return memoryCache.get(key) ?? null;
  },

  setItemSync(key: string, value: string): void {
    memoryCache.set(key, value);
    // Non-blocking asynchronous background persistence
    persistenceProvider.setItem(key, value).catch((err: unknown) => {
      if (typeof __DEV__ !== 'undefined' && __DEV__) {
        console.warn(`[PlatformStorage] Failed to persist key "${key}":`, err);
      }
    });
  },

  removeItemSync(key: string): void {
    memoryCache.delete(key);
    // Non-blocking asynchronous background deletion
    persistenceProvider.removeItem(key).catch((err: unknown) => {
      if (typeof __DEV__ !== 'undefined' && __DEV__) {
        console.warn(`[PlatformStorage] Failed to remove key "${key}":`, err);
      }
    });
  },

  clearSync(): void {
    memoryCache.clear();
    if (typeof persistenceProvider.clear === 'function') {
      persistenceProvider.clear().catch((err: unknown) => {
        if (typeof __DEV__ !== 'undefined' && __DEV__) {
          console.warn('[PlatformStorage] Failed to clear persistent storage:', err);
        }
      });
    } else {
      persistenceProvider.removeItem(STORAGE_KEYS.AUTH_TOKEN).catch(() => {});
      persistenceProvider.removeItem(STORAGE_KEYS.CURRENT_USER).catch(() => {});
    }
  },

  async getItemAsync(key: string): Promise<string | null> {
    const cached = memoryCache.get(key);
    if (cached !== undefined) return cached;
    const value = await persistenceProvider.getItem(key);
    if (value !== null) {
      memoryCache.set(key, value);
    }
    return value;
  },

  async setItemAsync(key: string, value: string): Promise<void> {
    memoryCache.set(key, value);
    await persistenceProvider.setItem(key, value);
  },

  async removeItemAsync(key: string): Promise<void> {
    memoryCache.delete(key);
    await persistenceProvider.removeItem(key);
  },

  async clearAsync(): Promise<void> {
    memoryCache.clear();
    if (typeof persistenceProvider.clear === 'function') {
      await persistenceProvider.clear();
    } else {
      await Promise.all([
        persistenceProvider.removeItem(STORAGE_KEYS.AUTH_TOKEN),
        persistenceProvider.removeItem(STORAGE_KEYS.CURRENT_USER),
      ]);
    }
  },

  async initAsync(): Promise<void> {
    await initPlatformStorage();
  },

  isHydrated(): boolean {
    return hydrated;
  },
};

/**
 * Hydrates in-memory storage from persistent storage during app boot.
 */
export async function initPlatformStorage(): Promise<void> {
  try {
    const [token, user] = await Promise.all([
      persistenceProvider.getItem(STORAGE_KEYS.AUTH_TOKEN),
      persistenceProvider.getItem(STORAGE_KEYS.CURRENT_USER),
    ]);
    if (token !== null && token !== undefined) {
      memoryCache.set(STORAGE_KEYS.AUTH_TOKEN, token);
    }
    if (user !== null && user !== undefined) {
      memoryCache.set(STORAGE_KEYS.CURRENT_USER, user);
    }
  } catch (err: unknown) {
    if (typeof __DEV__ !== 'undefined' && __DEV__) {
      console.warn('[PlatformStorage] Failed to hydrate native storage:', err);
    }
  } finally {
    hydrated = true;
  }
}

export function isStorageHydrated(): boolean {
  return hydrated;
}
