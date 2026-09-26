// The player's settings (spec 9.2): the combat preview, instant moves and the animation speed, kept in
// local storage and merged with the defaults field by field.

import type { Speed } from '../game/presentation';
import type { Store } from './storage';

export interface Settings {
  readonly preview: boolean;
  readonly instant: boolean;
  readonly speed: Speed;
}

export const DEFAULTS: Settings = { preview: true, instant: false, speed: 'normal' };

const KEY = 'phalanx.settings';
const SPEEDS: readonly unknown[] = ['normal', 'fast', 'off'] satisfies Speed[];

/** The saved settings, with the default for anything missing or damaged. */
export function loadSettings(store: Store): Settings {
  const text = store.get(KEY);
  if (text === null) return DEFAULTS;
  let saved: unknown;
  try {
    saved = JSON.parse(text);
  } catch {
    return DEFAULTS;
  }
  if (typeof saved !== 'object' || saved === null || Array.isArray(saved)) return DEFAULTS;
  const s = saved as Record<string, unknown>;
  return {
    preview: typeof s.preview === 'boolean' ? s.preview : DEFAULTS.preview,
    instant: typeof s.instant === 'boolean' ? s.instant : DEFAULTS.instant,
    speed: SPEEDS.includes(s.speed) ? (s.speed as Speed) : DEFAULTS.speed,
  };
}

export function saveSettings(store: Store, settings: Settings): void {
  store.set(KEY, JSON.stringify(settings));
}
