// Types
export {
  DexType,
  DEX_PROGRAM_IDS,
  type HopDef,
  type SwapConfig,
  type SwapResult,
  type JitoBundleConfig,
  type JitoBundleTx,
  type JitoBundleResult,
  type SimulationResult,
} from "./types";

// Instruction builder
export { PROGRAM_ID, buildSwapInstruction, buildSwapInstructionFullBalance, computeDiscriminator } from "./instruction";

// Hop data builders
export {
  makeOrcaHopData,
  makeClmmHopData,
  makeCpmmHopData,
  makeAmmHopData,
  makeMeteoraDlmmHopData,
  makePhoenixHopData,
  makePumpSwapHopData,
  makeMeteoraDammHopData,
  MIN_SQRT_PRICE_X64,
  MAX_SQRT_PRICE_X64,
  // CLMM helpers
  deriveBitmapExtensionPda,
  deriveClmmTickArrayPda,
  getClmmTickArrays,
  CLMM_TICK_ARRAY_SIZE,
  CLMM_OFFSETS,
  // Orca helpers
  deriveOrcaTickArrayPda,
  deriveOrcaOraclePda,
  getOrcaTickArrays,
  ORCA_TICK_ARRAY_SIZE,
  ORCA_OFFSETS,
} from "./hop-data";

// ALT management
export {
  collectAddresses,
  getOrReuseAlts,
  createAlt,
  extendAlt,
  MAX_ALT_ADDRESSES,
  ALT_EXTEND_BATCH,
} from "./alt";

// Transaction sending
export {
  sendAndConfirm,
  submitJitoBundle,
  pollBundleStatus,
  parseSwapOutput,
  JITO_ENDPOINTS,
  JITO_TIP_ACCOUNTS,
} from "./sender";

// High-level API
export { executeSwap, simulateSwap, executeJitoBundle } from "./swap";
