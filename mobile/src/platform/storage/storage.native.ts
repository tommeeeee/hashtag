/**
 * Native Platform Storage Implementation
 * File: mobile/src/platform/storage/storage.native.ts
 */
import AsyncStorage from '@react-native-async-storage/async-storage';
import * as SecureStore from 'expo-secure-store';
import { StorageAdapter, STORAGE_KEYS, NativePersistenceProvider } from './types';

const memoryCache = new Map<string, string>();
let hydrated = false;

// Fallback in-memory persistence provider (used during tests or if native modules are unavailable)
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

// Sensitive material (auth tokens) goes to the OS keychain/keystore via SecureStore;
// everything else persists in AsyncStorage.
const SENSITIVE_KEYS = new Set<string>([STORAGE_KEYS.AUTH_TOKEN]);

const secureProvider: NativePersistenceProvider = {
  async getItem(key: string): Promise<string | null> {
    return SecureStore.getItemAsync(key);
  },
  async setItem(key: string, value: string): Promise<void> {
    await SecureStore.setItemAsync(key, value);
  },
  async removeItem(key: string): Promise<void> {
    await SecureStore.deleteItemAsync(key);
  },
};

function route(key: string): NativePersistenceProvider {
  return SENSITIVE_KEYS.has(key) ? secureProvider : AsyncStorage;
}

const compositeProvider: NativePersistenceProvider = {
  getItem: (key: string) => route(key).getItem(key),
  setItem: (key: string, value: string) => route(key).setItem(key, value),
  removeItem: (key: string) => route(key).removeItem(key),
  async clear(): Promise<void> {
    await Promise.all([
      AsyncStorage.clear(),
      ...[...SENSITIVE_KEYS].map((key) => SecureStore.deleteItemAsync(key).catch(() => {})),
    ]);
  },
};

// Pluggable persistence provider; defaults to SecureStore + AsyncStorage when the
// native modules load, and degrades to memory-only otherwise.
let persistenceProvider: NativePersistenceProvider = (() => {
  try {
    if (typeof AsyncStorage?.getItem === 'function' && typeof SecureStore?.getItemAsync === 'function') {
      return compositeProvider;
    }
  } catch {
    // native modules unavailable; fall through to in-memory
  }
  return inMemoryProvider;
})();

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
