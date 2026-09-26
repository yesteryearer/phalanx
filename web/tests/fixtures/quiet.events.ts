// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { AuthorityEvent } from '../../src/protocol/types';

export default [
  {
    "type": "played",
    "side": "A",
    "action": "c2-c3:N",
    "piece": 2,
    "board": {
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
          "id": 2,
          "side": "A",
          "tile": "c3",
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
      ]
    }
  },
  {
    "type": "reveal",
    "strikes": [],
    "removed": [],
    "scored": null,
    "board": {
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
          "id": 2,
          "side": "A",
          "tile": "c3",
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
      ]
    }
  },
  {
    "type": "view",
    "view": {
      "you": "both",
      "radius": 4,
      "roundLimit": 60,
      "pointsToWin": 5,
      "turn": 2,
      "toAct": "S",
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
          "id": 2,
          "side": "A",
          "tile": "c3",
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
        "kind": "presenting"
      },
      "last": {
        "from": "c2",
        "to": "c3"
      },
      "moves": [
        "1. c2-c3:N"
      ],
      "tree": {
        "nodes": [
          {
            "parent": null,
            "line": null
          },
          {
            "parent": 0,
            "line": "1. c2-c3:N"
          }
        ],
        "main": [
          0,
          1
        ]
      },
      "undoable": true
    }
  }
] as const satisfies readonly AuthorityEvent[];
