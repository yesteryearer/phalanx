// The authority's worker (design-m2-m3 section 3.3): the module behind the message protocol. A failure,
// whether loading the module or inside it, is reported, so the interface can say the authority stopped.

import init, { Phalanx } from '../../pkg/phalanx.js';
import wasmUrl from '../../pkg/phalanx_bg.wasm?url';
import { answer } from './host';

const authority = init({ module_or_path: wasmUrl }).then(() => new Phalanx());

self.onmessage = ({ data }: MessageEvent<unknown>) => {
  authority
    .then((phalanx) => {
      for (const message of answer(phalanx, data)) self.postMessage(message);
    })
    .catch(reportError);
};
