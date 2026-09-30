// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { View } from '../../src/protocol/types';

export default {
  "you": "both",
  "radius": 4,
  "roundLimit": 60,
  "pointsToWin": 5,
  "turn": 24,
  "toAct": "S",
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
      "health": 4,
      "breadth": 0,
      "attack": 0
    },
    {
      "id": 1,
      "side": "A",
      "tile": "f3",
      "facing": 0,
      "health": 4,
      "breadth": 0,
      "attack": 0
    },
    {
      "id": 2,
      "side": "A",
      "tile": "c4",
      "facing": 0,
      "health": 4,
      "breadth": 1,
      "attack": 1
    },
    {
      "id": 3,
      "side": "A",
      "tile": "d4",
      "facing": 0,
      "health": 3,
      "breadth": 2,
      "attack": 0
    },
    {
      "id": 4,
      "side": "A",
      "tile": "e4",
      "facing": 0,
      "health": 3,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 5,
      "side": "A",
      "tile": "g6",
      "facing": 5,
      "health": 4,
      "breadth": 0,
      "attack": 0
    },
    {
      "id": 6,
      "side": "S",
      "tile": "e5",
      "facing": 3,
      "health": 1,
      "breadth": 0,
      "attack": 4
    },
    {
      "id": 7,
      "side": "S",
      "tile": "c6",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 8,
      "side": "S",
      "tile": "d6",
      "facing": 3,
      "health": 4,
      "breadth": 1,
      "attack": 0
    },
    {
      "id": 9,
      "side": "S",
      "tile": "f6",
      "facing": 3,
      "health": 3,
      "breadth": 0,
      "attack": 1
    },
    {
      "id": 10,
      "side": "S",
      "tile": "g7",
      "facing": 3,
      "health": 4,
      "breadth": 0,
      "attack": 0
    },
    {
      "id": 11,
      "side": "S",
      "tile": "e8",
      "facing": 3,
      "health": 3,
      "breadth": 0,
      "attack": 0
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
  "supports": [
    [
      0,
      2
    ],
    [
      9,
      6
    ],
    [
      10,
      9
    ]
  ],
  "stage": {
    "kind": "move",
    "side": "S"
  },
  "last": {
    "from": "g5",
    "to": "g6"
  },
  "moves": [
    "23. g5-g6:NW [A: g6>f6] [S: e5>e4]"
  ],
  "tree": {
    "nodes": [
      {
        "parent": null,
        "line": null,
        "fell": []
      },
      {
        "parent": 0,
        "line": "23. g5-g6:NW [A: g6>f6] [S: e5>e4]",
        "fell": []
      },
      {
        "parent": 0,
        "line": "23. g5-g6:NW [A: g6>g7] [S: e5>d4]",
        "fell": []
      }
    ],
    "main": [
      0,
      1
    ]
  },
  "undoable": true
} as const satisfies View;
