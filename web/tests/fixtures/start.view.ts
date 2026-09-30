// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { View } from '../../src/protocol/types';

export default {
  "you": "both",
  "radius": 4,
  "roundLimit": 60,
  "pointsToWin": 5,
  "turn": 1,
  "toAct": "A",
  "points": [
    0,
    0
  ],
  "pieces": [
    {
      "id": 0,
      "side": "A",
      "tile": "a1",
      "facing": 0,
      "health": 4,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 1,
      "side": "A",
      "tile": "b1",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 2,
      "side": "A",
      "tile": "c1",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 3,
      "side": "A",
      "tile": "d1",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 4,
      "side": "A",
      "tile": "e1",
      "facing": 0,
      "health": 4,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 5,
      "side": "A",
      "tile": "a2",
      "facing": 0,
      "health": 4,
      "breadth": 1,
      "attack": 1
    },
    {
      "id": 6,
      "side": "A",
      "tile": "b2",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 7,
      "side": "A",
      "tile": "c2",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 8,
      "side": "A",
      "tile": "d2",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 9,
      "side": "A",
      "tile": "e2",
      "facing": 0,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 10,
      "side": "A",
      "tile": "f2",
      "facing": 0,
      "health": 4,
      "breadth": 1,
      "attack": 1
    },
    {
      "id": 11,
      "side": "S",
      "tile": "d8",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 1
    },
    {
      "id": 12,
      "side": "S",
      "tile": "e8",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 13,
      "side": "S",
      "tile": "f8",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 14,
      "side": "S",
      "tile": "g8",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 15,
      "side": "S",
      "tile": "h8",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 2
    },
    {
      "id": 16,
      "side": "S",
      "tile": "i8",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 1
    },
    {
      "id": 17,
      "side": "S",
      "tile": "e9",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 18,
      "side": "S",
      "tile": "f9",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 19,
      "side": "S",
      "tile": "g9",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 20,
      "side": "S",
      "tile": "h9",
      "facing": 3,
      "health": 4,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 21,
      "side": "S",
      "tile": "i9",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 0
    }
  ],
  "walls": [
    [
      0,
      1
    ],
    [
      1,
      2
    ],
    [
      2,
      3
    ],
    [
      3,
      4
    ],
    [
      5,
      6
    ],
    [
      6,
      7
    ],
    [
      7,
      8
    ],
    [
      8,
      9
    ],
    [
      9,
      10
    ],
    [
      12,
      11
    ],
    [
      13,
      12
    ],
    [
      14,
      13
    ],
    [
      15,
      14
    ],
    [
      16,
      15
    ],
    [
      18,
      17
    ],
    [
      19,
      18
    ],
    [
      20,
      19
    ],
    [
      21,
      20
    ]
  ],
  "supports": [
    [
      0,
      5
    ],
    [
      1,
      6
    ],
    [
      0,
      6
    ],
    [
      2,
      7
    ],
    [
      1,
      7
    ],
    [
      3,
      8
    ],
    [
      2,
      8
    ],
    [
      4,
      9
    ],
    [
      3,
      9
    ],
    [
      4,
      10
    ],
    [
      17,
      11
    ],
    [
      17,
      12
    ],
    [
      18,
      12
    ],
    [
      18,
      13
    ],
    [
      19,
      13
    ],
    [
      19,
      14
    ],
    [
      20,
      14
    ],
    [
      20,
      15
    ],
    [
      21,
      15
    ],
    [
      21,
      16
    ]
  ],
  "stage": {
    "kind": "move",
    "side": "A"
  },
  "last": null,
  "moves": [],
  "tree": {
    "nodes": [
      {
        "parent": null,
        "line": null,
        "fell": []
      }
    ],
    "main": [
      0
    ]
  },
  "undoable": false
} as const satisfies View;
