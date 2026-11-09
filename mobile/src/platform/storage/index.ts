/**
 * Platform Storage Unified Barrel Export
 * File: mobile/src/platform/storage/index.ts
 */
import { Platform } from 'react-native';
import * as webStorage from './storage.web';
import * as nativeStorage from './storage.native';
import { StorageAdapter, STORAGE_KEYS } from './types';

export * from './types';

// Active platform adapter selection (compiled cleanly by Metro & tsc)
const activeModule = Platform.OS === 'web' ? webStorage : nativeStorage;

export const storage: StorageAdapter = activeModule.storage;
export const initPlatformStorage: () => Promise<void> = activeModule.initPlatformStorage;
export const isStorageHydrated: () => boolean = activeModule.isStorageHydrated;

/**
 * Synchronous convenience accessors for authentication token
 */
export function getStoredToken(): string {
  return storage.getItemSync(STORAGE_KEYS.AUTH_TOKEN) || '';
}

export function setStoredToken(token: string): void {
  if (token) {
    storage.setItemSync(STORAGE_KEYS.AUTH_TOKEN, token);
  } else {
    storage.removeItemSync(STORAGE_KEYS.AUTH_TOKEN);
  }
}

export function removeStoredToken(): void {
  storage.removeItemSync(STORAGE_KEYS.AUTH_TOKEN);
}

/**
 * Synchronous convenience accessors for current user session
 */
export function getStoredUser<T = any>(): T | null {
  const raw = storage.getItemSync(STORAGE_KEYS.CURRENT_USER);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export function setStoredUser<T = any>(user: T | null): void {
  if (user) {
    storage.setItemSync(STORAGE_KEYS.CURRENT_USER, JSON.stringify(user));
  } else {
    storage.removeItemSync(STORAGE_KEYS.CURRENT_USER);
  }
}

export function removeStoredUser(): void {
  storage.removeItemSync(STORAGE_KEYS.CURRENT_USER);
}

/**
 * Synchronous convenience helper to clear all authenticated session state
 */
export function clearStoredAuth(): void {
  removeStoredToken();
  removeStoredUser();
}
