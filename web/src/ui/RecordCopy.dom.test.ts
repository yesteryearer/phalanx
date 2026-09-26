import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';

import RecordCopy from './RecordCopy.vue';

const RECORD = '[Game "Phalanx"]\n1. c2-c3:N\n';

/** Gives the page a clipboard that keeps what it is given, or refuses. */
function clipboard(refuse = false): string[] {
  const written: string[] = [];
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: {
      writeText: (text: string) => {
        if (refuse) return Promise.reject(new Error('denied'));
        written.push(text);
        return Promise.resolve();
      },
    },
  });
  return written;
}

afterEach(() => {
  Reflect.deleteProperty(navigator, 'clipboard');
});

describe('copy game record (W13, spec 9.7)', () => {
  it('puts the record on the clipboard', async () => {
    const written = clipboard();
    const copy = mount(RecordCopy, { props: { record: () => Promise.resolve(RECORD) } });
    await copy.find('button').trigger('click');
    await flushPromises();
    expect(written).toEqual([RECORD]);
    expect(copy.find('[role="status"]').text()).toBe('Copied');
    expect(copy.find('textarea').exists()).toBe(false);
  });

  it('falls back to a selected text box without a clipboard, or when it refuses', async () => {
    for (const setup of [() => undefined, () => clipboard(true)]) {
      setup();
      const copy = mount(RecordCopy, {
        props: { record: () => Promise.resolve(RECORD) },
        attachTo: document.body,
      });
      await copy.find('button').trigger('click');
      await flushPromises();
      const box = copy.find('textarea').element;
      expect([box.value, box.selectionStart, box.selectionEnd]).toEqual([RECORD, 0, RECORD.length]);
      // Focused too, as not every browser focuses a text box it selects, so that copying takes it.
      expect(document.activeElement).toBe(box);
      expect(copy.find('[role="status"]').exists()).toBe(false);
      copy.unmount();
      Reflect.deleteProperty(navigator, 'clipboard');
    }
  });
});
