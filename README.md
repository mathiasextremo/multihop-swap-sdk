# Multihop Swap SDK

SDKs for the **Solana Multihop Swap** on-chain program — execute multi-hop token swaps across 8 DEXes in a single atomic transaction.

**Program ID**: `F6CXjPBu3WYQNCaXNaCFWE6X755gK4h3mK4Jagrjb4Cq`

## Supported DEXes

| DEX | Type | Program ID |
|-----|------|-----------|
| Raydium AMM V4 | AMM | `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8` |
| Raydium CLMM | CLMM | `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK` |
| Orca Whirlpool | CLMM | `whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc` |
| Meteora DLMM | DLMM | `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo` |
| Phoenix DEX | Orderbook | `PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY` |
| Raydium CPMM | CPMM | `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` |
| PumpSwap | AMM | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` |
| Meteora DAMM V2 | CP-AMM | `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG` |

## Features

- **1-5 hop swaps** in a single transaction
- **Full balance mode** — set `amount_in = 0` to swap entire token balance
- **Jito bundles** — atomic multi-transaction execution with MEV protection
- **Address Lookup Tables** — automatic ALT management for large routes
- **Compact instruction format** — optimized for minimal TX size (~48 bytes for 3-hop)
- **Tick array helpers** — PDA derivation for CLMM and Orca tick arrays

## SDKs

Both SDKs expose the same API:

- [`typescript/`](./typescript/) — TypeScript SDK
- [`rust/`](./rust/) — Rust SDK

## Quick Start (TypeScript)

```bash
cd typescript && npm install && npm run build
```

```typescript
import {
  executeSwap,
  simulateSwap,
  DexType,
  makeOrcaHopData,
  deriveOrcaTickArrayPda,
  deriveOrcaOraclePda,
  getOrcaTickArrays,
} from "multihop-swap-sdk";
import { Connection, Keypair, PublicKey } from "@solana/web3.js";

const connection = new Connection("https://api.mainnet-beta.solana.com");
const wallet = Keypair.fromSecretKey(/* ... */);

// Build hop accounts for an Orca Whirlpool swap
const aToB = true;
const tickArrays = getOrcaTickArrays(whirlpool, tickCurrent, tickSpacing, aToB);
const oracle = deriveOrcaOraclePda(whirlpool);

const result = await executeSwap({
  connection,
  signer: wallet,
  amountIn: 1_000_000n, // 1 USDC (6 decimals)
  minimumAmountOut: 900_000n,
  hops: [{
    dexType: DexType.OrcaWhirlpool,
    accounts: [
      // 16 accounts: token programs, mints, vaults, tick arrays, oracle, DEX program
      // See hop-data.ts for full account layout per DEX
    ],
    outputTokenIndex: 9, // Token Owner Account B (for a_to_b)
    hopData: makeOrcaHopData(aToB),
  }],
});

console.log("TX:", result.signature);
```

## Quick Start (Rust)

Add to `Cargo.toml`:
```toml
[dependencies]
multihop-sdk = { path = "./rust" }
```

```rust
use multihop_sdk::{
    execute_swap, SwapConfig, DexType, HopDef,
    make_orca_hop_data, get_orca_tick_arrays, derive_orca_oracle_pda,
};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{signature::Keypair, pubkey::Pubkey};

let rpc = RpcClient::new("https://api.mainnet-beta.solana.com");
let wallet = Keypair::from_bytes(&[/* ... */]).unwrap();

let a_to_b = true;
let tick_arrays = get_orca_tick_arrays(&whirlpool, tick_current, tick_spacing, a_to_b);
let oracle = derive_orca_oracle_pda(&whirlpool);

let result = execute_swap(&SwapConfig {
    rpc_client: &rpc,
    signer: &wallet,
    amount_in: 1_000_000,
    minimum_amount_out: 900_000,
    hops: vec![HopDef {
        dex_type: DexType::OrcaWhirlpool,
        accounts: vec![/* ... */],
        output_token_index: 9,
        hop_data: make_orca_hop_data(a_to_b),
    }],
    pre_instructions: vec![],
    compute_units: None,
    priority_fee: None,
    address_lookup_tables: vec![],
}).unwrap();

println!("TX: {}", result.signature);
```

## Instruction Format

The on-chain program uses a compact binary format:

```
[discriminator (8)] [amount_in (u64 LE, 8)] [min_out (u64 LE, 8)] [borsh_vec_len (u32 LE, 4)] [hop_blob]
```

### Hop Blob

```
[hop_count (u8, 1)]
[per hop:
  dex_type (u8, 1)
  accounts_len (u8, 1)
  output_token_index (u8, 1)
  data_len (u8, 1)
  data (N bytes)
]
```

### Hop Data per DEX

| DEX | Size | Content |
|-----|------|---------|
| Raydium AMM V4 | 0 | — |
| Raydium CLMM | 1 | `zero_to_one` flag |
| Orca Whirlpool | 1 | `a_to_b` flag |
| Meteora DLMM | 0 | — |
| Phoenix DEX | 17 | `side(1) + base_lot_size(8) + quote_lot_size(8)` |
| Raydium CPMM | 0 | — |
| PumpSwap | 1 | `direction` (0=sell, 1=buy) |
| Meteora DAMM V2 | 0 | — |

## Account Layout

Each hop requires DEX-specific accounts. The **last account** must always be the DEX program ID (used for CPI invoke).

See the doc comments in `hop-data.ts` / `hop_data.rs` for the full account layout per DEX.

### Transaction Account List

```
[0] user (signer, writable)
[1] TOKEN_PROGRAM_ID (readonly)
[2..] remaining_accounts (flattened hop accounts from all hops)
```

## Jito Bundles

Execute multiple swaps atomically with MEV protection:

```typescript
import { executeJitoBundle } from "multihop-swap-sdk";

const result = await executeJitoBundle({
  connection,
  signer: wallet,
  transactions: [
    { amountIn: 10_000_000n, minimumAmountOut: 1n, hops: [/* hop 1 */] },
    { amountIn: 0n, minimumAmountOut: 1n, hops: [/* hop 2, full balance */] },
  ],
  tipLamports: 1_000_000, // 0.001 SOL tip
});

console.log("Bundle:", result.bundleId);
```

## Full Balance Mode

Set `amountIn = 0` to swap the entire balance of the input token account. The on-chain program reads the actual ATA balance before the first CPI.

Useful for the second leg of an arbitrage: buy Token X, then sell all of Token X.

## Address Lookup Tables

For 3+ hop routes, transactions may exceed the 1232-byte limit. Use ALTs:

```typescript
import { collectAddresses, createAlt } from "multihop-swap-sdk";

const addresses = collectAddresses(hop1.accounts, hop2.accounts, hop3.accounts);
const alt = await createAlt(connection, wallet, addresses);

await executeSwap({
  // ...
  addressLookupTables: [alt],
  altEnvKey: null, // disable auto ALT management
});
```

## Error Codes

### On-Chain Program Errors (6000-6010)

| Code | Name | Description |
|------|------|-------------|
| 6000 | SlippageExceeded | Final output < minimum_amount_out |
| 6001 | SwapFailed | Output amount is zero |
| 6002 | InvalidDexType | Unsupported DEX type |
| 6003 | InsufficientAccounts | Not enough accounts for hop |
| 6004 | InvalidHopData | Wrong hop_data length |
| 6005 | EmptyRoute | No hops provided |
| 6006 | TooManyHops | More than 5 hops |
| 6007 | Overflow | Arithmetic overflow |
| 6008 | InvalidDexProgram | DEX program ID mismatch |
| 6009 | InvalidTokenAccount | Not a valid SPL token account |
| 6010 | InsufficientBalance | Input balance is zero |

### Common CPI Errors (from DEX programs)

| Code | Hex | Name | Meaning |
|------|-----|------|---------|
| 2014 | 0x7de | ConstraintTokenMint | Token mint mismatch in DEX |
| 2015 | 0x7df | ConstraintTokenOwner | Token account owner mismatch in DEX |

## License

MIT
