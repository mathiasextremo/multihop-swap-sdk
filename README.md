# Solana Multihop Swap SDK

On-chain Solana program for **circular arbitrage** — an alternative to Jupiter for executing multi-hop token swaps across multiple DEXes in a single atomic transaction.

The SDK lets you define a route of 1 to 5 hops. The on-chain program automatically transfers the output of each hop as the input of the next hop, so you only specify the entry amount and the minimum expected output. This makes it ideal for circular arbitrage (e.g., SOL → USDC → Token → SOL) where the output of the last hop must exceed the input of the first.

**Program ID**: `F6CXjPBu3WYQNCaXNaCFWE6X755gK4h3mK4Jagrjb4Cq` (mainnet)

## Supported DEXes

The on-chain program supports 8 DEXes via CPI (Cross-Program Invocation):

| # | DEX | Type | Program ID |
|---|-----|------|-----------|
| 0 | Raydium AMM V4 | Classic AMM | `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8` |
| 1 | Raydium CLMM | Concentrated Liquidity | `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK` |
| 2 | Orca Whirlpool | Concentrated Liquidity | `whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc` |
| 3 | Meteora DLMM | Dynamic Liquidity | `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo` |
| 4 | Phoenix DEX | Central Limit Order Book | `PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY` |
| 5 | Raydium CPMM | Constant Product AMM | `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` |
| 6 | PumpSwap | Bonding Curve AMM | `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA` |
| 7 | Meteora DAMM V2 | Constant Product AMM | `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG` |

## How It Works

```
┌──────────┐     ┌──────────┐     ┌──────────┐
│  Hop 0   │────▶│  Hop 1   │────▶│  Hop 2   │
│ Orca     │     │ CLMM     │     │ Meteora  │
│ SOL→USDC │     │ USDC→RAY │     │ RAY→SOL  │
│ out=100  │     │ out=50   │     │ out=1.05 │
└──────────┘     └──────────┘     └──────────┘
   in=1 SOL        in=100 USDC      in=50 RAY
                  (auto from hop 0) (auto from hop 1)
```

The on-chain program:
1. Reads the input token balance (or uses the specified `amount_in`)
2. Executes CPI to the first DEX
3. Measures the output balance
4. Passes it as input to the next hop
5. Repeats for all hops
6. Verifies the final output >= `minimum_amount_out`

## SDKs

Both SDKs expose the same API:

| | TypeScript | Rust |
|---|-----------|------|
| Path | [`typescript/`](./typescript/) | [`rust/`](./rust/) |
| Install | `cd typescript && npm install` | Add to `Cargo.toml` |
| Build | `npm run build` | `cargo build` |

## Address Lookup Tables (ALTs)

Multi-hop transactions can exceed Solana's 1232-byte transaction limit. **Address Lookup Tables** compress account references from 32 bytes to 1 byte each.

You should **create an ALT once** and **reuse it** across transactions:

```typescript
import { collectAddresses, createAlt, executeSwap } from "multihop-swap-sdk";

// First time: create ALT with all addresses used in your routes
const addresses = collectAddresses(hop1Accounts, hop2Accounts, hop3Accounts);
const alt = await createAlt(connection, wallet, addresses);
// Save alt.key somewhere (env, config) for reuse

// Every swap: pass the ALT
await executeSwap({
  connection, signer: wallet,
  amountIn: 1_000_000n, minimumAmountOut: 1n,
  hops: [hop1, hop2, hop3],
  addressLookupTables: [alt],
  altEnvKey: null,
});
```

## Full Balance Mode

Set `amountIn = 0` to swap the **entire token balance** of the input account. The on-chain program reads the actual ATA balance before the first CPI.

This is critical for **Jito bundle arbitrage** — buy tokens in TX1, then sell all in TX2:

```typescript
import { executeJitoBundle, DexType, makeOrcaHopData } from "multihop-swap-sdk";

const result = await executeJitoBundle({
  connection, signer: wallet,
  transactions: [
    // TX1: Buy token with exact amount
    { amountIn: 10_000_000n, minimumAmountOut: 1n, hops: [buyHop] },
    // TX2: Sell ALL tokens (full balance mode)
    { amountIn: 0n, minimumAmountOut: 9_500_000n, hops: [sellHop] },
  ],
  tipLamports: 1_000_000, // 0.001 SOL Jito tip
});
```

## Transaction Submission

Three ways to submit transactions:

### 1. Standard RPC

```typescript
import { executeSwap } from "multihop-swap-sdk";
const result = await executeSwap({ connection, signer, amountIn, minimumAmountOut, hops });
```

### 2. Jito HTTP Bundle

```typescript
import { executeJitoBundle } from "multihop-swap-sdk";
const result = await executeJitoBundle({
  connection, signer,
  transactions: [{ amountIn, minimumAmountOut, hops }],
  tipLamports: 1_000_000,
  jitoEndpoints: [
    "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://amsterdam.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://ny.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://mainnet.block-engine.jito.wtf/api/v1/bundles",
  ],
});
```

### 3. Jito gRPC

Build the transaction with `buildSwapInstruction()` and submit via the Jito gRPC client (`jito-ts` or `jito-sdk`). The instruction format is the same.

---

## Code Examples

### TypeScript — Single Hop: Raydium CLMM SOL → USDC

```typescript
import {
  executeSwap, simulateSwap, buildSwapInstruction,
  DexType, makeClmmHopData,
  deriveClmmTickArrayPda, deriveBitmapExtensionPda,
  getClmmTickArrays, CLMM_OFFSETS,
} from "multihop-swap-sdk";
import { Connection, Keypair, PublicKey } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID, getAssociatedTokenAddressSync, NATIVE_MINT } from "@solana/spl-token";

const connection = new Connection("https://api.mainnet-beta.solana.com");
const wallet = Keypair.fromSecretKey(/* your key */);

// Raydium CLMM SOL/USDC pool (mainnet)
const CLMM_PROGRAM = new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");
const POOL = new PublicKey("8sLbNZoA1cfnvMJLPfp98ZLAnFSYCFApfJKMbiXNLwxj");
const AMM_CONFIG = new PublicKey("9iFER3bpjf1PTTCQCfTRu17EJgvsxo9pVyA9QWwEuX4x");
const SOL_VAULT = new PublicKey("6P4tvbzRY6Bh3MiWDHuLqyHywovsRwRpfskPvyeSoHsz");
const USDC_VAULT = new PublicKey("6mK4Pxs6GhwnessH7CvPivqDYauiHZmAdbEFDpXFk9zt");
const OBSERVATION = new PublicKey("3MsJXVvievxAbsMsaT6TS4i6oMitD9jazucuq3X234tC");
const SOL_MINT = new PublicKey("So11111111111111111111111111111111111111112");
const USDC_MINT = new PublicKey("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");
const TOKEN_2022 = new PublicKey("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
const MEMO = new PublicKey("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr");

// Read pool state to get current tick
const poolData = await connection.getAccountInfo(POOL);
const tickSpacing = poolData!.data.readUInt16LE(CLMM_OFFSETS.TICK_SPACING);
const tickCurrent = poolData!.data.readInt32LE(CLMM_OFFSETS.TICK_CURRENT);

// Derive tick arrays and bitmap extension
const zeroToOne = true; // SOL (token0) → USDC (token1)
const tickArrays = getClmmTickArrays(POOL, tickCurrent, tickSpacing, zeroToOne);
const bitmapExtension = deriveBitmapExtensionPda(POOL);

// User token accounts
const userSolAta = getAssociatedTokenAddressSync(SOL_MINT, wallet.publicKey);
const userUsdcAta = getAssociatedTokenAddressSync(USDC_MINT, wallet.publicKey);

const hop = {
  dexType: DexType.RaydiumClmm,
  outputTokenIndex: 4, // Output Token Account
  hopData: makeClmmHopData(zeroToOne),
  accounts: [
    { pubkey: wallet.publicKey, isSigner: true, isWritable: true },    // 0: User
    { pubkey: AMM_CONFIG, isSigner: false, isWritable: false },        // 1: AMM Config
    { pubkey: POOL, isSigner: false, isWritable: true },               // 2: Pool State
    { pubkey: userSolAta, isSigner: false, isWritable: true },         // 3: Input Token (SOL)
    { pubkey: userUsdcAta, isSigner: false, isWritable: true },        // 4: Output Token (USDC)
    { pubkey: SOL_VAULT, isSigner: false, isWritable: true },          // 5: Input Vault
    { pubkey: USDC_VAULT, isSigner: false, isWritable: true },         // 6: Output Vault
    { pubkey: OBSERVATION, isSigner: false, isWritable: true },        // 7: Observation
    { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },  // 8: Token Program
    { pubkey: TOKEN_2022, isSigner: false, isWritable: false },        // 9: Token-2022
    { pubkey: MEMO, isSigner: false, isWritable: false },              // 10: Memo Program
    { pubkey: SOL_MINT, isSigner: false, isWritable: false },          // 11: Input Mint
    { pubkey: USDC_MINT, isSigner: false, isWritable: false },         // 12: Output Mint
    { pubkey: bitmapExtension, isSigner: false, isWritable: false },   // 13: Bitmap Extension
    { pubkey: tickArrays[0], isSigner: false, isWritable: true },      // 14: Tick Array 0
    { pubkey: tickArrays[1], isSigner: false, isWritable: true },      // 15: Tick Array 1
    { pubkey: tickArrays[2], isSigner: false, isWritable: true },      // 16: Tick Array 2
    { pubkey: CLMM_PROGRAM, isSigner: false, isWritable: false },      // LAST: DEX Program
  ],
};

// Simulate first
const sim = await simulateSwap({
  connection, signer: wallet,
  amountIn: 100_000_000n, // 0.1 SOL
  minimumAmountOut: 1n,
  hops: [hop],
});
console.log(`Output: ${sim.outputAmount} USDC (${sim.computeUnits} CU)`);

// Execute for real
const result = await executeSwap({
  connection, signer: wallet,
  amountIn: 100_000_000n,
  minimumAmountOut: sim.outputAmount! * 99n / 100n, // 1% slippage
  hops: [hop],
});
console.log(`TX: https://solscan.io/tx/${result.signature}`);
```

### TypeScript — 2-Hop Arbitrage: CLMM → Meteora DLMM (Jito Bundle)

```typescript
import {
  executeJitoBundle, DexType,
  makeClmmHopData, makeMeteoraDlmmHopData,
  getClmmTickArrays, deriveBitmapExtensionPda,
} from "multihop-swap-sdk";

// Meteora DLMM SOL/USDC pool (mainnet)
const DLMM_PROGRAM = new PublicKey("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo");
const LB_PAIR = new PublicKey("BGm1tav58oGcsQJehL9WXBFXF7D27vZsKefj4xJKD5Y");
const RESERVE_X = new PublicKey("DwZz4S1Z1LBXomzmncQRVKCYhjCqSAMQ6RPKbUAadr7H"); // SOL
const RESERVE_Y = new PublicKey("4N22J4vW2juHocTntJNmXywSonYjkndCwahjZ2cYLDgb"); // USDC
const ORACLE = new PublicKey("ETc6tqgLrr7wXsH8u2QBK1CyXHX3kvV6WQjBz4cf3sCj");
const BITMAP_EXT = new PublicKey("BzQsUBAbd21nrNDgc7D55EwnABC16uZJ41mgxxqYydHJ");
const EVENT_AUTH = new PublicKey("D1ZN9Wj1fRSUQfCjhvnu1hqDMT7hzjzBBpi12nVniYD6");

// Bin arrays (need to resolve dynamically based on active_id)
const BIN_ARRAY_0 = new PublicKey("D6ervPBg2dK8U77vdj5ptpQx1Ti9MDLjkyTgxKFCH6pm");
const BIN_ARRAY_1 = new PublicKey("9tQvQWsuFkd3AqqoEbkG3YF3aSG1Kt1rdPDrTCaxzuhn");
const BIN_ARRAY_2 = new PublicKey("DKmQ4WQJm5Xkxwo9fcNmWknn18qUWyhLB5UDW4Vwmocv");

// Hop 1: CLMM SOL → USDC (same as single-hop example above)
const clmmHop = { /* ... build as shown above ... */ };

// Hop 2: Meteora DLMM USDC → SOL
const meteoraHop = {
  dexType: DexType.MeteoraDlmm,
  outputTokenIndex: 5, // User Token Out (SOL)
  hopData: makeMeteoraDlmmHopData(),
  accounts: [
    { pubkey: LB_PAIR, isSigner: false, isWritable: true },           // 0: LB Pair
    { pubkey: BITMAP_EXT, isSigner: false, isWritable: false },        // 1: Bitmap Extension
    { pubkey: RESERVE_Y, isSigner: false, isWritable: true },          // 2: Reserve X (USDC in)
    { pubkey: RESERVE_X, isSigner: false, isWritable: true },          // 3: Reserve Y (SOL out)
    { pubkey: userUsdcAta, isSigner: false, isWritable: true },        // 4: User Token In (USDC)
    { pubkey: userSolAta, isSigner: false, isWritable: true },         // 5: User Token Out (SOL)
    { pubkey: USDC_MINT, isSigner: false, isWritable: false },         // 6: Token X Mint
    { pubkey: SOL_MINT, isSigner: false, isWritable: false },          // 7: Token Y Mint
    { pubkey: ORACLE, isSigner: false, isWritable: true },             // 8: Oracle
    { pubkey: DLMM_PROGRAM, isSigner: false, isWritable: false },      // 9: Host Fee (dummy)
    { pubkey: wallet.publicKey, isSigner: true, isWritable: false },   // 10: User/Signer
    { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },  // 11: Token X Program
    { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },  // 12: Token Y Program
    { pubkey: EVENT_AUTH, isSigner: false, isWritable: false },        // 13: Event Authority
    { pubkey: DLMM_PROGRAM, isSigner: false, isWritable: false },      // 14: DLMM Program (event CPI)
    { pubkey: BIN_ARRAY_0, isSigner: false, isWritable: true },        // 15: Bin Array 0
    { pubkey: BIN_ARRAY_1, isSigner: false, isWritable: true },        // 16: Bin Array 1
    { pubkey: BIN_ARRAY_2, isSigner: false, isWritable: true },        // 17: Bin Array 2
    { pubkey: DLMM_PROGRAM, isSigner: false, isWritable: false },      // LAST: DEX Program
  ],
};

// Circular arb: SOL → USDC (CLMM) → SOL (Meteora)
// TX1: Execute the 2-hop swap
// TX2: Full balance mode to sell remaining tokens
const result = await executeJitoBundle({
  connection, signer: wallet,
  transactions: [
    {
      amountIn: 1_000_000_000n, // 1 SOL
      minimumAmountOut: 1_005_000_000n, // Expect 0.5% profit minimum
      hops: [clmmHop, meteoraHop],
    },
  ],
  tipLamports: 500_000, // 0.0005 SOL tip
});

console.log(`Bundle: ${result.bundleId}`);
console.log(`TX: https://solscan.io/tx/${result.signatures[0]}`);
```

### Rust — Single Hop: Raydium CPMM SOL → USDC

```rust
use multihop_sdk::{
    execute_swap, simulate_swap, SwapConfig, DexType, HopDef,
    make_cpmm_hop_data,
};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{
    pubkey, pubkey::Pubkey, signature::Keypair,
    instruction::AccountMeta,
};
use spl_token::ID as TOKEN_PROGRAM_ID;

// Raydium CPMM SOL/USDC pool (mainnet)
const CPMM_PROGRAM: Pubkey = pubkey!("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C");
const POOL: Pubkey = pubkey!("7JuwJuNU88gurFnyWeiyGKbFmExMWcmRZntn9imEzdny");
const AMM_CONFIG: Pubkey = pubkey!("D4FPEruKEHrG5TenZ2mpDGEfu1iUvTiqBxvpU8HLBvC2");
const AUTHORITY: Pubkey = pubkey!("GpMZbSM2GgvTKHJirzeGfMFoaZ8UR2X7F4v8vHTvxFbL");
const SOL_VAULT: Pubkey = pubkey!("7VLUXrnSSDo9BfCa4NWaQs68g7ddDY1sdXBKW6Xswj9Y");
const USDC_VAULT: Pubkey = pubkey!("3rzbbW5Q8MA7sCaowf28hNgACNPecdS2zceWy7Ptzua9");
const OBSERVATION: Pubkey = pubkey!("4MYrPgjgFceyhtwhG1ZX8UVb4wn1aQB5wzMimtFqg7U8");
const SOL_MINT: Pubkey = pubkey!("So11111111111111111111111111111111111111112");
const USDC_MINT: Pubkey = pubkey!("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");

fn main() {
    let rpc = RpcClient::new("https://api.mainnet-beta.solana.com");
    let wallet = Keypair::from_bytes(&[/* your key */]).unwrap();
    let user = wallet.pubkey();

    // Derive user ATAs
    let user_sol_ata = spl_associated_token_account::get_associated_token_address(&user, &SOL_MINT);
    let user_usdc_ata = spl_associated_token_account::get_associated_token_address(&user, &USDC_MINT);

    let hop = HopDef {
        dex_type: DexType::RaydiumCpmm,
        output_token_index: 5, // Output Token Account
        hop_data: make_cpmm_hop_data(),
        accounts: vec![
            AccountMeta::new(user, true),                              // 0: User (signer)
            AccountMeta::new_readonly(AUTHORITY, false),                // 1: Authority PDA
            AccountMeta::new_readonly(AMM_CONFIG, false),               // 2: AMM Config
            AccountMeta::new(POOL, false),                             // 3: Pool State
            AccountMeta::new(user_sol_ata, false),                     // 4: Input Token (SOL)
            AccountMeta::new(user_usdc_ata, false),                    // 5: Output Token (USDC)
            AccountMeta::new(SOL_VAULT, false),                        // 6: Input Vault
            AccountMeta::new(USDC_VAULT, false),                       // 7: Output Vault
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),        // 8: Input Token Program
            AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),        // 9: Output Token Program
            AccountMeta::new_readonly(SOL_MINT, false),                // 10: Input Mint
            AccountMeta::new_readonly(USDC_MINT, false),               // 11: Output Mint
            AccountMeta::new(OBSERVATION, false),                      // 12: Observation
            AccountMeta::new_readonly(CPMM_PROGRAM, false),            // 13: DEX Program (LAST)
        ],
    };

    // Simulate
    let sim = simulate_swap(&SwapConfig {
        rpc_client: &rpc,
        signer: &wallet,
        amount_in: 100_000_000, // 0.1 SOL
        minimum_amount_out: 1,
        hops: vec![hop.clone()],
        pre_instructions: vec![],
        compute_units: None,
        priority_fee: None,
        address_lookup_tables: vec![],
    }).unwrap();

    println!("Output: {} USDC ({} CU)", sim.output_amount.unwrap_or(0), sim.compute_units);

    // Execute
    let result = execute_swap(&SwapConfig {
        rpc_client: &rpc,
        signer: &wallet,
        amount_in: 100_000_000,
        minimum_amount_out: sim.output_amount.unwrap_or(0) * 99 / 100,
        hops: vec![hop],
        pre_instructions: vec![],
        compute_units: None,
        priority_fee: None,
        address_lookup_tables: vec![],
    }).unwrap();

    println!("TX: https://solscan.io/tx/{}", result.signature);
}
```

### Rust — Jito Bundle with Full Balance Mode

```rust
use multihop_sdk::{
    execute_jito_bundle, JitoBundleConfig, DexType, HopDef,
    make_orca_hop_data, get_orca_tick_arrays, derive_orca_oracle_pda,
};

// TX1: Buy token (exact amount)
let buy_hop = HopDef {
    dex_type: DexType::OrcaWhirlpool,
    output_token_index: 9,
    hop_data: make_orca_hop_data(true), // a_to_b
    accounts: vec![/* ... Orca accounts ... */],
};

// TX2: Sell ALL tokens back (full balance mode, amount_in = 0)
let sell_hop = HopDef {
    dex_type: DexType::RaydiumCpmm,
    output_token_index: 5,
    hop_data: make_cpmm_hop_data(),
    accounts: vec![/* ... CPMM accounts ... */],
};

let result = execute_jito_bundle(&JitoBundleConfig {
    rpc_client: &rpc,
    signer: &wallet,
    transactions: vec![
        multihop_sdk::JitoBundleTx {
            amount_in: 1_000_000_000, // 1 SOL
            minimum_amount_out: 1,
            hops: vec![buy_hop],
            pre_instructions: vec![],
            compute_units: None,
        },
        multihop_sdk::JitoBundleTx {
            amount_in: 0, // FULL BALANCE MODE
            minimum_amount_out: 1_005_000_000, // Expect profit
            hops: vec![sell_hop],
            pre_instructions: vec![],
            compute_units: None,
        },
    ],
    tip_lamports: Some(1_000_000),
    priority_fee: None,
    address_lookup_tables: vec![],
    jito_endpoints: None,
}).unwrap();

println!("Bundle ID: {}", result.bundle_id);
```

## Instruction Format

The on-chain program uses a compact binary format to minimize transaction size:

```
[discriminator (8)] [amount_in (u64 LE, 8)] [min_out (u64 LE, 8)] [blob_len (u32 LE, 4)] [hop_blob]
```

### Hop Blob

```
[hop_count (u8)]
[per hop:
  dex_type   (u8)  — DEX enum value (0-7)
  acc_len    (u8)  — number of accounts for this hop
  out_idx    (u8)  — output token account index
  data_len   (u8)  — hop_data length
  data       (N)   — DEX-specific parameters
]
```

### Hop Data per DEX

| DEX | Size | Content |
|-----|------|---------|
| Raydium AMM V4 | 0 | — |
| Raydium CLMM | 1 byte | `zero_to_one` direction flag |
| Orca Whirlpool | 1 byte | `a_to_b` direction flag |
| Meteora DLMM | 0 | — |
| Phoenix DEX | 17 bytes | `side(1) + base_lot_size(8) + quote_lot_size(8)` |
| Raydium CPMM | 0 | — |
| PumpSwap | 1 byte | `direction` (0=sell, 1=buy) |
| Meteora DAMM V2 | 0 | — |

## Account Layout Rules

1. The **last account** in each hop must be the **DEX program ID** (used for CPI invoke)
2. Account layouts are DEX-specific — see `hop-data.ts` / `hop_data.rs` for full documentation per DEX
3. Tick arrays (CLMM, Orca) must be validated on-chain before use — not all derived PDAs exist
4. CLMM tick array PDA seed uses **Big-Endian i32**: `["tick_array", pool, startIndex.to_be_bytes()]`
5. Orca tick array PDA seed uses **string**: `["tick_array", whirlpool, startIndex.toString()]`

## Error Codes

| Code | Name | Description |
|------|------|-------------|
| 6000 | SlippageExceeded | Final output < minimum_amount_out |
| 6001 | SwapFailed | Output amount is zero |
| 6002 | InvalidDexType | Unsupported DEX type (not 0-7) |
| 6003 | InsufficientAccounts | Not enough accounts for hop |
| 6004 | InvalidHopData | Wrong hop_data length for DEX |
| 6005 | EmptyRoute | No hops provided |
| 6006 | TooManyHops | More than 5 hops |
| 6007 | Overflow | Arithmetic overflow |
| 6008 | InvalidDexProgram | Last account doesn't match expected DEX program |
| 6009 | InvalidTokenAccount | Not a valid SPL token account |
| 6010 | InsufficientBalance | Input balance is zero |

## Mainnet Pool Addresses (SOL/USDC)

For testing, here are verified mainnet pools:

| DEX | Pool Address |
|-----|-------------|
| Raydium CLMM | `8sLbNZoA1cfnvMJLPfp98ZLAnFSYCFApfJKMbiXNLwxj` |
| Meteora DLMM | `BGm1tav58oGcsQJehL9WXBFXF7D27vZsKefj4xJKD5Y` |
| Phoenix DEX | `4DoNfFBfF7UokCC2FQzriy7yHK6DY6NVdYpuekQ5pRgg` |
| Raydium CPMM | `7JuwJuNU88gurFnyWeiyGKbFmExMWcmRZntn9imEzdny` |

## License

MIT
