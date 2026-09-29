import { describe, expect, it } from 'vitest';

import { splitMarks } from './marks';

describe("a turn's marks, for the move list (spec 5.4)", () => {
  it('leaves a turn that left no mark whole', () => {
    expect(splitMarks('1. c2-c3:N', [])).toEqual({ turn: '1. c2-c3:N', marks: [] });
    expect(splitMarks('10. f6-e5:S [A: d4>e5] [S: e5>e4]', [])).toEqual({
      turn: '10. f6-e5:S [A: d4>e5] [S: e5>e4]',
      marks: [],
    });
  });

  it('gives each fallen hoplite its side, in the order the line names them', () => {
    expect(splitMarks('20. g6-g5:SW [A: e5>f6] [S: f6>e5] xf5 xf6', ['A', 'S'])).toEqual({
      turn: '20. g6-g5:SW [A: e5>f6] [S: f6>e5]',
      marks: [
        { text: 'xf5', side: 'A' },
        { text: 'xf6', side: 'S' },
      ],
    });
  });

  it("gives a point its scorer's side, after any falls", () => {
    expect(splitMarks('28. b4-b3:NE [S: b3>c4] xc4 +A', ['A'])).toEqual({
      turn: '28. b4-b3:NE [S: b3>c4]',
      marks: [
        { text: 'xc4', side: 'A' },
        { text: '+A', side: 'A' },
      ],
    });
    expect(splitMarks('34. e9:N +A', [])).toEqual({
      turn: '34. e9:N',
      marks: [{ text: '+A', side: 'A' }],
    });
    expect(splitMarks('7. e6:S +S', [])).toEqual({
      turn: '7. e6:S',
      marks: [{ text: '+S', side: 'S' }],
    });
  });

  it('leaves a line whole when its falls and their sides do not match', () => {
    expect(splitMarks('12. f8-f6:S xd5', [])).toEqual({ turn: '12. f8-f6:S xd5', marks: [] });
    expect(splitMarks('1. c2-c3:N', ['A'])).toEqual({ turn: '1. c2-c3:N', marks: [] });
  });
});
