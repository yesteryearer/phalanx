// The authority's worker (design-m2-m3 section 3.3): the module behind the message protocol, and the one
// timer that wakes it when the computer owes a decision. A failure, whether loading the module or inside
// it, is reported, so the interface can say the authority stopped.

import init, { Phalanx } from '../../pkg/phalanx.js';
import wasmUrl from '../../pkg/phalanx_bg.wasm?url';
import type { FromAuthority } from '../protocol/types';
import { answer, waker } from './host';

const post = (message: FromAuthority): void => {
  self.postMessage(message);
};
const authority = init({ module_or_path: wasmUrl }).then(() => {
  const phalanx = new Phalanx();
  const timers = {
    now: () => performance.now(),
    setTimeout: (run: () => void, ms: number) => self.setTimeout(run, ms),
    clearTimeout: (timer: number) => {
      self.clearTimeout(timer);
    },
  };
  return { phalanx, arm: waker(phalanx, post, timers) };
});

self.onmessage = ({ data }: MessageEvent<unknown>) => {
  authority
    .then(({ phalanx, arm }) => {
      for (const message of answer(phalanx, data)) post(message);
      arm();
    })
    .catch(reportError);
};
