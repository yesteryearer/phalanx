// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { LegalAction } from '../../src/protocol/types';

export default [
  {
    "n": "a1:NE",
    "piece": 0,
    "to": "a1",
    "facing": 1
  },
  {
    "n": "a1:SE",
    "piece": 0,
    "to": "a1",
    "facing": 2
  },
  {
    "n": "a1:S",
    "piece": 0,
    "to": "a1",
    "facing": 3
  },
  {
    "n": "a1:SW",
    "piece": 0,
    "to": "a1",
    "facing": 4
  },
  {
    "n": "a1:NW",
    "piece": 0,
    "to": "a1",
    "facing": 5
  },
  {
    "n": "b1:NE",
    "piece": 1,
    "to": "b1",
    "facing": 1
  },
  {
    "n": "b1:SE",
    "piece": 1,
    "to": "b1",
    "facing": 2
  },
  {
    "n": "b1:S",
    "piece": 1,
    "to": "b1",
    "facing": 3
  },
  {
    "n": "b1:SW",
    "piece": 1,
    "to": "b1",
    "facing": 4
  },
  {
    "n": "b1:NW",
    "piece": 1,
    "to": "b1",
    "facing": 5
  },
  {
    "n": "c1:NE",
    "piece": 2,
    "to": "c1",
    "facing": 1
  },
  {
    "n": "c1:SE",
    "piece": 2,
    "to": "c1",
    "facing": 2
  },
  {
    "n": "c1:S",
    "piece": 2,
    "to": "c1",
    "facing": 3
  },
  {
    "n": "c1:SW",
    "piece": 2,
    "to": "c1",
    "facing": 4
  },
  {
    "n": "c1:NW",
    "piece": 2,
    "to": "c1",
    "facing": 5
  },
  {
    "n": "d1:NE",
    "piece": 3,
    "to": "d1",
    "facing": 1
  },
  {
    "n": "d1:SE",
    "piece": 3,
    "to": "d1",
    "facing": 2
  },
  {
    "n": "d1:S",
    "piece": 3,
    "to": "d1",
    "facing": 3
  },
  {
    "n": "d1:SW",
    "piece": 3,
    "to": "d1",
    "facing": 4
  },
  {
    "n": "d1:NW",
    "piece": 3,
    "to": "d1",
    "facing": 5
  },
  {
    "n": "e1:NE",
    "piece": 4,
    "to": "e1",
    "facing": 1
  },
  {
    "n": "e1:SE",
    "piece": 4,
    "to": "e1",
    "facing": 2
  },
  {
    "n": "e1:S",
    "piece": 4,
    "to": "e1",
    "facing": 3
  },
  {
    "n": "e1:SW",
    "piece": 4,
    "to": "e1",
    "facing": 4
  },
  {
    "n": "e1:NW",
    "piece": 4,
    "to": "e1",
    "facing": 5
  },
  {
    "n": "a2:NE",
    "piece": 5,
    "to": "a2",
    "facing": 1
  },
  {
    "n": "a2:SE",
    "piece": 5,
    "to": "a2",
    "facing": 2
  },
  {
    "n": "a2:S",
    "piece": 5,
    "to": "a2",
    "facing": 3
  },
  {
    "n": "a2:SW",
    "piece": 5,
    "to": "a2",
    "facing": 4
  },
  {
    "n": "a2:NW",
    "piece": 5,
    "to": "a2",
    "facing": 5
  },
  {
    "n": "a2-a3:N",
    "piece": 5,
    "to": "a3",
    "facing": 0
  },
  {
    "n": "a2-a3:NE",
    "piece": 5,
    "to": "a3",
    "facing": 1
  },
  {
    "n": "a2-a3:SW",
    "piece": 5,
    "to": "a3",
    "facing": 4
  },
  {
    "n": "a2-a3:NW",
    "piece": 5,
    "to": "a3",
    "facing": 5
  },
  {
    "n": "a2-b3:N",
    "piece": 5,
    "to": "b3",
    "facing": 0
  },
  {
    "n": "a2-b3:NE",
    "piece": 5,
    "to": "b3",
    "facing": 1
  },
  {
    "n": "a2-b3:SE",
    "piece": 5,
    "to": "b3",
    "facing": 2
  },
  {
    "n": "a2-b3:NW",
    "piece": 5,
    "to": "b3",
    "facing": 5
  },
  {
    "n": "a2-a4:N",
    "piece": 5,
    "to": "a4",
    "facing": 0
  },
  {
    "n": "a2-a4:NE",
    "piece": 5,
    "to": "a4",
    "facing": 1
  },
  {
    "n": "a2-a4:SW",
    "piece": 5,
    "to": "a4",
    "facing": 4
  },
  {
    "n": "a2-a4:NW",
    "piece": 5,
    "to": "a4",
    "facing": 5
  },
  {
    "n": "a2-b4:N",
    "piece": 5,
    "to": "b4",
    "facing": 0
  },
  {
    "n": "a2-b4:NE",
    "piece": 5,
    "to": "b4",
    "facing": 1
  },
  {
    "n": "a2-b4:SE",
    "piece": 5,
    "to": "b4",
    "facing": 2
  },
  {
    "n": "a2-b4:SW",
    "piece": 5,
    "to": "b4",
    "facing": 4
  },
  {
    "n": "a2-b4:NW",
    "piece": 5,
    "to": "b4",
    "facing": 5
  },
  {
    "n": "a2-c4:N",
    "piece": 5,
    "to": "c4",
    "facing": 0
  },
  {
    "n": "a2-c4:NE",
    "piece": 5,
    "to": "c4",
    "facing": 1
  },
  {
    "n": "a2-c4:SE",
    "piece": 5,
    "to": "c4",
    "facing": 2
  },
  {
    "n": "a2-c4:NW",
    "piece": 5,
    "to": "c4",
    "facing": 5
  },
  {
    "n": "a2-c3:N",
    "piece": 5,
    "to": "c3",
    "facing": 0
  },
  {
    "n": "a2-c3:NE",
    "piece": 5,
    "to": "c3",
    "facing": 1
  },
  {
    "n": "a2-c3:SE",
    "piece": 5,
    "to": "c3",
    "facing": 2
  },
  {
    "n": "a2-c3:S",
    "piece": 5,
    "to": "c3",
    "facing": 3
  },
  {
    "n": "b2:NE",
    "piece": 6,
    "to": "b2",
    "facing": 1
  },
  {
    "n": "b2:SE",
    "piece": 6,
    "to": "b2",
    "facing": 2
  },
  {
    "n": "b2:S",
    "piece": 6,
    "to": "b2",
    "facing": 3
  },
  {
    "n": "b2:SW",
    "piece": 6,
    "to": "b2",
    "facing": 4
  },
  {
    "n": "b2:NW",
    "piece": 6,
    "to": "b2",
    "facing": 5
  },
  {
    "n": "b2-b3:N",
    "piece": 6,
    "to": "b3",
    "facing": 0
  },
  {
    "n": "b2-b3:NE",
    "piece": 6,
    "to": "b3",
    "facing": 1
  },
  {
    "n": "b2-b3:SW",
    "piece": 6,
    "to": "b3",
    "facing": 4
  },
  {
    "n": "b2-b3:NW",
    "piece": 6,
    "to": "b3",
    "facing": 5
  },
  {
    "n": "b2-c3:N",
    "piece": 6,
    "to": "c3",
    "facing": 0
  },
  {
    "n": "b2-c3:NE",
    "piece": 6,
    "to": "c3",
    "facing": 1
  },
  {
    "n": "b2-c3:SE",
    "piece": 6,
    "to": "c3",
    "facing": 2
  },
  {
    "n": "b2-c3:NW",
    "piece": 6,
    "to": "c3",
    "facing": 5
  },
  {
    "n": "b2-a3:N",
    "piece": 6,
    "to": "a3",
    "facing": 0
  },
  {
    "n": "b2-a3:S",
    "piece": 6,
    "to": "a3",
    "facing": 3
  },
  {
    "n": "b2-a3:SW",
    "piece": 6,
    "to": "a3",
    "facing": 4
  },
  {
    "n": "b2-a3:NW",
    "piece": 6,
    "to": "a3",
    "facing": 5
  },
  {
    "n": "b2-b4:N",
    "piece": 6,
    "to": "b4",
    "facing": 0
  },
  {
    "n": "b2-b4:NE",
    "piece": 6,
    "to": "b4",
    "facing": 1
  },
  {
    "n": "b2-b4:SW",
    "piece": 6,
    "to": "b4",
    "facing": 4
  },
  {
    "n": "b2-b4:NW",
    "piece": 6,
    "to": "b4",
    "facing": 5
  },
  {
    "n": "b2-c4:N",
    "piece": 6,
    "to": "c4",
    "facing": 0
  },
  {
    "n": "b2-c4:NE",
    "piece": 6,
    "to": "c4",
    "facing": 1
  },
  {
    "n": "b2-c4:SE",
    "piece": 6,
    "to": "c4",
    "facing": 2
  },
  {
    "n": "b2-c4:SW",
    "piece": 6,
    "to": "c4",
    "facing": 4
  },
  {
    "n": "b2-c4:NW",
    "piece": 6,
    "to": "c4",
    "facing": 5
  },
  {
    "n": "b2-d4:N",
    "piece": 6,
    "to": "d4",
    "facing": 0
  },
  {
    "n": "b2-d4:NE",
    "piece": 6,
    "to": "d4",
    "facing": 1
  },
  {
    "n": "b2-d4:SE",
    "piece": 6,
    "to": "d4",
    "facing": 2
  },
  {
    "n": "b2-d4:NW",
    "piece": 6,
    "to": "d4",
    "facing": 5
  },
  {
    "n": "b2-d3:N",
    "piece": 6,
    "to": "d3",
    "facing": 0
  },
  {
    "n": "b2-d3:NE",
    "piece": 6,
    "to": "d3",
    "facing": 1
  },
  {
    "n": "b2-d3:SE",
    "piece": 6,
    "to": "d3",
    "facing": 2
  },
  {
    "n": "b2-d3:S",
    "piece": 6,
    "to": "d3",
    "facing": 3
  },
  {
    "n": "c2:NE",
    "piece": 7,
    "to": "c2",
    "facing": 1
  },
  {
    "n": "c2:SE",
    "piece": 7,
    "to": "c2",
    "facing": 2
  },
  {
    "n": "c2:S",
    "piece": 7,
    "to": "c2",
    "facing": 3
  },
  {
    "n": "c2:SW",
    "piece": 7,
    "to": "c2",
    "facing": 4
  },
  {
    "n": "c2:NW",
    "piece": 7,
    "to": "c2",
    "facing": 5
  },
  {
    "n": "c2-c3:N",
    "piece": 7,
    "to": "c3",
    "facing": 0
  },
  {
    "n": "c2-c3:NE",
    "piece": 7,
    "to": "c3",
    "facing": 1
  },
  {
    "n": "c2-c3:SW",
    "piece": 7,
    "to": "c3",
    "facing": 4
  },
  {
    "n": "c2-c3:NW",
    "piece": 7,
    "to": "c3",
    "facing": 5
  },
  {
    "n": "c2-d3:N",
    "piece": 7,
    "to": "d3",
    "facing": 0
  },
  {
    "n": "c2-d3:NE",
    "piece": 7,
    "to": "d3",
    "facing": 1
  },
  {
    "n": "c2-d3:SE",
    "piece": 7,
    "to": "d3",
    "facing": 2
  },
  {
    "n": "c2-d3:NW",
    "piece": 7,
    "to": "d3",
    "facing": 5
  },
  {
    "n": "c2-b3:N",
    "piece": 7,
    "to": "b3",
    "facing": 0
  },
  {
    "n": "c2-b3:S",
    "piece": 7,
    "to": "b3",
    "facing": 3
  },
  {
    "n": "c2-b3:SW",
    "piece": 7,
    "to": "b3",
    "facing": 4
  },
  {
    "n": "c2-b3:NW",
    "piece": 7,
    "to": "b3",
    "facing": 5
  },
  {
    "n": "c2-c4:N",
    "piece": 7,
    "to": "c4",
    "facing": 0
  },
  {
    "n": "c2-c4:NE",
    "piece": 7,
    "to": "c4",
    "facing": 1
  },
  {
    "n": "c2-c4:SW",
    "piece": 7,
    "to": "c4",
    "facing": 4
  },
  {
    "n": "c2-c4:NW",
    "piece": 7,
    "to": "c4",
    "facing": 5
  },
  {
    "n": "c2-d4:N",
    "piece": 7,
    "to": "d4",
    "facing": 0
  },
  {
    "n": "c2-d4:NE",
    "piece": 7,
    "to": "d4",
    "facing": 1
  },
  {
    "n": "c2-d4:SE",
    "piece": 7,
    "to": "d4",
    "facing": 2
  },
  {
    "n": "c2-d4:SW",
    "piece": 7,
    "to": "d4",
    "facing": 4
  },
  {
    "n": "c2-d4:NW",
    "piece": 7,
    "to": "d4",
    "facing": 5
  },
  {
    "n": "c2-e4:N",
    "piece": 7,
    "to": "e4",
    "facing": 0
  },
  {
    "n": "c2-e4:NE",
    "piece": 7,
    "to": "e4",
    "facing": 1
  },
  {
    "n": "c2-e4:SE",
    "piece": 7,
    "to": "e4",
    "facing": 2
  },
  {
    "n": "c2-e4:NW",
    "piece": 7,
    "to": "e4",
    "facing": 5
  },
  {
    "n": "c2-e3:N",
    "piece": 7,
    "to": "e3",
    "facing": 0
  },
  {
    "n": "c2-e3:NE",
    "piece": 7,
    "to": "e3",
    "facing": 1
  },
  {
    "n": "c2-e3:SE",
    "piece": 7,
    "to": "e3",
    "facing": 2
  },
  {
    "n": "c2-e3:S",
    "piece": 7,
    "to": "e3",
    "facing": 3
  },
  {
    "n": "d2:NE",
    "piece": 8,
    "to": "d2",
    "facing": 1
  },
  {
    "n": "d2:SE",
    "piece": 8,
    "to": "d2",
    "facing": 2
  },
  {
    "n": "d2:S",
    "piece": 8,
    "to": "d2",
    "facing": 3
  },
  {
    "n": "d2:SW",
    "piece": 8,
    "to": "d2",
    "facing": 4
  },
  {
    "n": "d2:NW",
    "piece": 8,
    "to": "d2",
    "facing": 5
  },
  {
    "n": "d2-d3:N",
    "piece": 8,
    "to": "d3",
    "facing": 0
  },
  {
    "n": "d2-d3:NE",
    "piece": 8,
    "to": "d3",
    "facing": 1
  },
  {
    "n": "d2-d3:SW",
    "piece": 8,
    "to": "d3",
    "facing": 4
  },
  {
    "n": "d2-d3:NW",
    "piece": 8,
    "to": "d3",
    "facing": 5
  },
  {
    "n": "d2-e3:N",
    "piece": 8,
    "to": "e3",
    "facing": 0
  },
  {
    "n": "d2-e3:NE",
    "piece": 8,
    "to": "e3",
    "facing": 1
  },
  {
    "n": "d2-e3:SE",
    "piece": 8,
    "to": "e3",
    "facing": 2
  },
  {
    "n": "d2-e3:NW",
    "piece": 8,
    "to": "e3",
    "facing": 5
  },
  {
    "n": "d2-c3:N",
    "piece": 8,
    "to": "c3",
    "facing": 0
  },
  {
    "n": "d2-c3:S",
    "piece": 8,
    "to": "c3",
    "facing": 3
  },
  {
    "n": "d2-c3:SW",
    "piece": 8,
    "to": "c3",
    "facing": 4
  },
  {
    "n": "d2-c3:NW",
    "piece": 8,
    "to": "c3",
    "facing": 5
  },
  {
    "n": "d2-d4:N",
    "piece": 8,
    "to": "d4",
    "facing": 0
  },
  {
    "n": "d2-d4:NE",
    "piece": 8,
    "to": "d4",
    "facing": 1
  },
  {
    "n": "d2-d4:SW",
    "piece": 8,
    "to": "d4",
    "facing": 4
  },
  {
    "n": "d2-d4:NW",
    "piece": 8,
    "to": "d4",
    "facing": 5
  },
  {
    "n": "d2-e4:N",
    "piece": 8,
    "to": "e4",
    "facing": 0
  },
  {
    "n": "d2-e4:NE",
    "piece": 8,
    "to": "e4",
    "facing": 1
  },
  {
    "n": "d2-e4:SE",
    "piece": 8,
    "to": "e4",
    "facing": 2
  },
  {
    "n": "d2-e4:SW",
    "piece": 8,
    "to": "e4",
    "facing": 4
  },
  {
    "n": "d2-e4:NW",
    "piece": 8,
    "to": "e4",
    "facing": 5
  },
  {
    "n": "d2-f4:N",
    "piece": 8,
    "to": "f4",
    "facing": 0
  },
  {
    "n": "d2-f4:NE",
    "piece": 8,
    "to": "f4",
    "facing": 1
  },
  {
    "n": "d2-f4:SE",
    "piece": 8,
    "to": "f4",
    "facing": 2
  },
  {
    "n": "d2-f4:NW",
    "piece": 8,
    "to": "f4",
    "facing": 5
  },
  {
    "n": "d2-f3:N",
    "piece": 8,
    "to": "f3",
    "facing": 0
  },
  {
    "n": "d2-f3:NE",
    "piece": 8,
    "to": "f3",
    "facing": 1
  },
  {
    "n": "d2-f3:SE",
    "piece": 8,
    "to": "f3",
    "facing": 2
  },
  {
    "n": "d2-f3:S",
    "piece": 8,
    "to": "f3",
    "facing": 3
  },
  {
    "n": "e2:NE",
    "piece": 9,
    "to": "e2",
    "facing": 1
  },
  {
    "n": "e2:SE",
    "piece": 9,
    "to": "e2",
    "facing": 2
  },
  {
    "n": "e2:S",
    "piece": 9,
    "to": "e2",
    "facing": 3
  },
  {
    "n": "e2:SW",
    "piece": 9,
    "to": "e2",
    "facing": 4
  },
  {
    "n": "e2:NW",
    "piece": 9,
    "to": "e2",
    "facing": 5
  },
  {
    "n": "e2-e3:N",
    "piece": 9,
    "to": "e3",
    "facing": 0
  },
  {
    "n": "e2-e3:NE",
    "piece": 9,
    "to": "e3",
    "facing": 1
  },
  {
    "n": "e2-e3:SW",
    "piece": 9,
    "to": "e3",
    "facing": 4
  },
  {
    "n": "e2-e3:NW",
    "piece": 9,
    "to": "e3",
    "facing": 5
  },
  {
    "n": "e2-f3:N",
    "piece": 9,
    "to": "f3",
    "facing": 0
  },
  {
    "n": "e2-f3:NE",
    "piece": 9,
    "to": "f3",
    "facing": 1
  },
  {
    "n": "e2-f3:SE",
    "piece": 9,
    "to": "f3",
    "facing": 2
  },
  {
    "n": "e2-f3:NW",
    "piece": 9,
    "to": "f3",
    "facing": 5
  },
  {
    "n": "e2-d3:N",
    "piece": 9,
    "to": "d3",
    "facing": 0
  },
  {
    "n": "e2-d3:S",
    "piece": 9,
    "to": "d3",
    "facing": 3
  },
  {
    "n": "e2-d3:SW",
    "piece": 9,
    "to": "d3",
    "facing": 4
  },
  {
    "n": "e2-d3:NW",
    "piece": 9,
    "to": "d3",
    "facing": 5
  },
  {
    "n": "e2-e4:N",
    "piece": 9,
    "to": "e4",
    "facing": 0
  },
  {
    "n": "e2-e4:NE",
    "piece": 9,
    "to": "e4",
    "facing": 1
  },
  {
    "n": "e2-e4:SW",
    "piece": 9,
    "to": "e4",
    "facing": 4
  },
  {
    "n": "e2-e4:NW",
    "piece": 9,
    "to": "e4",
    "facing": 5
  },
  {
    "n": "e2-f4:N",
    "piece": 9,
    "to": "f4",
    "facing": 0
  },
  {
    "n": "e2-f4:NE",
    "piece": 9,
    "to": "f4",
    "facing": 1
  },
  {
    "n": "e2-f4:SE",
    "piece": 9,
    "to": "f4",
    "facing": 2
  },
  {
    "n": "e2-f4:SW",
    "piece": 9,
    "to": "f4",
    "facing": 4
  },
  {
    "n": "e2-f4:NW",
    "piece": 9,
    "to": "f4",
    "facing": 5
  },
  {
    "n": "e2-g4:N",
    "piece": 9,
    "to": "g4",
    "facing": 0
  },
  {
    "n": "e2-g4:NE",
    "piece": 9,
    "to": "g4",
    "facing": 1
  },
  {
    "n": "e2-g4:SE",
    "piece": 9,
    "to": "g4",
    "facing": 2
  },
  {
    "n": "e2-g4:NW",
    "piece": 9,
    "to": "g4",
    "facing": 5
  },
  {
    "n": "e2-g3:N",
    "piece": 9,
    "to": "g3",
    "facing": 0
  },
  {
    "n": "e2-g3:NE",
    "piece": 9,
    "to": "g3",
    "facing": 1
  },
  {
    "n": "e2-g3:SE",
    "piece": 9,
    "to": "g3",
    "facing": 2
  },
  {
    "n": "e2-g3:S",
    "piece": 9,
    "to": "g3",
    "facing": 3
  },
  {
    "n": "f2:NE",
    "piece": 10,
    "to": "f2",
    "facing": 1
  },
  {
    "n": "f2:SE",
    "piece": 10,
    "to": "f2",
    "facing": 2
  },
  {
    "n": "f2:S",
    "piece": 10,
    "to": "f2",
    "facing": 3
  },
  {
    "n": "f2:SW",
    "piece": 10,
    "to": "f2",
    "facing": 4
  },
  {
    "n": "f2:NW",
    "piece": 10,
    "to": "f2",
    "facing": 5
  },
  {
    "n": "f2-f3:N",
    "piece": 10,
    "to": "f3",
    "facing": 0
  },
  {
    "n": "f2-f3:NE",
    "piece": 10,
    "to": "f3",
    "facing": 1
  },
  {
    "n": "f2-f3:SW",
    "piece": 10,
    "to": "f3",
    "facing": 4
  },
  {
    "n": "f2-f3:NW",
    "piece": 10,
    "to": "f3",
    "facing": 5
  },
  {
    "n": "f2-g3:N",
    "piece": 10,
    "to": "g3",
    "facing": 0
  },
  {
    "n": "f2-g3:NE",
    "piece": 10,
    "to": "g3",
    "facing": 1
  },
  {
    "n": "f2-g3:SE",
    "piece": 10,
    "to": "g3",
    "facing": 2
  },
  {
    "n": "f2-g3:NW",
    "piece": 10,
    "to": "g3",
    "facing": 5
  },
  {
    "n": "f2-e3:N",
    "piece": 10,
    "to": "e3",
    "facing": 0
  },
  {
    "n": "f2-e3:S",
    "piece": 10,
    "to": "e3",
    "facing": 3
  },
  {
    "n": "f2-e3:SW",
    "piece": 10,
    "to": "e3",
    "facing": 4
  },
  {
    "n": "f2-e3:NW",
    "piece": 10,
    "to": "e3",
    "facing": 5
  },
  {
    "n": "f2-f4:N",
    "piece": 10,
    "to": "f4",
    "facing": 0
  },
  {
    "n": "f2-f4:NE",
    "piece": 10,
    "to": "f4",
    "facing": 1
  },
  {
    "n": "f2-f4:SW",
    "piece": 10,
    "to": "f4",
    "facing": 4
  },
  {
    "n": "f2-f4:NW",
    "piece": 10,
    "to": "f4",
    "facing": 5
  },
  {
    "n": "f2-g4:N",
    "piece": 10,
    "to": "g4",
    "facing": 0
  },
  {
    "n": "f2-g4:NE",
    "piece": 10,
    "to": "g4",
    "facing": 1
  },
  {
    "n": "f2-g4:SE",
    "piece": 10,
    "to": "g4",
    "facing": 2
  },
  {
    "n": "f2-g4:SW",
    "piece": 10,
    "to": "g4",
    "facing": 4
  },
  {
    "n": "f2-g4:NW",
    "piece": 10,
    "to": "g4",
    "facing": 5
  },
  {
    "n": "f2-h4:N",
    "piece": 10,
    "to": "h4",
    "facing": 0
  },
  {
    "n": "f2-h4:NE",
    "piece": 10,
    "to": "h4",
    "facing": 1
  },
  {
    "n": "f2-h4:SE",
    "piece": 10,
    "to": "h4",
    "facing": 2
  },
  {
    "n": "f2-h4:NW",
    "piece": 10,
    "to": "h4",
    "facing": 5
  }
] as const satisfies readonly LegalAction[];
