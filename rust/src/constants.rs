use solana_sdk::pubkey;
use solana_sdk::pubkey::Pubkey;

/// Multihop swap program ID.
pub const PROGRAM_ID: Pubkey = pubkey!("F6CXjPBu3WYQNCaXNaCFWE6X755gK4h3mK4Jagrjb4Cq");

/// SPL Token program ID.
pub const TOKEN_PROGRAM_ID: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

/// SPL Token-2022 program ID (used by Orca swap_v2 for Token-2022 mints).
pub const TOKEN_2022_PROGRAM_ID: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// SPL Memo program ID (required by Orca swap_v2).
pub const MEMO_PROGRAM_ID: Pubkey = pubkey!("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr");

/// DEX program IDs, indexed by DexType discriminator.
pub const DEX_PROGRAM_IDS: [Pubkey; 8] = [
    pubkey!("675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8"), // 0: RaydiumAmm
    pubkey!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK"), // 1: RaydiumClmm
    pubkey!("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"),  // 2: OrcaWhirlpool
    pubkey!("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo"),  // 3: MeteoraDlmm
    pubkey!("PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY"),  // 4: PhoenixDex
    pubkey!("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C"), // 5: RaydiumCpmm
    pubkey!("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA"),  // 6: PumpSwap
    pubkey!("cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG"),  // 7: MeteoraDamm
];

/// Jito block engine endpoints for bundle submission.
pub const JITO_ENDPOINTS: &[&str] = &[
    "https://frankfurt.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://amsterdam.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://ny.mainnet.block-engine.jito.wtf/api/v1/bundles",
    "https://mainnet.block-engine.jito.wtf/api/v1/bundles",
];

/// Jito tip accounts (randomly selected for each bundle).
pub const JITO_TIP_ACCOUNTS: &[&str] = &[
    "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
    "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe",
    "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
    "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
    "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
    "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
    "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
    "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
];

/// Maximum addresses per Address Lookup Table.
pub const MAX_ALT_ADDRESSES: usize = 256;

/// Batch size for ALT extend operations.
pub const ALT_EXTEND_BATCH: usize = 20;

/// Default priority fee in microlamports per CU.
pub const DEFAULT_PRIORITY_FEE: u64 = 100_000;

/// Default compute units per hop.
pub const DEFAULT_CU_PER_HOP: u32 = 300_000;

/// Default Jito tip in lamports (0.001 SOL).
pub const DEFAULT_TIP_LAMPORTS: u64 = 1_000_000;

/// PDA seed for Raydium CLMM tick array bitmap extension.
/// Used to derive the bitmap extension account when the pool overflows the default bitmap.
/// Seeds: `[BITMAP_EXTENSION_SEED, pool_state_pubkey]`, program = Raydium CLMM.
pub const BITMAP_EXTENSION_SEED: &[u8] = b"pool_tick_array_bitmap_extension";

/// Minimum sqrt price for CLMM/Orca (price → 0, for a_to_b / zero_to_one direction).
pub const MIN_SQRT_PRICE_X64: u128 = 4_295_048_016;

/// Maximum sqrt price for CLMM/Orca (price → ∞, for b_to_a / one_to_zero direction).
pub const MAX_SQRT_PRICE_X64: u128 = 79_226_673_515_401_279_992_447_579_055;
