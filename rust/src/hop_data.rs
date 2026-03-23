//! Hop data builders for each supported DEX.
//!
//! Each builder creates the DEX-specific parameter bytes (`hop_data`) that the
//! on-chain program passes to the CPI call. The account ordering for each DEX
//! is documented on the builder function.

use solana_sdk::pubkey;
use solana_sdk::pubkey::Pubkey;


const RAYDIUM_CLMM_PROGRAM: Pubkey = pubkey!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");
const ORCA_WHIRLPOOL_PROGRAM: Pubkey = pubkey!("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc");

/// CLMM tick arrays contain 60 ticks each.
pub const CLMM_TICK_ARRAY_SIZE: i32 = 60;

/// Orca Whirlpool tick arrays contain 88 ticks each.
pub const ORCA_TICK_ARRAY_SIZE: i32 = 88;

/// Raydium CLMM pool state offsets (after 8-byte Anchor discriminator).
pub mod clmm_offsets {
    pub const AMM_CONFIG: usize = 9;
    pub const TOKEN_MINT_0: usize = 73;
    pub const TOKEN_MINT_1: usize = 105;
    pub const TOKEN_VAULT_0: usize = 137;
    pub const TOKEN_VAULT_1: usize = 169;
    pub const OBSERVATION: usize = 201;
    /// u16 LE
    pub const TICK_SPACING: usize = 235;
    /// i32 LE
    pub const TICK_CURRENT: usize = 269;
}

/// Orca Whirlpool pool state offsets (after 8-byte discriminator).
pub mod orca_offsets {
    /// u16 LE
    pub const TICK_SPACING: usize = 41;
    /// i32 LE
    pub const TICK_CURRENT: usize = 81;
    pub const TOKEN_MINT_A: usize = 101;
    pub const TOKEN_VAULT_A: usize = 133;
    pub const TOKEN_MINT_B: usize = 181;
    pub const TOKEN_VAULT_B: usize = 213;
}

// ===== CLMM tick array helpers =====

/// Derive a single Raydium CLMM tick array PDA.
/// Seeds: `["tick_array", pool, start_index as i32 Big-Endian]`
pub fn derive_clmm_tick_array_pda(pool: &Pubkey, start_index: i32) -> Pubkey {
    let start_bytes = start_index.to_be_bytes();
    let (pda, _) = Pubkey::find_program_address(
        &[b"tick_array", pool.as_ref(), &start_bytes],
        &RAYDIUM_CLMM_PROGRAM,
    );
    pda
}

/// Get 3 tick array PDAs for a Raydium CLMM swap.
///
/// Returns 3 tick arrays for maximum price range coverage. The on-chain program
/// loops through all provided tick arrays dynamically.
///
/// **Important**: Not all tick arrays may be initialized on-chain. Callers should
/// validate existence and replace missing ones with duplicates of the first valid array.
///
/// - `tick_current`: read from pool at offset 269 (i32 LE)
/// - `tick_spacing`: read from pool at offset 235 (u16 LE)
/// - `zero_to_one`: true = token_0 → token_1 (price DOWN)
pub fn get_clmm_tick_arrays(
    pool: &Pubkey,
    tick_current: i32,
    tick_spacing: u16,
    zero_to_one: bool,
) -> [Pubkey; 3] {
    let step = tick_spacing as i32 * CLMM_TICK_ARRAY_SIZE;
    let start = (tick_current as f64 / step as f64).floor() as i32 * step;
    let dir: i32 = if zero_to_one { -1 } else { 1 };
    [
        derive_clmm_tick_array_pda(pool, start),
        derive_clmm_tick_array_pda(pool, start + dir * step),
        derive_clmm_tick_array_pda(pool, start + dir * 2 * step),
    ]
}

/// Derive the tick_array_bitmap_extension PDA for a Raydium CLMM pool.
/// Seeds: `["pool_tick_array_bitmap_extension", pool]`
pub fn derive_bitmap_extension_pda(pool: &Pubkey) -> Pubkey {
    let (pda, _) = Pubkey::find_program_address(
        &[crate::constants::BITMAP_EXTENSION_SEED, pool.as_ref()],
        &RAYDIUM_CLMM_PROGRAM,
    );
    pda
}

// ===== Orca Whirlpool tick array helpers =====

/// Derive a single Orca Whirlpool tick array PDA.
/// Seeds: `["tick_array", whirlpool, start_index.to_string()]`
pub fn derive_orca_tick_array_pda(whirlpool: &Pubkey, start_index: i32) -> Pubkey {
    let index_str = start_index.to_string();
    let (pda, _) = Pubkey::find_program_address(
        &[b"tick_array", whirlpool.as_ref(), index_str.as_bytes()],
        &ORCA_WHIRLPOOL_PROGRAM,
    );
    pda
}

/// Derive the Orca Whirlpool oracle PDA.
/// Seeds: `["oracle", whirlpool]`
pub fn derive_orca_oracle_pda(whirlpool: &Pubkey) -> Pubkey {
    let (pda, _) = Pubkey::find_program_address(
        &[b"oracle", whirlpool.as_ref()],
        &ORCA_WHIRLPOOL_PROGRAM,
    );
    pda
}

/// Get 3 tick array PDAs for an Orca Whirlpool swap.
///
/// Orca requires exactly 3 tick arrays. The on-chain CPI handler accepts 2 or 3;
/// when 2 are provided it duplicates the last. Sending 3 unique arrays gives
/// better price range coverage.
///
/// **Important**: Not all tick arrays may be initialized on-chain (pools with
/// sparse liquidity). Callers should validate existence and replace missing ones
/// with duplicates of the first valid array to avoid AccountOwnedByWrongProgram.
///
/// - `tick_current`: read from pool at offset 81 (i32 LE)
/// - `tick_spacing`: read from pool at offset 41 (u16 LE)
/// - `a_to_b`: true = token_A → token_B (price DOWN)
pub fn get_orca_tick_arrays(
    whirlpool: &Pubkey,
    tick_current: i32,
    tick_spacing: u16,
    a_to_b: bool,
) -> [Pubkey; 3] {
    let step = tick_spacing as i32 * ORCA_TICK_ARRAY_SIZE;
    let start = (tick_current as f64 / step as f64).floor() as i32 * step;
    let dir: i32 = if a_to_b { -1 } else { 1 };
    [
        derive_orca_tick_array_pda(whirlpool, start),
        derive_orca_tick_array_pda(whirlpool, start + dir * step),
        derive_orca_tick_array_pda(whirlpool, start + dir * 2 * step),
    ]
}

/// Build hop_data for **Raydium CLMM** (concentrated liquidity).
///
/// # Compact format (1 byte)
/// | Offset | Size | Field          | Description                              |
/// |--------|------|----------------|------------------------------------------|
/// | 0      | 1    | zero_to_one    | 1 = token_0→token_1, 0 = token_1→token_0 |
///
/// sqrt_price_limit and is_base_input are computed on-chain.
///
/// # Account layout (13 base + tick arrays + DEX program)
/// | Index | Account              | Signer | Writable | Notes                    |
/// |-------|----------------------|--------|----------|--------------------------|
/// | 0     | Payer / User         | ✓      | ✓        |                          |
/// | 1     | AMM Config           |        |          |                          |
/// | 2     | Pool State           |        | ✓        |                          |
/// | 3     | Input Token Account  |        | ✓        | ← input_token_index      |
/// | 4     | Output Token Account |        | ✓        | ← typical output_token_index |
/// | 5     | Input Vault          |        | ✓        |                          |
/// | 6     | Output Vault         |        | ✓        |                          |
/// | 7     | Observation State    |        | ✓        |                          |
/// | 8     | Token Program        |        |          |                          |
/// | 9     | Token-2022 Program   |        |          |                          |
/// | 10    | Memo Program         |        |          |                          |
/// | 11    | Input Vault Mint     |        |          |                          |
/// | 12    | Output Vault Mint    |        |          |                          |
/// | 13    | Bitmap Extension     |        |          | Optional (readonly). Only if pool overflows default bitmap. PDA: `["pool_tick_array_bitmap_extension", pool_pubkey]` |
/// | 13/14..| Tick Array accounts |        | ✓        | Variable count (2-5)     |
/// | LAST  | CLMM Program ID      |        |          | Verified on-chain        |
///
/// # Direction
/// - `zero_to_one = true`: token_0 → token_1 (price DOWN)
/// - `zero_to_one = false`: token_1 → token_0 (price UP)
///
/// # CPI discriminator
/// `[43, 4, 237, 11, 26, 201, 30, 98]` (swap_v2)
///
/// # Tick array PDA derivation
/// Seeds: `["tick_array", pool_pubkey, start_tick_index_as_i32_BE]`
/// Program: Raydium CLMM (`CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK`)
///
/// **Important**: For b_to_a direction, Raydium uses Rust integer truncation
/// (toward zero) not floor division:
/// ```text
/// expected_first = trunc(tick / step) * step + step
/// ```
/// This differs from floor division for negative ticks.
pub fn make_clmm_hop_data(zero_to_one: bool) -> Vec<u8> {
    vec![if zero_to_one { 1 } else { 0 }]
}

/// Build hop_data for **Raydium CPMM** (CP-Swap / LaunchLab).
///
/// No hop_data required — returns empty vec.
///
/// # Account layout (14 fixed)
/// | Index | Account              | Signer | Writable | Notes                    |
/// |-------|----------------------|--------|----------|--------------------------|
/// | 0     | Payer / User         | ✓      | ✓        |                          |
/// | 1     | Authority PDA        |        |          | Seeds: vault_and_lp_mint_auth_seed |
/// | 2     | AMM Config           |        |          |                          |
/// | 3     | Pool State           |        | ✓        |                          |
/// | 4     | Input Token Account  |        | ✓        | ← input_token_index      |
/// | 5     | Output Token Account |        | ✓        | ← output_token_index     |
/// | 6     | Input Vault          |        | ✓        |                          |
/// | 7     | Output Vault         |        | ✓        |                          |
/// | 8     | Input Token Program  |        |          |                          |
/// | 9     | Output Token Program |        |          |                          |
/// | 10    | Input Token Mint     |        |          |                          |
/// | 11    | Output Token Mint    |        |          |                          |
/// | 12    | Observation State    |        | ✓        |                          |
/// | 13    | CPMM Program ID      |        |          | Verified on-chain        |
///
/// # CPI discriminator
/// `[143, 190, 90, 218, 196, 30, 51, 222]` (swap_base_input)
pub fn make_cpmm_hop_data() -> Vec<u8> {
    vec![]
}

/// Build hop_data for **Raydium AMM V4** (legacy).
///
/// No hop_data required — returns empty vec.
///
/// # Account layout (18 fixed)
/// | Index | Account                  | Signer | Writable | Notes               |
/// |-------|--------------------------|--------|----------|---------------------|
/// | 0     | SPL Token Program        |        |          |                     |
/// | 1     | AMM ID                   |        | ✓        |                     |
/// | 2     | AMM Authority            |        |          |                     |
/// | 3     | AMM Open Orders          |        | ✓        |                     |
/// | 4     | AMM Target Orders        |        | ✓        |                     |
/// | 5     | Pool Coin Token Account  |        | ✓        |                     |
/// | 6     | Pool PC Token Account    |        | ✓        |                     |
/// | 7     | Serum/OpenBook Program   |        |          |                     |
/// | 8     | Serum Market             |        | ✓        |                     |
/// | 9     | Serum Bids               |        | ✓        |                     |
/// | 10    | Serum Asks               |        | ✓        |                     |
/// | 11    | Serum Event Queue        |        | ✓        |                     |
/// | 12    | Serum Coin Vault         |        | ✓        |                     |
/// | 13    | Serum PC Vault           |        | ✓        |                     |
/// | 14    | Serum Vault Signer       |        |          |                     |
/// | 15    | User Source Token Acct   |        | ✓        | ← input_token_index |
/// | 16    | User Dest Token Account  |        | ✓        | ← output_token_index|
/// | 17    | User Owner (signer)      | ✓      |          |                     |
///
/// Note: Account 17 (last named) is the AMM V4 program ID for invoke.
///
/// # CPI discriminator
/// Single byte: `9` (swap_base_in)
pub fn make_amm_hop_data() -> Vec<u8> {
    vec![]
}

/// Build hop_data for **Meteora DLMM** (discrete liquidity market maker).
///
/// No hop_data required — returns empty vec.
///
/// # Account layout (15 base + bin arrays + DEX program)
/// | Index | Account              | Signer | Writable | Notes                    |
/// |-------|----------------------|--------|----------|--------------------------|
/// | 0     | LB Pair              |        | ✓        |                          |
/// | 1     | Bitmap Extension     |        |          | Optional (may be dummy)  |
/// | 2     | Reserve X            |        | ✓        | Token X vault            |
/// | 3     | Reserve Y            |        | ✓        | Token Y vault            |
/// | 4     | User Token In        |        | ✓        | ← input_token_index      |
/// | 5     | User Token Out       |        | ✓        | ← output_token_index     |
/// | 6     | Token X Mint         |        |          |                          |
/// | 7     | Token Y Mint         |        |          |                          |
/// | 8     | Oracle               |        | ✓        |                          |
/// | 9     | Host Fee In          |        |          | Optional (use DEX program as dummy) |
/// | 10    | User (signer)        | ✓      |          |                          |
/// | 11    | Token X Program      |        |          |                          |
/// | 12    | Token Y Program      |        |          |                          |
/// | 13    | Event Authority      |        |          |                          |
/// | 14    | DLMM Program         |        |          | For event CPI            |
/// | 15..  | Bin Array accounts   |        | ✓        | Variable count           |
/// | LAST  | DLMM Program ID      |        |          | Verified on-chain        |
///
/// # CPI discriminator
/// `[248, 198, 158, 145, 225, 117, 135, 200]` (swap)
pub fn make_meteora_dlmm_hop_data() -> Vec<u8> {
    vec![]
}

/// Build hop_data for **Orca Whirlpool** (swap_v2 / SparseSwap).
///
/// # Compact format (1 byte)
/// | Offset | Size | Field  | Description         |
/// |--------|------|--------|---------------------|
/// | 0      | 1    | a_to_b | 1 = A→B, 0 = B→A   |
///
/// sqrt_price_limit and amount_specified_is_input are computed on-chain.
///
/// # Account layout (15 swap_v2 accounts + DEX program)
/// | Index | Account              | Signer | Writable | Notes                       |
/// |-------|----------------------|--------|----------|-----------------------------|
/// | 0     | Token Program A      |        |          | SPL Token                    |
/// | 1     | Token Program B      |        |          | SPL Token (or Token-2022)     |
/// | 2     | Memo Program         |        |          | MemoSq4gqA...                 |
/// | 3     | Token Authority/User | ✓      |          |                               |
/// | 4     | Whirlpool            |        | ✓        |                               |
/// | 5     | Token Mint A         |        |          |                               |
/// | 6     | Token Mint B         |        |          |                               |
/// | 7     | Token Owner Acct A   |        | ✓        | ← input if a_to_b             |
/// | 8     | Token Vault A        |        | ✓        |                               |
/// | 9     | Token Owner Acct B   |        | ✓        | ← input if b_to_a             |
/// | 10    | Token Vault B        |        | ✓        |                               |
/// | 11    | Tick Array 0         |        | ✓        | Must exist on-chain            |
/// | 12    | Tick Array 1         |        | ✓        | Must exist on-chain            |
/// | 13    | Tick Array 2         |        | ✓        | Optional (on-chain dupes TA1 if omitted) |
/// | 14    | Oracle               |        | ✓        |                               |
/// | LAST  | Orca Program ID      |        |          | Verified on-chain              |
///
/// Note: On-chain CPI uses swap_v2 (SparseSwap) which auto-reorders tick arrays.
/// Accepts 2 or 3 tick arrays. With 3, better price range coverage.
/// Tick arrays must be initialized on-chain (owner = Orca program, not SystemProgram).
///
/// # CPI discriminator
/// `[43, 4, 237, 11, 26, 201, 30, 98]` (swap_v2)
///
/// # Direction
/// - `a_to_b = true`: token_A → token_B, input_index=7
/// - `a_to_b = false`: token_B → token_A, input_index=9
pub fn make_orca_hop_data(a_to_b: bool) -> Vec<u8> {
    vec![if a_to_b { 1 } else { 0 }]
}

/// Build hop_data for **Phoenix DEX** (order book).
///
/// # Format (17 bytes)
/// | Offset | Size | Field          | Description                           |
/// |--------|------|----------------|---------------------------------------|
/// | 0      | 1    | side           | 0 = Bid (buy base), 1 = Ask (sell base) |
/// | 1      | 8    | base_lot_size  | u64 LE, from market header            |
/// | 9      | 8    | quote_lot_size | u64 LE, from market header            |
///
/// # Account layout (10 fixed)
/// | Index | Account              | Signer | Writable | Notes                        |
/// |-------|----------------------|--------|----------|------------------------------|
/// | 0     | Phoenix Program      |        |          | First per Phoenix convention |
/// | 1     | Log Authority PDA    |        |          |                              |
/// | 2     | Market               |        | ✓        |                              |
/// | 3     | Trader / User        | ✓      |          |                              |
/// | 4     | Base Account         |        | ✓        | ← input if Ask (side=1)      |
/// | 5     | Quote Account        |        | ✓        | ← input if Bid (side=0)      |
/// | 6     | Base Vault           |        | ✓        | PDA                          |
/// | 7     | Quote Vault          |        | ✓        | PDA                          |
/// | 8     | Token Program        |        |          |                              |
/// | 9     | Phoenix Program      |        |          | Duplicate for invoke         |
///
/// # Direction
/// - `side = 0` (Bid): buy base with quote. Input=quote(5), output=base(4)
/// - `side = 1` (Ask): sell base for quote. Input=base(4), output=quote(5)
///
/// # Lot sizes
/// Must match the market header. For SOL/USDC:
/// - base_lot_size = 1_000_000 (0.001 SOL)
/// - quote_lot_size = 1 (0.000001 USDC)
pub fn make_phoenix_hop_data(side: u8, base_lot_size: u64, quote_lot_size: u64) -> Vec<u8> {
    let mut buf = vec![0u8; 17];
    buf[0] = side;
    buf[1..9].copy_from_slice(&base_lot_size.to_le_bytes());
    buf[9..17].copy_from_slice(&quote_lot_size.to_le_bytes());
    buf
}

/// Build hop_data for **Meteora DAMM V2** (CP-AMM).
///
/// No hop_data required — returns empty vec.
///
/// # Account layout (15 = 14 named + 1 DEX program for invoke)
/// | Index | Account              | Signer | Writable | Notes                    |
/// |-------|----------------------|--------|----------|--------------------------|
/// | 0     | Pool Authority       |        |          | Fixed: HLnpSz9h2S...     |
/// | 1     | Pool                 |        | ✓        |                          |
/// | 2     | Input Token Account  |        | ✓        | ← input_token_index      |
/// | 3     | Output Token Account |        | ✓        | ← output_token_index     |
/// | 4     | Token A Vault        |        | ✓        |                          |
/// | 5     | Token B Vault        |        | ✓        |                          |
/// | 6     | Token A Mint         |        |          |                          |
/// | 7     | Token B Mint         |        |          |                          |
/// | 8     | Payer / User         | ✓      |          |                          |
/// | 9     | Token A Program      |        |          |                          |
/// | 10    | Token B Program      |        |          |                          |
/// | 11    | Referral (optional)  |        |          | Use DAMM program as dummy |
/// | 12    | Event Authority PDA  |        |          | Seeds: `["__event_authority"]` |
/// | 13    | DAMM V2 Program      |        |          | Self-ref for Anchor events |
/// | 14    | DAMM V2 Program      |        |          | For invoke               |
///
/// # CPI discriminator
/// `[248, 198, 158, 145, 225, 117, 135, 200]` (swap)
pub fn make_meteora_damm_hop_data() -> Vec<u8> {
    vec![]
}

/// Build hop_data for **PumpSwap**.
///
/// # Format (1 byte)
/// | Offset | Size | Field     | Description                            |
/// |--------|------|-----------|----------------------------------------|
/// | 0      | 1    | direction | 0 = sell (base→quote), 1 = buy (quote→base) |
///
/// # Account layout — sell (22 accounts)
/// | Index | Account                    | Signer | Writable | Notes                |
/// |-------|----------------------------|--------|----------|----------------------|
/// | 0     | Pool                       |        | ✓        |                      |
/// | 1     | User                       | ✓      | ✓        |                      |
/// | 2     | Global Config              |        |          |                      |
/// | 3     | Base Mint                  |        |          |                      |
/// | 4     | Quote Mint                 |        |          |                      |
/// | 5     | User Base Token Account    |        | ✓        | ← input (sell)       |
/// | 6     | User Quote Token Account   |        | ✓        | ← output (sell)      |
/// | 7     | Pool Base Vault            |        | ✓        |                      |
/// | 8     | Pool Quote Vault           |        | ✓        |                      |
/// | 9     | Protocol Fee Recipient     |        |          |                      |
/// | 10    | Protocol Fee Recipient ATA |        | ✓        |                      |
/// | 11    | Base Token Program         |        |          |                      |
/// | 12    | Quote Token Program        |        |          |                      |
/// | 13    | System Program             |        |          |                      |
/// | 14    | Associated Token Program   |        |          |                      |
/// | 15    | Event Authority            |        |          |                      |
/// | 16    | PumpSwap Program (self)     |        |          | Anchor self-ref      |
/// | 17    | Creator Vault ATA          |        | ✓        |                      |
/// | 18    | Creator Vault Authority    |        |          |                      |
/// | 19    | Fee Config                 |        |          |                      |
/// | 20    | Fee Program                |        |          |                      |
/// | 21    | PumpSwap Program           |        |          | For invoke           |
///
/// # Account layout — buy (24 accounts)
/// Same as sell 0-16, then:
/// | 17    | Creator Vault ATA          |        | ✓        |                      |
/// | 18    | Creator Vault Authority    |        |          |                      |
/// | 19    | Global Volume Accumulator  |        |          |                      |
/// | 20    | User Volume Accumulator    |        | ✓        |                      |
/// | 21    | Fee Config                 |        |          |                      |
/// | 22    | Fee Program                |        |          |                      |
/// | 23    | PumpSwap Program           |        |          | For invoke           |
///
/// # CPI discriminators
/// - sell: `[51, 230, 133, 164, 1, 127, 131, 173]`
/// - buy:  `[198, 46, 21, 82, 180, 217, 232, 112]`
pub fn make_pumpswap_hop_data(is_buy: bool) -> Vec<u8> {
    vec![if is_buy { 1 } else { 0 }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clmm_hop_data_zero_to_one() {
        let data = make_clmm_hop_data(true);
        assert_eq!(data.len(), 1);
        assert_eq!(data[0], 1); // zero_to_one = true
    }

    #[test]
    fn test_clmm_hop_data_one_to_zero() {
        let data = make_clmm_hop_data(false);
        assert_eq!(data.len(), 1);
        assert_eq!(data[0], 0); // zero_to_one = false
    }

    #[test]
    fn test_cpmm_empty() {
        assert!(make_cpmm_hop_data().is_empty());
    }

    #[test]
    fn test_amm_empty() {
        assert!(make_amm_hop_data().is_empty());
    }

    #[test]
    fn test_meteora_dlmm_empty() {
        assert!(make_meteora_dlmm_hop_data().is_empty());
    }

    #[test]
    fn test_meteora_damm_empty() {
        assert!(make_meteora_damm_hop_data().is_empty());
    }

    #[test]
    fn test_orca_a_to_b() {
        let data = make_orca_hop_data(true);
        assert_eq!(data.len(), 1);
        assert_eq!(data[0], 1); // a_to_b = true
    }

    #[test]
    fn test_orca_b_to_a() {
        let data = make_orca_hop_data(false);
        assert_eq!(data.len(), 1);
        assert_eq!(data[0], 0); // a_to_b = false
    }

    #[test]
    fn test_phoenix_ask() {
        let data = make_phoenix_hop_data(1, 1_000_000, 1);
        assert_eq!(data.len(), 17);
        assert_eq!(data[0], 1); // Ask
        let base_lot = u64::from_le_bytes(data[1..9].try_into().unwrap());
        assert_eq!(base_lot, 1_000_000);
        let quote_lot = u64::from_le_bytes(data[9..17].try_into().unwrap());
        assert_eq!(quote_lot, 1);
    }

    #[test]
    fn test_pumpswap_sell() {
        let data = make_pumpswap_hop_data(false);
        assert_eq!(data, vec![0]);
    }

    #[test]
    fn test_pumpswap_buy() {
        let data = make_pumpswap_hop_data(true);
        assert_eq!(data, vec![1]);
    }
}
