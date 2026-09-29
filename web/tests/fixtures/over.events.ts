// Written by tests/contract/authority.test.ts from the real authority; `npm run test:contract -- -u`
// rewrites it after a deliberate change. The protocol type checks it at compile time.
import type { AuthorityEvent } from '../../src/protocol/types';

export default [
  {
    "type": "played",
    "side": "A",
    "action": "e6:S",
    "piece": 0,
    "board": {
      "pieces": [
        {
          "id": 0,
          "side": "A",
          "tile": "e6",
          "facing": 3,
          "health": 4,
          "breadth": 0,
          "attack": 0
        },
        {
          "id": 1,
          "side": "S",
          "tile": "e5",
          "facing": 3,
          "health": 2,
          "breadth": 0,
          "attack": 2
        }
      ],
      "walls": [],
      "supports": []
    }
  },
  {
    "type": "reveal",
    "strikes": [
      {
        "attacker": 0,
        "defender": 1,
        "group": "rear",
        "attack": 2
      }
    ],
    "hits": [
      {
        "defender": 1,
        "damage": 2
      }
    ],
    "removed": [
      1
    ],
    "scored": null,
    "board": {
      "pieces": [
        {
          "id": 0,
          "side": "A",
          "tile": "e6",
          "facing": 3,
          "health": 4,
          "breadth": 0,
          "attack": 0
        }
      ],
      "walls": [],
      "supports": []
    }
  },
  {
    "type": "view",
    "view": {
      "you": "both",
      "radius": 4,
      "roundLimit": 60,
      "pointsToWin": 5,
      "turn": 7,
      "toAct": "A",
      "points": [
        0,
        0
      ],
      "pieces": [
        {
          "id": 0,
          "side": "A",
          "tile": "e6",
          "facing": 3,
          "health": 4,
          "breadth": 0,
          "attack": 0
        }
      ],
      "walls": [],
      "supports": [],
      "stage": {
        "kind": "over",
        "result": "A",
        "reason": "annihilation"
      },
      "last": {
        "from": "e6",
        "to": "e6"
      },
      "moves": [
        "7. e6:S xe5"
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
            "line": "7. e6:S xe5",
            "fell": [
              "S"
            ]
          }
        ],
        "main": [
          0,
          1
        ]
      },
      "undoable": true
    }
  },
  {
    "type": "gameOver",
    "result": "A",
    "reason": "annihilation"
  }
] as const satisfies readonly AuthorityEvent[];
