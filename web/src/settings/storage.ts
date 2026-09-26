// Local storage that never throws (spec 9.7): reading it, or even reaching it, can fail in a private
// window or when site data is blocked, and the game must work without it.

export interface Store {
  get(key: string): string | null;
  set(key: string, value: string): void;
}

/** A store over the Storage `storage` gives, which answers nothing and keeps nothing when it fails. */
export function safeStore(storage: () => Storage): Store {
  return {
    get(key) {
      try {
        return storage().getItem(key);
      } catch {
        return null;
      }
    },
    set(key, value) {
      try {
        storage().setItem(key, value);
      } catch {
        // Settings then last only as long as the page.
      }
    },
  };
}
