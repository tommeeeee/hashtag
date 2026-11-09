/**
 * Platform Storage Abstraction Contracts
 * File: mobile/src/platform/storage/types.ts
 */

export const STORAGE_KEYS = {
  AUTH_TOKEN: 'hastag_token',
  CURRENT_USER: 'hastag_user',
} as const;

export type StorageKey = (typeof STORAGE_KEYS)[keyof typeof STORAGE_KEYS];

// Backward-compatibility aliases
export const AUTH_TOKEN_KEY = STORAGE_KEYS.AUTH_TOKEN;
export const AUTH_USER_KEY = STORAGE_KEYS.CURRENT_USER;

export interface StorageAdapter {
  /**
   * Synchronous retrieval of stored value.
   * Returns null if key is not found or not yet available.
   */
  getItemSync(key: string): string | null;

  /**
   * Synchronously sets value in cache and triggers persistence.
   */
  setItemSync(key: string, value: string): void;

  /**
   * Synchronously removes value from cache and triggers deletion in persistence.
   */
  removeItemSync(key: string): void;

  /**
   * Synchronously clears all keys in cache and triggers clearing in persistence.
   */
  clearSync(): void;

  /**
   * Asynchronous retrieval from persistent storage (optional helper).
   */
  getItemAsync?(key: string): Promise<string | null>;

  /**
   * Asynchronously persists value to underlying storage (optional helper).
   */
  setItemAsync?(key: string, value: string): Promise<void>;

  /**
   * Asynchronously removes value from underlying storage (optional helper).
   */
  removeItemAsync?(key: string): Promise<void>;

  /**
   * Asynchronously clears underlying storage (optional helper).
   */
  clearAsync?(): Promise<void>;

  /**
   * Hydrates in-memory storage from persistent storage.
   */
  initAsync?(): Promise<void>;

  /**
   * Returns true if storage has completed hydration.
   */
  isHydrated?(): boolean;
}

/**
 * Underlying asynchronous persistence engine interface (e.g., AsyncStorage).
 */
export interface NativePersistenceProvider {
  getItem(key: string): Promise<string | null>;
  setItem(key: string, value: string): Promise<void>;
  removeItem(key: string): Promise<void>;
  clear?(): Promise<void>;
}
