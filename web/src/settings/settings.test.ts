import { describe, expect, it } from 'vitest';

import { DEFAULTS, loadSettings, saveSettings } from './settings';
import { safeStore } from './storage';

/** A Storage kept in a map. */
function memory(): Storage {
  const items = new Map<string, string>();
  return {
    get length() {
      return items.size;
    },
    clear: () => {
      items.clear();
    },
    getItem: (key) => items.get(key) ?? null,
    key: (i) => [...items.keys()][i] ?? null,
    removeItem: (key) => items.delete(key),
    setItem: (key, value) => items.set(key, value),
  };
}

describe('settings kept in local storage (W10, spec 9.7)', () => {
  it('starts from the defaults and keeps what is saved', () => {
    const storage = memory();
    const store = safeStore(() => storage);
    expect(loadSettings(store)).toEqual({ preview: true, instant: false, speed: 'normal' });
    expect(DEFAULTS).toEqual({ preview: true, instant: false, speed: 'normal' });
    saveSettings(store, { preview: false, instant: true, speed: 'fast' });
    expect(loadSettings(store)).toEqual({ preview: false, instant: true, speed: 'fast' });
  });

  it('merges partial or damaged settings with the defaults', () => {
    const storage = memory();
    const store = safeStore(() => storage);
    storage.setItem('phalanx.settings', '{"speed":"off"}');
    expect(loadSettings(store)).toEqual({ ...DEFAULTS, speed: 'off' });
    storage.setItem('phalanx.settings', '{"speed":"slow","preview":0,"instant":true}');
    expect(loadSettings(store)).toEqual({ ...DEFAULTS, instant: true });
    for (const text of ['not json', '[]', 'null', '7']) {
      storage.setItem('phalanx.settings', text);
      expect(loadSettings(store), text).toEqual(DEFAULTS);
    }
  });

  it('reads nothing and keeps nothing from a storage that refuses, without throwing', () => {
    const refusing = safeStore(() => {
      throw new Error('storage is disabled');
    });
    expect(refusing.get('phalanx.settings')).toBeNull();
    expect(() => {
      refusing.set('phalanx.settings', '{}');
    }).not.toThrow();
  });

  it('keeps the game working when storage refuses', () => {
    const refusing = safeStore(() => {
      throw new Error('storage is disabled');
    });
    expect(loadSettings(refusing)).toEqual(DEFAULTS);
    expect(() => {
      saveSettings(refusing, DEFAULTS);
    }).not.toThrow();
    const full = memory();
    full.setItem = () => {
      throw new Error('quota exceeded');
    };
    const quota = safeStore(() => full);
    expect(() => {
      saveSettings(quota, DEFAULTS);
    }).not.toThrow();
  });
});
