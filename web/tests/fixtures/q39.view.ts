// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { View } from '../../src/protocol/types';

export default {
  "you": "both",
  "radius": 4,
  "roundLimit": 60,
  "pointsToWin": 5,
  "turn": 23,
  "toAct": "A",
  "points": [
    1,
    2
  ],
  "pieces": [
    {
      "id": 0,
      "side": "A",
      "tile": "b3",
      "facing": 0,
      "health": 4
    },
    {
      "id": 1,
      "side": "A",
      "tile": "f3",
      "facing": 0,
      "health": 4
    },
    {
      "id": 2,
      "side": "A",
      "tile": "c4",
      "facing": 0,
      "health": 4
    },
    {
      "id": 3,
      "side": "A",
      "tile": "d4",
      "facing": 0,
      "health": 3
    },
    {
      "id": 4,
      "side": "A",
      "tile": "e4",
      "facing": 0,
      "health": 4
    },
    {
      "id": 5,
      "side": "A",
      "tile": "g5",
      "facing": 0,
      "health": 4
    },
    {
      "id": 6,
      "side": "S",
      "tile": "e5",
      "facing": 3,
      "health": 2
    },
    {
      "id": 7,
      "side": "S",
      "tile": "c6",
      "facing": 3,
      "health": 4
    },
    {
      "id": 8,
      "side": "S",
      "tile": "d6",
      "facing": 3,
      "health": 4
    },
    {
      "id": 9,
      "side": "S",
      "tile": "f6",
      "facing": 3,
      "health": 4
    },
    {
      "id": 10,
      "side": "S",
      "tile": "g7",
      "facing": 3,
      "health": 4
    },
    {
      "id": 11,
      "side": "S",
      "tile": "e8",
      "facing": 3,
      "health": 3
    }
  ],
  "walls": [
    [
      2,
      3
    ],
    [
      3,
      4
    ],
    [
      8,
      7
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
