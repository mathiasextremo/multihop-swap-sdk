//! # Multihop Swap SDK
//!
//! Client SDK for the [multihop-swap](https://github.com/) on-chain program.
//! Supports building, simulating, and executing multi-hop swaps across 7 Solana DEXes.
//!
//! ## Supported DEXes
//!
//! | DEX | Type | Accounts | hop_data |
//! |-----|------|----------|----------|
//! | Raydium AMM V4 | Legacy AMM | 18 fixed | None |
//! | Raydium CLMM | Concentrated liquidity | 13 + tick arrays | 1 byte (direction) |
//! | Orca Whirlpool | Concentrated liquidity (swap_v2) | 16 fixed | 1 byte (a_to_b) |
//! | Meteora DLMM | Discrete liquidity | 15 + bin arrays | None |
//! | Phoenix DEX | Order book | 10 fixed | 17 bytes |
//! | Raydium CPMM | Constant product | 14 fixed | None |
//! | PumpSwap | Bonding curve | 22/24 | 1 byte |
//!
//! ## Quick Start
//!
//! ```rust,ignore
//! use multihop_sdk::*;
//!
//! // Build a single-hop CPMM swap
//! let hop = HopDef {
//!     dex_type: DexType::RaydiumCpmm,
//!     accounts: cpmm_accounts,
//!     output_token_index: 5,
//!     hop_data: make_cpmm_hop_data(),
//! };
//!
//! // Simulate first to get expected output
//! let sim = simulate_swap(&SwapConfig {
//!     rpc_client: &rpc,
//!     signer: &keypair,
//!     amount_in: 10_000_000,  // 0.01 SOL
//!     minimum_amount_out: 1,
//!     hops: vec![hop.clone()],
//!     pre_instructions: vec![create_ata_ix],
//!     compute_units: Some(400_000),
//!     priority_fee: None,
//!     address_lookup_tables: vec![],
//! })?;
//!
//! // Execute with slippage protection
//! let result = execute_swap(&SwapConfig {
//!     minimum_amount_out: sim.output_amount.unwrap(),
//!     ..config
//! })?;
//! ```
//!
//! ## Full Balance Mode
//!
//! Set `amount_in = 0` to swap the entire input token balance:
//!
//! ```rust,ignore
//! let ix = build_swap_instruction_full_balance(&user, min_out, &hops);
//! ```
//!
//! ## Address Lookup Tables (ALTs)
//!
//! For multi-hop swaps that exceed the 1232-byte transaction limit:
//!
//! ```rust,ignore
//! let addresses = collect_addresses(&[&hops]);
//! let alts = get_or_reuse_alts(&rpc, &payer, &addresses, &existing_keys, 100_000)?;
//! // Pass `alts` to SwapConfig.address_lookup_tables
//! ```
//!
//! ## Jito Bundles
//!
//! For MEV-protected atomic multi-transaction execution:
//!
//! ```rust,ignore
//! let result = execute_jito_bundle(&JitoBundleConfig {
//!     rpc_client: &rpc,
//!     signer: &keypair,
//!     transactions: vec![tx1, tx2],
//!     tip_lamports: Some(1_000_000),
//!     ..Default::default()
//! })?;
//! ```
//!
//! ## On-Chain Error Codes
//!
//! | Code | Name | Description |
//! |------|------|-------------|
//! | 6000 | SlippageExceeded | Final output < minimum_amount_out |
//! | 6001 | SwapFailed | Output amount is zero |
//! | 6002 | InvalidDexType | Unsupported DEX type |
//! | 6003 | InsufficientAccounts | Not enough accounts for hop |
//! | 6004 | InvalidHopData | Wrong hop_data length |
//! | 6005 | EmptyRoute | No hops provided |
//! | 6006 | TooManyHops | More than 5 hops |
//! | 6007 | Overflow | Arithmetic overflow |
//! | 6008 | InvalidDexProgram | DEX program ID mismatch |
//! | 6009 | InvalidTokenAccount | Not a valid SPL token account |
//! | 6010 | InsufficientBalance | Input balance is zero |

pub mod types;
pub mod constants;
pub mod instruction;
pub mod hop_data;
pub mod sender;
pub mod alt;
pub mod swap;
pub mod jito;

// Re-export public API
pub use types::*;
pub use constants::*;
pub use instruction::*;
pub use hop_data::*;
pub use sender::parse_swap_output;
pub use alt::{collect_addresses, create_alt, extend_alt, get_or_reuse_alts};
pub use swap::{execute_swap, simulate_swap};
pub use jito::execute_jito_bundle;
