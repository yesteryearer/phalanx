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
      "tile": "a2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 1,
      "side": "A",
      "tile": "b2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 2,
      "side": "A",
      "tile": "c2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 3,
      "side": "A",
      "tile": "d2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 4,
      "side": "A",
      "tile": "e2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 5,
      "side": "A",
      "tile": "f2",
      "facing": 0,
      "health": 4
    },
    {
      "id": 6,
      "side": "S",
      "tile": "d8",
      "facing": 3,
      "health": 4
    },
    {
      "id": 7,
      "side": "S",
      "tile": "e8",
      "facing": 3,
      "health": 4
    },
    {
      "id": 8,
      "side": "S",
      "tile": "f8",
      "facing": 3,
      "health": 4
    },
    {
      "id": 9,
      "side": "S",
      "tile": "g8",
      "facing": 3,
      "health": 4
    },
    {
      "id": 10,
      "side": "S",
      "tile": "h8",
      "facing": 3,
      "health": 4
    },
    {
      "id": 11,
      "side": "S",
      "tile": "i8",
      "facing": 3,
      "health": 4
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
      4,
      5
    ],
    [
      7,
      6
    ],
    [
      8,
      7
    ],
    [
      9,
      8
    ],
    [
      10,
      9
    ],
    [
      11,
      10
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
        "line": null
      }
    ],
    "main": [
      0
    ]
  },
  "undoable": false
} as const satisfies View;
