/**
 * Program IDL in camelCase format in order to be used in JS/TS.
 *
 * Note that this is only a type helper and is not the actual IDL. The original
 * IDL can be found at `target/idl/stonk_wars.json`.
 */
export type StonkWars = {
  "address": "FZJuCBgfpbnaHJaCL1k6or5R236eWHppPs4vcv2DhRXg",
  "metadata": {
    "name": "stonkWars",
    "version": "0.1.0",
    "spec": "0.1.0",
    "description": "Stonk Wars on-chain economy: card packs, NFT exchange, PvP match escrow and the STONK burn counter"
  },
  "instructions": [
    {
      "name": "buyListing",
      "discriminator": [
        115,
        149,
        42,
        108,
        44,
        49,
        140,
        153
      ],
      "accounts": [
        {
          "name": "buyer",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "buyerPlayer",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "buyer"
              }
            ]
          }
        },
        {
          "name": "listing",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "seller"
              },
              {
                "kind": "account",
                "path": "listing.nonce",
                "account": "listing"
              }
            ]
          }
        },
        {
          "name": "seller",
          "writable": true,
          "relations": [
            "listing"
          ]
        },
        {
          "name": "stonkMint",
          "writable": true
        },
        {
          "name": "buyerToken",
          "writable": true
        },
        {
          "name": "sellerToken",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "account",
                "path": "seller"
              },
              {
                "kind": "account",
                "path": "tokenProgram"
              },
              {
                "kind": "account",
                "path": "stonkMint"
              }
            ],
            "program": {
              "kind": "const",
              "value": [
                140,
                151,
                37,
                143,
                78,
                36,
                137,
                241,
                187,
                61,
                16,
                41,
                20,
                142,
                13,
                131,
                11,
                90,
                19,
                153,
                218,
                255,
                16,
                132,
                4,
                142,
                123,
                216,
                219,
                233,
                248,
                89
              ]
            }
          }
        },
        {
          "name": "treasury",
          "writable": true
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "associatedTokenProgram",
          "address": "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "quantity",
          "type": "u16"
        },
        {
          "name": "expectedPrice",
          "type": "u64"
        }
      ]
    },
    {
      "name": "buyPacks",
      "discriminator": [
        136,
        30,
        10,
        209,
        228,
        139,
        105,
        138
      ],
      "accounts": [
        {
          "name": "buyer",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "buyer"
              }
            ]
          }
        },
        {
          "name": "stonkMint",
          "writable": true
        },
        {
          "name": "buyerToken",
          "writable": true
        },
        {
          "name": "treasury",
          "writable": true
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "isBox",
          "type": "bool"
        }
      ]
    },
    {
      "name": "buyStarter",
      "discriminator": [
        45,
        151,
        163,
        65,
        234,
        65,
        254,
        26
      ],
      "accounts": [
        {
          "name": "buyer",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "buyer"
              }
            ]
          }
        },
        {
          "name": "stonkMint",
          "writable": true
        },
        {
          "name": "buyerToken",
          "writable": true
        },
        {
          "name": "treasury",
          "writable": true
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "cancelListing",
      "discriminator": [
        41,
        183,
        50,
        232,
        230,
        233,
        157,
        70
      ],
      "accounts": [
        {
          "name": "seller",
          "writable": true,
          "signer": true,
          "relations": [
            "listing"
          ]
        },
        {
          "name": "sellerPlayer",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "seller"
              }
            ]
          }
        },
        {
          "name": "listing",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "seller"
              },
              {
                "kind": "account",
                "path": "listing.nonce",
                "account": "listing"
              }
            ]
          }
        }
      ],
      "args": []
    },
    {
      "name": "cancelMatch",
      "discriminator": [
        142,
        136,
        247,
        45,
        92,
        112,
        180,
        83
      ],
      "accounts": [
        {
          "name": "playerA",
          "writable": true,
          "signer": true,
          "relations": [
            "game"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "game.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "playerAToken",
          "writable": true
        },
        {
          "name": "tokenProgram"
        }
      ],
      "args": []
    },
    {
      "name": "claimTimeout",
      "discriminator": [
        130,
        234,
        45,
        53,
        120,
        90,
        86,
        178
      ],
      "accounts": [
        {
          "name": "caller",
          "signer": true
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "game.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "playerA",
          "writable": true
        },
        {
          "name": "playerAAccount",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "game.playerA",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "playerBAccount",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "game.playerB",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "playerAToken",
          "writable": true
        },
        {
          "name": "playerBToken",
          "writable": true
        },
        {
          "name": "tokenProgram"
        }
      ],
      "args": []
    },
    {
      "name": "claimWinnings",
      "discriminator": [
        161,
        215,
        24,
        59,
        14,
        236,
        242,
        221
      ],
      "accounts": [
        {
          "name": "owner",
          "signer": true
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "prizes",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  105,
                  122,
                  101,
                  115
                ]
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "ownerToken",
          "writable": true
        },
        {
          "name": "tokenProgram"
        }
      ],
      "args": []
    },
    {
      "name": "closePack",
      "discriminator": [
        228,
        184,
        178,
        163,
        87,
        242,
        15,
        71
      ],
      "accounts": [
        {
          "name": "owner",
          "writable": true,
          "signer": true,
          "relations": [
            "pack"
          ]
        },
        {
          "name": "pack",
          "writable": true
        }
      ],
      "args": []
    },
    {
      "name": "createMatch",
      "discriminator": [
        107,
        2,
        184,
        145,
        70,
        142,
        17,
        165
      ],
      "accounts": [
        {
          "name": "playerA",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "playerAAccount",
          "docs": [
            "Must exist: ranked matches need an account."
          ],
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "playerA"
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "arg",
                "path": "matchId"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "playerAToken",
          "writable": true
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "matchId",
          "type": "u64"
        },
        {
          "name": "invited",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "createPlayer",
      "discriminator": [
        19,
        178,
        189,
        216,
        159,
        134,
        0,
        192
      ],
      "accounts": [
        {
          "name": "owner",
          "writable": true,
          "signer": true
        },
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "owner"
              }
            ]
          }
        },
        {
          "name": "nameRecord",
          "docs": [
            "Username reservation. Seeds use the lowercased name, so \"Jon\" and \"jon\" collide."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  110,
                  97,
                  109,
                  101
                ]
              },
              {
                "kind": "arg",
                "path": "username"
              }
            ]
          }
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "username",
          "type": "string"
        }
      ]
    },
    {
      "name": "initPrizePool",
      "discriminator": [
        203,
        194,
        17,
        19,
        226,
        165,
        152,
        210
      ],
      "accounts": [
        {
          "name": "admin",
          "writable": true,
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "prizes",
          "docs": [
            "Holds match winnings until players claim them. Owned by the Config PDA."
          ],
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  105,
                  122,
                  101,
                  115
                ]
              }
            ]
          }
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": []
    },
    {
      "name": "initialize",
      "discriminator": [
        175,
        175,
        109,
        31,
        13,
        152,
        155,
        237
      ],
      "accounts": [
        {
          "name": "admin",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "treasury"
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "params",
          "type": {
            "defined": {
              "name": "configParams"
            }
          }
        }
      ]
    },
    {
      "name": "joinMatch",
      "discriminator": [
        244,
        8,
        47,
        130,
        192,
        59,
        179,
        44
      ],
      "accounts": [
        {
          "name": "playerB",
          "signer": true
        },
        {
          "name": "playerBAccount",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "playerB"
              }
            ]
          }
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "game.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "playerBToken",
          "writable": true
        },
        {
          "name": "tokenProgram"
        }
      ],
      "args": []
    },
    {
      "name": "listCards",
      "discriminator": [
        193,
        232,
        168,
        187,
        221,
        52,
        20,
        216
      ],
      "accounts": [
        {
          "name": "seller",
          "writable": true,
          "signer": true
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "sellerPlayer",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "seller"
              }
            ]
          }
        },
        {
          "name": "listing",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  108,
                  105,
                  115,
                  116,
                  105,
                  110,
                  103
                ]
              },
              {
                "kind": "account",
                "path": "seller"
              },
              {
                "kind": "arg",
                "path": "nonce"
              }
            ]
          }
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "nonce",
          "type": "u64"
        },
        {
          "name": "cardId",
          "type": "u16"
        },
        {
          "name": "quantity",
          "type": "u16"
        },
        {
          "name": "price",
          "type": "u64"
        }
      ]
    },
    {
      "name": "pairMatch",
      "discriminator": [
        34,
        55,
        157,
        116,
        41,
        117,
        233,
        174
      ],
      "accounts": [
        {
          "name": "settleAuthority",
          "docs": [
            "The game server's key. Queue tickets are matches whose `invited` is this key, so no player can",
            "join one directly: only the server can pair them, and only with another paid ticket."
          ],
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "game.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "other",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "other.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "otherVault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "other"
              }
            ]
          }
        },
        {
          "name": "playerB",
          "writable": true
        },
        {
          "name": "playerBAccount",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "other.playerA",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "stonkMint"
        },
        {
          "name": "tokenProgram"
        }
      ],
      "args": []
    },
    {
      "name": "reveal",
      "discriminator": [
        9,
        35,
        59,
        190,
        167,
        249,
        76,
        115
      ],
      "accounts": [
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "player.owner",
                "account": "player"
              }
            ]
          }
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "slotHashes"
        }
      ],
      "args": []
    },
    {
      "name": "revealTest",
      "discriminator": [
        199,
        187,
        93,
        199,
        132,
        231,
        66,
        110
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "player",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "player.owner",
                "account": "player"
              }
            ]
          }
        },
        {
          "name": "catalog",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "randomness",
          "type": {
            "array": [
              "u8",
              64
            ]
          }
        }
      ]
    },
    {
      "name": "setAdmin",
      "discriminator": [
        251,
        163,
        0,
        52,
        91,
        194,
        187,
        92
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "newAdmin",
          "type": "pubkey"
        }
      ]
    },
    {
      "name": "setCards",
      "discriminator": [
        104,
        246,
        56,
        228,
        23,
        247,
        224,
        92
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "startId",
          "type": "u16"
        },
        {
          "name": "cards",
          "type": {
            "vec": {
              "defined": {
                "name": "cardDef"
              }
            }
          }
        }
      ]
    },
    {
      "name": "setPaused",
      "discriminator": [
        91,
        60,
        125,
        192,
        176,
        225,
        166,
        218
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "paused",
          "type": "bool"
        }
      ]
    },
    {
      "name": "setStarter",
      "discriminator": [
        35,
        221,
        70,
        117,
        60,
        159,
        251,
        243
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "starter",
          "type": {
            "vec": "u16"
          }
        }
      ]
    },
    {
      "name": "setTreasury",
      "discriminator": [
        57,
        97,
        196,
        95,
        195,
        206,
        106,
        136
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "treasury"
        }
      ],
      "args": []
    },
    {
      "name": "setWildOdds",
      "discriminator": [
        110,
        173,
        250,
        112,
        191,
        137,
        211,
        160
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "catalog",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  97,
                  116,
                  97,
                  108,
                  111,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "odds",
          "type": {
            "array": [
              "u16",
              4
            ]
          }
        }
      ]
    },
    {
      "name": "settleMatch",
      "discriminator": [
        71,
        124,
        117,
        96,
        191,
        217,
        116,
        24
      ],
      "accounts": [
        {
          "name": "settleAuthority",
          "docs": [
            "The game server's key. Pays the small rent top-up if the winner's account needs to grow."
          ],
          "writable": true,
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        },
        {
          "name": "game",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  109,
                  97,
                  116,
                  99,
                  104
                ]
              },
              {
                "kind": "account",
                "path": "game.matchId",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "playerA",
          "writable": true
        },
        {
          "name": "playerAAccount",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "game.playerA",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "playerBAccount",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  108,
                  97,
                  121,
                  101,
                  114
                ]
              },
              {
                "kind": "account",
                "path": "game.playerB",
                "account": "match"
              }
            ]
          }
        },
        {
          "name": "vault",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  118,
                  97,
                  117,
                  108,
                  116
                ]
              },
              {
                "kind": "account",
                "path": "game"
              }
            ]
          }
        },
        {
          "name": "stonkMint",
          "writable": true
        },
        {
          "name": "playerAToken",
          "writable": true
        },
        {
          "name": "playerBToken",
          "writable": true
        },
        {
          "name": "treasury",
          "writable": true
        },
        {
          "name": "prizes",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  112,
                  114,
                  105,
                  122,
                  101,
                  115
                ]
              }
            ]
          }
        },
        {
          "name": "tokenProgram"
        },
        {
          "name": "systemProgram",
          "address": "11111111111111111111111111111111"
        }
      ],
      "args": [
        {
          "name": "result",
          "type": "u8"
        }
      ]
    },
    {
      "name": "updateConfig",
      "discriminator": [
        29,
        158,
        252,
        191,
        10,
        83,
        219,
        99
      ],
      "accounts": [
        {
          "name": "admin",
          "signer": true,
          "relations": [
            "config"
          ]
        },
        {
          "name": "config",
          "writable": true,
          "pda": {
            "seeds": [
              {
                "kind": "const",
                "value": [
                  99,
                  111,
                  110,
                  102,
                  105,
                  103
                ]
              }
            ]
          }
        }
      ],
      "args": [
        {
          "name": "params",
          "type": {
            "defined": {
              "name": "configParams"
            }
          }
        }
      ]
    }
  ],
  "accounts": [
    {
      "name": "catalog",
      "discriminator": [
        175,
        32,
        23,
        106,
        77,
        71,
        227,
        200
      ]
    },
    {
      "name": "config",
      "discriminator": [
        155,
        12,
        170,
        224,
        30,
        250,
        204,
        130
      ]
    },
    {
      "name": "listing",
      "discriminator": [
        218,
        32,
        50,
        73,
        43,
        134,
        26,
        58
      ]
    },
    {
      "name": "match",
      "discriminator": [
        236,
        63,
        169,
        38,
        15,
        56,
        196,
        162
      ]
    },
    {
      "name": "nameRecord",
      "discriminator": [
        254,
        22,
        17,
        161,
        229,
        49,
        238,
        105
      ]
    },
    {
      "name": "pack",
      "discriminator": [
        244,
        192,
        97,
        212,
        134,
        91,
        198,
        200
      ]
    },
    {
      "name": "player",
      "discriminator": [
        205,
        222,
        112,
        7,
        165,
        155,
        206,
        218
      ]
    }
  ],
  "events": [
    {
      "name": "listed",
      "discriminator": [
        243,
        173,
        136,
        195,
        125,
        241,
        12,
        99
      ]
    },
    {
      "name": "matchCreated",
      "discriminator": [
        151,
        176,
        11,
        24,
        34,
        225,
        227,
        16
      ]
    },
    {
      "name": "matchSettled",
      "discriminator": [
        243,
        201,
        134,
        151,
        193,
        131,
        223,
        150
      ]
    },
    {
      "name": "matchStarted",
      "discriminator": [
        69,
        179,
        169,
        249,
        67,
        123,
        163,
        173
      ]
    },
    {
      "name": "playerCreated",
      "discriminator": [
        254,
        9,
        74,
        81,
        92,
        5,
        189,
        220
      ]
    },
    {
      "name": "purchased",
      "discriminator": [
        20,
        112,
        33,
        232,
        177,
        248,
        215,
        233
      ]
    },
    {
      "name": "revealRetargeted",
      "discriminator": [
        54,
        82,
        74,
        85,
        8,
        82,
        45,
        53
      ]
    },
    {
      "name": "revealed",
      "discriminator": [
        180,
        7,
        199,
        88,
        154,
        19,
        181,
        154
      ]
    },
    {
      "name": "sold",
      "discriminator": [
        205,
        203,
        210,
        202,
        96,
        11,
        192,
        10
      ]
    },
    {
      "name": "winningsClaimed",
      "discriminator": [
        187,
        184,
        29,
        196,
        54,
        117,
        70,
        150
      ]
    }
  ],
  "errors": [
    {
      "code": 6000,
      "name": "paused",
      "msg": "The dApp is paused"
    },
    {
      "code": 6001,
      "name": "mathOverflow",
      "msg": "Math overflow"
    },
    {
      "code": 6002,
      "name": "invalidBps",
      "msg": "A basis-point value is above 10000"
    },
    {
      "code": 6003,
      "name": "invalidOdds",
      "msg": "Wild-slot odds must add up to 10000"
    },
    {
      "code": 6004,
      "name": "uriTooLong",
      "msg": "Base URI is too long"
    },
    {
      "code": 6005,
      "name": "nameTooLong",
      "msg": "Card name is too long"
    },
    {
      "code": 6006,
      "name": "catalogFull",
      "msg": "Too many cards in the catalog"
    },
    {
      "code": 6007,
      "name": "catalogGap",
      "msg": "Card ids must be written in order without gaps"
    },
    {
      "code": 6008,
      "name": "unknownCard",
      "msg": "Unknown card id"
    },
    {
      "code": 6009,
      "name": "invalidRarity",
      "msg": "Invalid rarity"
    },
    {
      "code": 6010,
      "name": "badStarter",
      "msg": "The starter deck must have exactly 35 cards"
    },
    {
      "code": 6011,
      "name": "emptyRarity",
      "msg": "The catalog has no card of a rarity a pack needs"
    },
    {
      "code": 6012,
      "name": "badBoxSize",
      "msg": "Box must hold between 1 and 24 packs"
    },
    {
      "code": 6013,
      "name": "noCollection",
      "msg": "The card collection has not been created yet"
    },
    {
      "code": 6014,
      "name": "collectionExists",
      "msg": "The card collection already exists"
    },
    {
      "code": 6015,
      "name": "alreadyRevealed",
      "msg": "This pack has already been revealed"
    },
    {
      "code": 6016,
      "name": "notRevealed",
      "msg": "This pack has not been revealed yet"
    },
    {
      "code": 6017,
      "name": "randomnessNotReady",
      "msg": "The pack's block has not finished yet. Try again in a second"
    },
    {
      "code": 6018,
      "name": "wrongRandomnessAccount",
      "msg": "Wrong randomness account for this pack"
    },
    {
      "code": 6019,
      "name": "nothingToClaim",
      "msg": "Nothing left to claim, or asked for zero cards"
    },
    {
      "code": 6020,
      "name": "wrongCardAccount",
      "msg": "Card account does not match the next card in this pack"
    },
    {
      "code": 6021,
      "name": "missingCardAccounts",
      "msg": "Not enough card accounts passed"
    },
    {
      "code": 6022,
      "name": "zeroPrice",
      "msg": "Price must be above zero"
    },
    {
      "code": 6023,
      "name": "priceChanged",
      "msg": "The listing price changed"
    },
    {
      "code": 6024,
      "name": "notStonkCard",
      "msg": "This NFT is not a Stonk Wars card"
    },
    {
      "code": 6025,
      "name": "notOwner",
      "msg": "You do not own this card"
    },
    {
      "code": 6026,
      "name": "accountMismatch",
      "msg": "Account mismatch"
    },
    {
      "code": 6027,
      "name": "matchNotOpen",
      "msg": "Match is not open"
    },
    {
      "code": 6028,
      "name": "matchNotActive",
      "msg": "Match is not in progress"
    },
    {
      "code": 6029,
      "name": "cannotJoinOwnMatch",
      "msg": "You cannot join your own match"
    },
    {
      "code": 6030,
      "name": "notInvited",
      "msg": "This match is invite-only"
    },
    {
      "code": 6031,
      "name": "badResult",
      "msg": "Unknown match result"
    },
    {
      "code": 6032,
      "name": "notTimedOut",
      "msg": "The match has not timed out yet"
    },
    {
      "code": 6033,
      "name": "notAPlayer",
      "msg": "Only a player in this match can do that"
    },
    {
      "code": 6034,
      "name": "unauthorized",
      "msg": "Only the admin can do that"
    },
    {
      "code": 6035,
      "name": "badUsername",
      "msg": "Usernames are 3 to 20 characters: letters, numbers and underscore"
    },
    {
      "code": 6036,
      "name": "notEnoughCards",
      "msg": "You don't have enough copies of that card"
    },
    {
      "code": 6037,
      "name": "zeroQuantity",
      "msg": "Quantity must be at least 1"
    },
    {
      "code": 6038,
      "name": "listingTooSmall",
      "msg": "Not enough cards left in this listing"
    },
    {
      "code": 6039,
      "name": "packNotRevealed",
      "msg": "This pack still has a reveal pending"
    },
    {
      "code": 6040,
      "name": "packPending",
      "msg": "Open your pending pack before buying another"
    },
    {
      "code": 6041,
      "name": "noPendingPack",
      "msg": "No pack is waiting to be opened"
    },
    {
      "code": 6042,
      "name": "testRngDisabled",
      "msg": "Test randomness is only available in test builds"
    },
    {
      "code": 6043,
      "name": "noWinnings",
      "msg": "You have no winnings to claim"
    }
  ],
  "types": [
    {
      "name": "cardDef",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "rarity",
            "type": "u8"
          },
          {
            "name": "name",
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "catalog",
      "docs": [
        "The card list. A card's id is its index in `cards`."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "cards",
            "type": {
              "vec": {
                "defined": {
                  "name": "cardDef"
                }
              }
            }
          },
          {
            "name": "starter",
            "docs": [
              "The fixed 35-card starter deck, as card ids."
            ],
            "type": {
              "vec": "u16"
            }
          },
          {
            "name": "wildOddsBps",
            "docs": [
              "Booster wild-slot odds in basis points: [Uncommon, Rare, Epic, Legendary]. Must sum to 10000."
            ],
            "type": {
              "array": [
                "u16",
                4
              ]
            }
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "config",
      "docs": [
        "Global settings and the running totals the website reads.",
        "Homepage burn counter = `total_burned` (raw token units; divide by 10^decimals)."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "admin",
            "type": "pubkey"
          },
          {
            "name": "settleAuthority",
            "docs": [
              "Game-server key that reports match results."
            ],
            "type": "pubkey"
          },
          {
            "name": "stonkMint",
            "type": "pubkey"
          },
          {
            "name": "stonkDecimals",
            "type": "u8"
          },
          {
            "name": "treasury",
            "docs": [
              "STONK token account that receives the treasury share of every fee."
            ],
            "type": "pubkey"
          },
          {
            "name": "collection",
            "docs": [
              "Metaplex Core collection every card is minted into (default key until created)."
            ],
            "type": "pubkey"
          },
          {
            "name": "starterPrice",
            "type": "u64"
          },
          {
            "name": "boosterPrice",
            "type": "u64"
          },
          {
            "name": "boxPrice",
            "type": "u64"
          },
          {
            "name": "boxPacks",
            "type": "u8"
          },
          {
            "name": "mintBurnBps",
            "docs": [
              "Share of every mint payment that is burned (5000 = 50%). The rest goes to the treasury."
            ],
            "type": "u16"
          },
          {
            "name": "tradeFeeBps",
            "docs": [
              "Exchange fee taken out of the sale price (1000 = 10%)."
            ],
            "type": "u16"
          },
          {
            "name": "tradeFeeBurnBps",
            "docs": [
              "Share of the exchange fee that is burned (5000 = half the fee)."
            ],
            "type": "u16"
          },
          {
            "name": "matchEntry",
            "docs": [
              "Entry fee each player pays for a live match, raw units."
            ],
            "type": "u64"
          },
          {
            "name": "matchRakeBps",
            "docs": [
              "House take out of the pot (1000 = 10%)."
            ],
            "type": "u16"
          },
          {
            "name": "matchRakeBurnBps",
            "docs": [
              "Share of the house take that is burned (0 = all to treasury)."
            ],
            "type": "u16"
          },
          {
            "name": "matchTimeoutSecs",
            "docs": [
              "After this many seconds an unsettled live match can be refunded by either player."
            ],
            "type": "i64"
          },
          {
            "name": "paused",
            "type": "bool"
          },
          {
            "name": "totalBurned",
            "type": "u64"
          },
          {
            "name": "burnedFromMints",
            "type": "u64"
          },
          {
            "name": "burnedFromTrades",
            "type": "u64"
          },
          {
            "name": "burnedFromMatches",
            "type": "u64"
          },
          {
            "name": "totalToTreasury",
            "type": "u64"
          },
          {
            "name": "startersSold",
            "type": "u64"
          },
          {
            "name": "boostersSold",
            "type": "u64"
          },
          {
            "name": "boxesSold",
            "type": "u64"
          },
          {
            "name": "cardsMinted",
            "type": "u64"
          },
          {
            "name": "trades",
            "type": "u64"
          },
          {
            "name": "tradeVolume",
            "type": "u64"
          },
          {
            "name": "matchesSettled",
            "type": "u64"
          },
          {
            "name": "baseUri",
            "type": "string"
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "configParams",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "settleAuthority",
            "type": "pubkey"
          },
          {
            "name": "starterPrice",
            "type": "u64"
          },
          {
            "name": "boosterPrice",
            "type": "u64"
          },
          {
            "name": "boxPrice",
            "type": "u64"
          },
          {
            "name": "boxPacks",
            "type": "u8"
          },
          {
            "name": "mintBurnBps",
            "type": "u16"
          },
          {
            "name": "tradeFeeBps",
            "type": "u16"
          },
          {
            "name": "tradeFeeBurnBps",
            "type": "u16"
          },
          {
            "name": "matchEntry",
            "type": "u64"
          },
          {
            "name": "matchRakeBps",
            "type": "u16"
          },
          {
            "name": "matchRakeBurnBps",
            "type": "u16"
          },
          {
            "name": "matchTimeoutSecs",
            "type": "i64"
          },
          {
            "name": "baseUri",
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "listed",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "listing",
            "type": "pubkey"
          },
          {
            "name": "seller",
            "type": "pubkey"
          },
          {
            "name": "cardId",
            "type": "u16"
          },
          {
            "name": "quantity",
            "type": "u16"
          },
          {
            "name": "price",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "listing",
      "docs": [
        "An exchange listing: `quantity` copies of one card at `price` STONK each.",
        "The cards are taken out of the seller's inventory while listed. PDA [\"listing\", seller, nonce u64 LE]."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "seller",
            "type": "pubkey"
          },
          {
            "name": "cardId",
            "type": "u16"
          },
          {
            "name": "quantity",
            "type": "u16"
          },
          {
            "name": "price",
            "docs": [
              "Price per card, raw STONK units."
            ],
            "type": "u64"
          },
          {
            "name": "nonce",
            "type": "u64"
          },
          {
            "name": "createdAt",
            "type": "i64"
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "match",
      "docs": [
        "Escrow for one live PvP match."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "matchId",
            "type": "u64"
          },
          {
            "name": "playerA",
            "type": "pubkey"
          },
          {
            "name": "playerB",
            "docs": [
              "Default key until someone joins. If `invited` is set, only that wallet can join."
            ],
            "type": "pubkey"
          },
          {
            "name": "invited",
            "type": "pubkey"
          },
          {
            "name": "entry",
            "docs": [
              "Entry fee locked in at creation, raw units."
            ],
            "type": "u64"
          },
          {
            "name": "status",
            "type": "u8"
          },
          {
            "name": "createdAt",
            "type": "i64"
          },
          {
            "name": "startedAt",
            "type": "i64"
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "vaultBump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "matchCreated",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "matchId",
            "type": "u64"
          },
          {
            "name": "playerA",
            "type": "pubkey"
          },
          {
            "name": "invited",
            "type": "pubkey"
          },
          {
            "name": "entry",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "matchSettled",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "matchId",
            "type": "u64"
          },
          {
            "name": "result",
            "type": "u8"
          },
          {
            "name": "winner",
            "type": "pubkey"
          },
          {
            "name": "payout",
            "type": "u64"
          },
          {
            "name": "burned",
            "type": "u64"
          },
          {
            "name": "toTreasury",
            "type": "u64"
          },
          {
            "name": "totalBurned",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "matchStarted",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "matchId",
            "type": "u64"
          },
          {
            "name": "playerA",
            "type": "pubkey"
          },
          {
            "name": "playerB",
            "type": "pubkey"
          }
        ]
      }
    },
    {
      "name": "nameRecord",
      "docs": [
        "Reserves a username (lowercased). PDA [\"name\", lowercase username]."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "pack",
      "docs": [
        "A booster or box waiting for (or just past) its VRF reveal. On reveal the cards go straight into",
        "the owner's Player inventory and stay listed here so the site can show what was pulled.",
        "The owner closes it with `close_pack` (refunds the rent), or it is closed automatically by their next purchase."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "kind",
            "type": "u8"
          },
          {
            "name": "nonce",
            "type": "u64"
          },
          {
            "name": "vrfSeed",
            "docs": [
              "Legacy (ORAO version): seed of the VRF request."
            ],
            "type": {
              "array": [
                "u8",
                32
              ]
            }
          },
          {
            "name": "revealed",
            "type": "bool"
          },
          {
            "name": "packCount",
            "docs": [
              "Number of 6-card packs inside (1 for a booster, box_packs for a box)."
            ],
            "type": "u8"
          },
          {
            "name": "cards",
            "type": {
              "vec": "u16"
            }
          },
          {
            "name": "createdAt",
            "type": "i64"
          },
          {
            "name": "bump",
            "type": "u8"
          }
        ]
      }
    },
    {
      "name": "player",
      "docs": [
        "A player's account: username, ranked record and card inventory. PDA [\"player\", wallet].",
        "Fixed-size fields come first so the website can read them at fixed offsets; `username` is last."
      ],
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "createdAt",
            "type": "i64"
          },
          {
            "name": "wins",
            "type": "u32"
          },
          {
            "name": "losses",
            "type": "u32"
          },
          {
            "name": "draws",
            "type": "u32"
          },
          {
            "name": "noContests",
            "docs": [
              "Matches refunded by timeout (no result reported)."
            ],
            "type": "u32"
          },
          {
            "name": "stonkStaked",
            "type": "u64"
          },
          {
            "name": "stonkWon",
            "type": "u64"
          },
          {
            "name": "packsOpened",
            "type": "u32"
          },
          {
            "name": "cardsOwned",
            "type": "u32"
          },
          {
            "name": "cards",
            "docs": [
              "How many copies of each card id this player holds (not counting cards on the exchange)."
            ],
            "type": {
              "array": [
                "u16",
                200
              ]
            }
          },
          {
            "name": "bump",
            "type": "u8"
          },
          {
            "name": "username",
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "playerCreated",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "username",
            "type": "string"
          }
        ]
      }
    },
    {
      "name": "purchased",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "buyer",
            "type": "pubkey"
          },
          {
            "name": "pack",
            "type": "pubkey"
          },
          {
            "name": "kind",
            "type": "u8"
          },
          {
            "name": "price",
            "type": "u64"
          },
          {
            "name": "burned",
            "type": "u64"
          },
          {
            "name": "toTreasury",
            "type": "u64"
          },
          {
            "name": "totalBurned",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "revealRetargeted",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "player",
            "type": "pubkey"
          },
          {
            "name": "newTargetSlot",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "revealed",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "pack",
            "type": "pubkey"
          },
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "cards",
            "type": {
              "vec": "u16"
            }
          }
        ]
      }
    },
    {
      "name": "sold",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "listing",
            "type": "pubkey"
          },
          {
            "name": "seller",
            "type": "pubkey"
          },
          {
            "name": "buyer",
            "type": "pubkey"
          },
          {
            "name": "cardId",
            "type": "u16"
          },
          {
            "name": "quantity",
            "type": "u16"
          },
          {
            "name": "priceEach",
            "type": "u64"
          },
          {
            "name": "toSeller",
            "type": "u64"
          },
          {
            "name": "burned",
            "type": "u64"
          },
          {
            "name": "toTreasury",
            "type": "u64"
          },
          {
            "name": "totalBurned",
            "type": "u64"
          }
        ]
      }
    },
    {
      "name": "winningsClaimed",
      "type": {
        "kind": "struct",
        "fields": [
          {
            "name": "owner",
            "type": "pubkey"
          },
          {
            "name": "amount",
            "type": "u64"
          }
        ]
      }
    }
  ]
};
