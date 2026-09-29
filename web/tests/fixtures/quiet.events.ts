// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { AuthorityEvent } from '../../src/protocol/types';

export default [
  {
    "type": "played",
    "side": "A",
    "action": "c2-c3:N",
    "piece": 7,
    "board": {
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
          "breadth": 1,
          "attack": 2
        },
        {
          "id": 8,
          "side": "A",
          "tile": "d2",
          "facing": 0,
          "health": 4,
          "breadth": 1,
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
          "id": 7,
          "side": "A",
          "tile": "c3",
          "facing": 0,
          "health": 4,
          "breadth": 0,
          "attack": 3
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
          6,
          7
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
      ]
    }
  },
  {
    "type": "reveal",
    "strikes": [],
    "hits": [],
    "removed": [],
    "scored": null,
    "board": {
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
          "breadth": 1,
          "attack": 2
        },
        {
          "id": 8,
          "side": "A",
          "tile": "d2",
          "facing": 0,
          "health": 4,
          "breadth": 1,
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
          "id": 7,
          "side": "A",
          "tile": "c3",
          "facing": 0,
          "health": 4,
          "breadth": 0,
          "attack": 3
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
          6,
          7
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
          "breadth": 1,
          "attack": 2
        },
        {
          "id": 8,
          "side": "A",
          "tile": "d2",
          "facing": 0,
          "health": 4,
          "breadth": 1,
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
          "id": 7,
          "side": "A",
          "tile": "c3",
          "facing": 0,
          "health": 4,
          "breadth": 0,
          "attack": 3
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
          6,
          7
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
            "line": null,
            "fell": []
          },
          {
            "parent": 0,
            "line": "1. c2-c3:N",
            "fell": []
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
