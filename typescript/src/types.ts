import {
  Connection,
  Keypair,
  PublicKey,
  AccountMeta,
  TransactionInstruction,
  AddressLookupTableAccount,
} from "@solana/web3.js";

// ============================================================================
// DEX Types
// ============================================================================

export enum DexType {
  RaydiumAmm = 0,
  RaydiumClmm = 1,
  OrcaWhirlpool = 2,
  MeteoraDlmm = 3,
  PhoenixDex = 4,
  RaydiumCpmm = 5,
  PumpSwap = 6,
  MeteoraDamm = 7,
}

export const DEX_PROGRAM_IDS: Record<DexType, PublicKey> = {
  [DexType.RaydiumAmm]: new PublicKey("675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8"),
  [DexType.RaydiumClmm]: new PublicKey("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK"),
  [DexType.OrcaWhirlpool]: new PublicKey("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"),
  [DexType.MeteoraDlmm]: new PublicKey("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo"),
  [DexType.PhoenixDex]: new PublicKey("PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY"),
  [DexType.RaydiumCpmm]: new PublicKey("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C"),
  [DexType.PumpSwap]: new PublicKey("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"),
  [DexType.MeteoraDamm]: new PublicKey("cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG"),
};

// ============================================================================
// Hop Definition
// ============================================================================

export interface HopDef {
  dexType: number;
  accounts: AccountMeta[];
  outputTokenIndex: number;
  hopData: Buffer;
}

// ============================================================================
// Swap Config (single TX via RPC)
// ============================================================================

export interface SwapConfig {
  connection: Connection;
  signer: Keypair;
  amountIn: bigint;
  minimumAmountOut: bigint;
  hops: HopDef[];
  /** Instructions to prepend (create ATA, wrap SOL, etc.) */
  preInstructions?: TransactionInstruction[];
  /** Compute unit limit override (default: auto-calculated) */
  computeUnits?: number;
  /** Priority fee in microLamports per CU (default: 100_000) */
  priorityFee?: number;
  /** Pre-loaded ALTs to use. If not provided, ALT management is skipped. */
  addressLookupTables?: AddressLookupTableAccount[];
  /** Env key for ALT persistence (default: "ALT_ADDRESS"). Set to null to skip ALT management. */
  altEnvKey?: string | null;
}

// ============================================================================
// Jito Bundle Config (multi-TX atomic bundle)
// ============================================================================

export interface JitoBundleTx {
  amountIn: bigint;
  minimumAmountOut: bigint;
  hops: HopDef[];
  preInstructions?: TransactionInstruction[];
  computeUnits?: number;
}

export interface JitoBundleConfig {
  connection: Connection;
  signer: Keypair;
  transactions: JitoBundleTx[];
  /** Tip amount in lamports (default: 1_000_000 = 0.001 SOL) */
  tipLamports?: number;
  /** Priority fee in microLamports per CU (default: 100_000) */
  priorityFee?: number;
  /** Pre-loaded ALTs. If not provided, ALT management is skipped. */
  addressLookupTables?: AddressLookupTableAccount[];
  /** Env key for ALT persistence (default: "ALT_JITO_ADDRESS"). Set to null to skip. */
  altEnvKey?: string | null;
  /** Jito block engine endpoints override */
  jitoEndpoints?: string[];
}

// ============================================================================
// Results
// ============================================================================

export interface SwapResult {
  signature: string;
  computeUnits?: number;
  outputAmount?: bigint;
}

export interface JitoBundleResult {
  bundleId: string;
  endpoint: string;
  signatures: string[];
  status?: string;
}

export interface SimulationResult {
  computeUnits: number;
  logs: string[];
  outputAmount?: bigint;
}
