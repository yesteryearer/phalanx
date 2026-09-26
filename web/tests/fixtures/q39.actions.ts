// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { LegalAction } from '../../src/protocol/types';

export default [
  {
    "n": "b3:NE",
    "piece": 0,
    "to": "b3",
    "facing": 1
  },
  {
    "n": "b3:SE",
    "piece": 0,
    "to": "b3",
    "facing": 2
  },
  {
    "n": "b3:S",
    "piece": 0,
    "to": "b3",
    "facing": 3
  },
  {
    "n": "b3:SW",
    "piece": 0,
    "to": "b3",
    "facing": 4
  },
  {
    "n": "b3:NW",
    "piece": 0,
    "to": "b3",
    "facing": 5
  },
  {
    "n": "b3-c3:N",
    "piece": 0,
    "to": "c3",
    "facing": 0
  },
  {
    "n": "b3-c3:NE",
    "piece": 0,
    "to": "c3",
    "facing": 1
  },
  {
    "n": "b3-c3:SE",
    "piece": 0,
    "to": "c3",
    "facing": 2
  },
  {
    "n": "b3-c3:S",
    "piece": 0,
    "to": "c3",
    "facing": 3
  },
  {
    "n": "b3-a3:N",
    "piece": 0,
    "to": "a3",
    "facing": 0
  },
  {
    "n": "b3-a3:S",
    "piece": 0,
    "to": "a3",
    "facing": 3
  },
  {
    "n": "b3-a3:SW",
    "piece": 0,
    "to": "a3",
    "facing": 4
  },
  {
    "n": "b3-a3:NW",
    "piece": 0,
    "to": "a3",
    "facing": 5
  },
  {
    "n": "b3-b4:N",
    "piece": 0,
    "to": "b4",
    "facing": 0
  },
  {
    "n": "b3-b4:NE",
    "piece": 0,
    "to": "b4",
    "facing": 1
  },
  {
    "n": "b3-b4:SW",
    "piece": 0,
    "to": "b4",
    "facing": 4
  },
  {
    "n": "b3-b4:NW",
    "piece": 0,
    "to": "b4",
    "facing": 5
  },
  {
    "n": "f3:NE",
    "piece": 1,
    "to": "f3",
    "facing": 1
  },
  {
    "n": "f3:SE",
    "piece": 1,
    "to": "f3",
    "facing": 2
  },
  {
    "n": "f3:S",
    "piece": 1,
    "to": "f3",
    "facing": 3
  },
  {
    "n": "f3:SW",
    "piece": 1,
    "to": "f3",
    "facing": 4
  },
  {
    "n": "f3:NW",
    "piece": 1,
    "to": "f3",
    "facing": 5
  },
  {
    "n": "f3-g3:N",
    "piece": 1,
    "to": "g3",
    "facing": 0
  },
  {
    "n": "f3-g3:NE",
    "piece": 1,
    "to": "g3",
    "facing": 1
  },
  {
    "n": "f3-g3:SE",
    "piece": 1,
    "to": "g3",
    "facing": 2
  },
  {
    "n": "f3-g3:S",
    "piece": 1,
    "to": "g3",
    "facing": 3
  },
  {
    "n": "f3-e3:N",
    "piece": 1,
    "to": "e3",
    "facing": 0
  },
  {
    "n": "f3-e3:S",
    "piece": 1,
    "to": "e3",
    "facing": 3
  },
  {
    "n": "f3-e3:SW",
    "piece": 1,
    "to": "e3",
    "facing": 4
  },
  {
    "n": "f3-e3:NW",
    "piece": 1,
    "to": "e3",
    "facing": 5
  },
  {
    "n": "f3-f4:N",
    "piece": 1,
    "to": "f4",
    "facing": 0
  },
  {
    "n": "f3-f4:NE",
    "piece": 1,
    "to": "f4",
    "facing": 1
  },
  {
    "n": "f3-f4:SW",
    "piece": 1,
    "to": "f4",
    "facing": 4
  },
  {
    "n": "f3-f4:NW",
    "piece": 1,
    "to": "f4",
    "facing": 5
  },
  {
    "n": "f3-g4:N",
    "piece": 1,
    "to": "g4",
    "facing": 0
  },
  {
    "n": "f3-g4:NE",
    "piece": 1,
    "to": "g4",
    "facing": 1
  },
  {
    "n": "f3-g4:SE",
    "piece": 1,
    "to": "g4",
    "facing": 2
  },
  {
    "n": "f3-g4:NW",
    "piece": 1,
    "to": "g4",
    "facing": 5
  },
  {
    "n": "c4:NE",
    "piece": 2,
    "to": "c4",
    "facing": 1
  },
  {
    "n": "c4:SE",
    "piece": 2,
    "to": "c4",
    "facing": 2
  },
  {
    "n": "c4:S",
    "piece": 2,
    "to": "c4",
    "facing": 3
  },
  {
    "n": "c4:SW",
    "piece": 2,
    "to": "c4",
    "facing": 4
  },
  {
    "n": "c4:NW",
    "piece": 2,
    "to": "c4",
    "facing": 5
  },
  {
    "n": "c4-b4:N",
    "piece": 2,
    "to": "b4",
    "facing": 0
  },
  {
    "n": "c4-b4:S",
    "piece": 2,
    "to": "b4",
    "facing": 3
  },
  {
    "n": "c4-b4:SW",
    "piece": 2,
    "to": "b4",
    "facing": 4
  },
  {
    "n": "c4-b4:NW",
    "piece": 2,
    "to": "b4",
    "facing": 5
  },
  {
    "n": "c4-c5:N",
    "piece": 2,
    "to": "c5",
    "facing": 0
  },
  {
    "n": "c4-c5:NE",
    "piece": 2,
    "to": "c5",
    "facing": 1
  },
  {
    "n": "c4-c5:SW",
    "piece": 2,
    "to": "c5",
    "facing": 4
  },
  {
    "n": "c4-c5:NW",
    "piece": 2,
    "to": "c5",
    "facing": 5
  },
  {
    "n": "c4-d5:N",
    "piece": 2,
    "to": "d5",
    "facing": 0
  },
  {
    "n": "c4-d5:NE",
    "piece": 2,
    "to": "d5",
    "facing": 1
  },
  {
    "n": "c4-d5:SE",
    "piece": 2,
    "to": "d5",
    "facing": 2
  },
  {
    "n": "c4-d5:NW",
    "piece": 2,
    "to": "d5",
    "facing": 5
  },
  {
    "n": "d4:NE",
    "piece": 3,
    "to": "d4",
    "facing": 1
  },
  {
    "n": "d4:SE",
    "piece": 3,
    "to": "d4",
    "facing": 2
  },
  {
    "n": "d4:S",
    "piece": 3,
    "to": "d4",
    "facing": 3
  },
  {
    "n": "d4:SW",
    "piece": 3,
    "to": "d4",
    "facing": 4
  },
  {
    "n": "d4:NW",
    "piece": 3,
    "to": "d4",
    "facing": 5
  },
  {
    "n": "d4-d5:N",
    "piece": 3,
    "to": "d5",
    "facing": 0
  },
  {
    "n": "d4-d5:NE",
    "piece": 3,
    "to": "d5",
    "facing": 1
  },
  {
    "n": "d4-d5:SW",
    "piece": 3,
    "to": "d5",
    "facing": 4
  },
  {
    "n": "d4-d5:NW",
    "piece": 3,
    "to": "d5",
    "facing": 5
  },
  {
    "n": "e4:NE",
    "piece": 4,
    "to": "e4",
    "facing": 1
  },
  {
    "n": "e4:SE",
    "piece": 4,
    "to": "e4",
    "facing": 2
  },
  {
    "n": "e4:S",
    "piece": 4,
    "to": "e4",
    "facing": 3
  },
  {
    "n": "e4:SW",
    "piece": 4,
    "to": "e4",
    "facing": 4
  },
  {
    "n": "e4:NW",
    "piece": 4,
    "to": "e4",
    "facing": 5
  },
  {
    "n": "e4-f4:N",
    "piece": 4,
    "to": "f4",
    "facing": 0
  },
  {
    "n": "e4-f4:NE",
    "piece": 4,
    "to": "f4",
    "facing": 1
  },
  {
    "n": "e4-f4:SE",
    "piece": 4,
    "to": "f4",
    "facing": 2
  },
  {
    "n": "e4-f4:S",
    "piece": 4,
    "to": "f4",
    "facing": 3
  },
  {
    "n": "e4-f5:N",
    "piece": 4,
    "to": "f5",
    "facing": 0
  },
  {
    "n": "e4-f5:NE",
    "piece": 4,
    "to": "f5",
    "facing": 1
  },
  {
    "n": "e4-f5:SE",
    "piece": 4,
    "to": "f5",
    "facing": 2
  },
  {
    "n": "e4-f5:NW",
    "piece": 4,
    "to": "f5",
    "facing": 5
  },
  {
    "n": "g5:NE",
    "piece": 5,
    "to": "g5",
    "facing": 1
  },
  {
    "n": "g5:SE",
    "piece": 5,
    "to": "g5",
    "facing": 2
  },
  {
    "n": "g5:S",
    "piece": 5,
    "to": "g5",
    "facing": 3
  },
  {
    "n": "g5:SW",
    "piece": 5,
    "to": "g5",
    "facing": 4
  },
  {
    "n": "g5:NW",
    "piece": 5,
    "to": "g5",
    "facing": 5
  },
  {
    "n": "g5-h5:N",
    "piece": 5,
    "to": "h5",
    "facing": 0
  },
  {
    "n": "g5-h5:NE",
    "piece": 5,
    "to": "h5",
    "facing": 1
  },
  {
    "n": "g5-h5:SE",
    "piece": 5,
    "to": "h5",
    "facing": 2
  },
  {
    "n": "g5-h5:S",
    "piece": 5,
    "to": "h5",
    "facing": 3
  },
  {
    "n": "g5-f5:N",
    "piece": 5,
    "to": "f5",
    "facing": 0
  },
  {
    "n": "g5-f5:S",
    "piece": 5,
    "to": "f5",
    "facing": 3
  },
  {
    "n": "g5-f5:SW",
    "piece": 5,
    "to": "f5",
    "facing": 4
  },
  {
    "n": "g5-f5:NW",
    "piece": 5,
    "to": "f5",
    "facing": 5
  },
  {
    "n": "g5-g6:N",
    "piece": 5,
    "to": "g6",
    "facing": 0
  },
  {
    "n": "g5-g6:NE",
    "piece": 5,
    "to": "g6",
    "facing": 1
  },
  {
    "n": "g5-g6:SW",
    "piece": 5,
    "to": "g6",
    "facing": 4
  },
  {
    "n": "g5-g6:NW",
    "piece": 5,
    "to": "g6",
    "facing": 5
  },
  {
    "n": "g5-h6:N",
    "piece": 5,
    "to": "h6",
    "facing": 0
  },
  {
    "n": "g5-h6:NE",
    "piece": 5,
    "to": "h6",
    "facing": 1
  },
  {
    "n": "g5-h6:SE",
    "piece": 5,
    "to": "h6",
    "facing": 2
  },
  {
    "n": "g5-h6:NW",
    "piece": 5,
    "to": "h6",
    "facing": 5
  }
] as const satisfies readonly LegalAction[];
