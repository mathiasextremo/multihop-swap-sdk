import { PublicKey } from "@solana/web3.js";

// Sqrt price limits for Orca & CLMM
export const MIN_SQRT_PRICE_X64 = 4295048016n;
export const MAX_SQRT_PRICE_X64 = 79226673515401279992447579055n;

const RAYDIUM_CLMM_PROGRAM = new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");
const ORCA_WHIRLPOOL_PROGRAM = new PublicKey("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc");
const BITMAP_EXTENSION_SEED = Buffer.from("pool_tick_array_bitmap_extension");

// Tick array sizes per DEX
// Raydium CLMM: 60 ticks per array (confirmed by on-chain data + Raydium SDK V2)
export const CLMM_TICK_ARRAY_SIZE = 60;
export const ORCA_TICK_ARRAY_SIZE = 88;

// ===== Pool state offsets =====

/** Raydium CLMM pool state offsets (after 8-byte Anchor discriminator) */
export const CLMM_OFFSETS = {
  AMM_CONFIG: 9,
  TOKEN_MINT_0: 73,
  TOKEN_MINT_1: 105,
  TOKEN_VAULT_0: 137,
  TOKEN_VAULT_1: 169,
  OBSERVATION: 201,
  TICK_SPACING: 235,  // u16 LE
  TICK_CURRENT: 269,  // i32 LE
} as const;

/** Orca Whirlpool pool state offsets (after 8-byte discriminator) */
export const ORCA_OFFSETS = {
  TICK_SPACING: 41,    // u16 LE
  TICK_CURRENT: 81,    // i32 LE
  TOKEN_MINT_A: 101,
  TOKEN_VAULT_A: 133,
  TOKEN_MINT_B: 181,
  TOKEN_VAULT_B: 213,
} as const;

/**
 * Derive the tick_array_bitmap_extension PDA for a Raydium CLMM pool.
 * Required when the pool overflows the default tick array bitmap.
 * Seeds: ["pool_tick_array_bitmap_extension", pool_state_pubkey]
 */
export function deriveBitmapExtensionPda(poolState: PublicKey): PublicKey {
  const [pda] = PublicKey.findProgramAddressSync(
    [BITMAP_EXTENSION_SEED, poolState.toBuffer()],
    RAYDIUM_CLMM_PROGRAM,
  );
  return pda;
}

// ===== CLMM tick array helpers =====

/**
 * Derive a single Raydium CLMM tick array PDA.
 * Seeds: ["tick_array", pool, startIndex as i32 Big-Endian]
 */
export function deriveClmmTickArrayPda(pool: PublicKey, startIndex: number): PublicKey {
  const buf = Buffer.alloc(4);
  buf.writeInt32BE(startIndex, 0);
  const [pda] = PublicKey.findProgramAddressSync(
    [Buffer.from("tick_array"), pool.toBuffer(), buf],
    RAYDIUM_CLMM_PROGRAM,
  );
  return pda;
}

/**
 * Get 3 tick array PDAs for a Raydium CLMM swap.
 *
 * Returns 3 tick arrays for maximum price range coverage. The on-chain program
 * loops through all provided tick arrays dynamically.
 *
 * **Important**: Not all tick arrays may be initialized on-chain. Callers should
 * validate existence with `getMultipleAccountsInfo` and replace missing ones
 * with duplicates of the first valid array.
 *
 * @param pool - Pool state pubkey
 * @param tickCurrent - Current tick index (read from pool at offset 269, i32 LE)
 * @param tickSpacing - Pool tick spacing (read from pool at offset 235, u16 LE)
 * @param zeroToOne - true = token_0 → token_1 (price DOWN)
 * @returns 3 tick array pubkeys ordered for the swap direction
 */
export function getClmmTickArrays(
  pool: PublicKey,
  tickCurrent: number,
  tickSpacing: number,
  zeroToOne: boolean,
): [PublicKey, PublicKey, PublicKey] {
  const step = tickSpacing * CLMM_TICK_ARRAY_SIZE;
  const startIndex = Math.floor(tickCurrent / step) * step;
  const dir = zeroToOne ? -1 : 1;
  return [
    deriveClmmTickArrayPda(pool, startIndex),
    deriveClmmTickArrayPda(pool, startIndex + dir * step),
    deriveClmmTickArrayPda(pool, startIndex + dir * 2 * step),
  ];
}

// ===== Orca Whirlpool tick array helpers =====

/**
 * Derive a single Orca Whirlpool tick array PDA.
 * Seeds: ["tick_array", whirlpool, startIndex.toString()]
 */
export function deriveOrcaTickArrayPda(whirlpool: PublicKey, startIndex: number): PublicKey {
  const [pda] = PublicKey.findProgramAddressSync(
    [Buffer.from("tick_array"), whirlpool.toBuffer(), Buffer.from(startIndex.toString())],
    ORCA_WHIRLPOOL_PROGRAM,
  );
  return pda;
}

/**
 * Derive the Orca Whirlpool oracle PDA.
 * Seeds: ["oracle", whirlpool]
 */
export function deriveOrcaOraclePda(whirlpool: PublicKey): PublicKey {
  const [pda] = PublicKey.findProgramAddressSync(
    [Buffer.from("oracle"), whirlpool.toBuffer()],
    ORCA_WHIRLPOOL_PROGRAM,
  );
  return pda;
}

/**
 * Get 3 tick array PDAs for an Orca Whirlpool swap.
 *
 * Orca requires exactly 3 tick arrays. The on-chain CPI handler accepts 2 or 3;
 * when 2 are provided it duplicates the last. Sending 3 unique arrays gives
 * better price range coverage and avoids InsufficientFunds errors.
 *
 * **Important**: Not all tick arrays may be initialized on-chain (pools with
 * sparse liquidity). Callers should validate existence with
 * `getMultipleAccountsInfo` and replace missing ones with duplicates of the
 * first valid array to avoid AccountOwnedByWrongProgram errors.
 *
 * @param whirlpool - Whirlpool pubkey
 * @param tickCurrentIndex - Current tick (read from pool at offset 81, i32 LE)
 * @param tickSpacing - Pool tick spacing (read from pool at offset 41, u16 LE)
 * @param aToB - true = token_A → token_B (price DOWN)
 * @returns 3 tick array pubkeys ordered for the swap direction
 */
export function getOrcaTickArrays(
  whirlpool: PublicKey,
  tickCurrentIndex: number,
  tickSpacing: number,
  aToB: boolean,
): [PublicKey, PublicKey, PublicKey] {
  const step = tickSpacing * ORCA_TICK_ARRAY_SIZE;
  const startIndex = Math.floor(tickCurrentIndex / step) * step;
  const dir = aToB ? -1 : 1;
  return [
    deriveOrcaTickArrayPda(whirlpool, startIndex),
    deriveOrcaTickArrayPda(whirlpool, startIndex + dir * step),
    deriveOrcaTickArrayPda(whirlpool, startIndex + dir * 2 * step),
  ];
}

/** Write a u128 LE into a buffer at the given offset */
function writeU128LE(buf: Buffer, val: bigint, offset: number): void {
  for (let i = 0; i < 16; i++) {
    buf[offset + i] = Number(val & 0xffn);
    val >>= 8n;
  }
}

/**
 * Orca Whirlpool hop data for swap_v2 (SparseSwap).
 *
 * Compact format: a_to_b(1) = 1 byte
 * (sqrt_price_limit and amount_specified_is_input computed on-chain)
 *
 * Account layout (15 + DEX program):
 *   0: Token Program A, 1: Token Program B, 2: Memo Program,
 *   3: Token Authority (signer), 4: Whirlpool, 5: Token Mint A, 6: Token Mint B,
 *   7: Token Owner Account A (input if a_to_b), 8: Token Vault A,
 *   9: Token Owner Account B (input if b_to_a), 10: Token Vault B,
 *   11-13: Tick Arrays (2 or 3, auto-reordered on-chain), 14: Oracle
 *
 * output_token_index: a_to_b=9, b_to_a=7
 * CPI discriminator: [43, 4, 237, 11, 26, 201, 30, 98] (swap_v2)
 */
export function makeOrcaHopData(aToB: boolean): Buffer {
  const hopData = Buffer.alloc(1);
  hopData[0] = aToB ? 1 : 0;
  return hopData;
}

/**
 * Raydium CLMM hop data: direction flag (1 byte).
 * sqrt_price_limit and is_base_input computed on-chain.
 * @param zeroToOne - true if swapping token_0 → token_1 (price goes DOWN)
 */
export function makeClmmHopData(zeroToOne: boolean): Buffer {
  const hopData = Buffer.alloc(1);
  hopData[0] = zeroToOne ? 1 : 0;
  return hopData;
}

/**
 * Raydium CPMM hop data: empty (no extra params)
 */
export function makeCpmmHopData(): Buffer {
  return Buffer.alloc(0);
}

/**
 * Meteora DLMM hop data: empty (no extra params)
 */
export function makeMeteoraDlmmHopData(): Buffer {
  return Buffer.alloc(0);
}

/**
 * Phoenix DEX hop data: side(1) + base_lot_size(u64 LE, 8) + quote_lot_size(u64 LE, 8)
 * @param side - 0 = Bid (buy base with quote), 1 = Ask (sell base for quote)
 */
export function makePhoenixHopData(side: number, baseLotSize: bigint, quoteLotSize: bigint): Buffer {
  const hopData = Buffer.alloc(17);
  hopData[0] = side;
  hopData.writeBigUInt64LE(baseLotSize, 1);
  hopData.writeBigUInt64LE(quoteLotSize, 9);
  return hopData;
}

/**
 * Raydium AMM V4 hop data: empty (no extra params)
 *
 * Account layout (18 = 17 named + 1 DEX program for invoke):
 *   0: SPL Token Program, 1: AMM ID, 2: AMM Authority, 3: AMM Open Orders,
 *   4: AMM Target Orders, 5: AMM Coin Vault, 6: AMM PC Vault,
 *   7: Serum Program, 8: Serum Market, 9: Serum Bids, 10: Serum Asks,
 *   11: Serum Event Queue, 12: Serum Coin Vault, 13: Serum PC Vault,
 *   14: Serum Vault Signer, 15: User Source Token (input), 16: User Dest Token (output),
 *   17: User Owner (signer)
 *
 * input_token_index: 15, output_token_index: 16
 */
export function makeAmmHopData(): Buffer {
  return Buffer.alloc(0);
}

/**
 * PumpSwap hop data: direction(1)
 * @param isBuy - true = buy_exact_quote_in (quote→base), false = sell (base→quote)
 */
export function makePumpSwapHopData(isBuy: boolean): Buffer {
  const hopData = Buffer.alloc(1);
  hopData[0] = isBuy ? 1 : 0;
  return hopData;
}

/**
 * Meteora DAMM V2 (CP-AMM) hop data: empty (no extra params)
 *
 * Account layout (15 = 14 named + 1 DEX program for invoke):
 *   0: Pool Authority (fixed: HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC),
 *   1: Pool, 2: Input Token Account, 3: Output Token Account,
 *   4: Token A Vault, 5: Token B Vault,
 *   6: Token A Mint, 7: Token B Mint,
 *   8: Payer (signer), 9: Token A Program, 10: Token B Program,
 *   11: Referral (optional, use DAMM program as dummy),
 *   12: Event Authority PDA (seeds: ["__event_authority"]),
 *   13: DAMM V2 Program (self-ref),
 *   14: DAMM V2 Program (for invoke)
 *
 * input_token_index: 2, output_token_index: 3
 * CPI discriminator: [248, 198, 158, 145, 225, 117, 135, 200] (swap)
 */
export function makeMeteoraDammHopData(): Buffer {
  return Buffer.alloc(0);
}
