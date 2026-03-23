use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::signature::Signature;
use solana_sdk::address_lookup_table::AddressLookupTableAccount;

/// DEX types supported by the multihop-swap program.
/// Each variant maps to a u8 discriminator used in the on-chain instruction data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DexType {
    /// Raydium AMM V4 (legacy). 18 fixed accounts. No hop_data.
    RaydiumAmm = 0,
    /// Raydium CLMM (concentrated liquidity). 13+ accounts (variable tick arrays). hop_data: 1 byte (direction).
    RaydiumClmm = 1,
    /// Orca Whirlpool (swap_v2). 16 accounts (15 fixed + DEX program). hop_data: 1 byte (a_to_b).
    OrcaWhirlpool = 2,
    /// Meteora DLMM (discrete liquidity). 15+ accounts (variable bin arrays). No hop_data.
    MeteoraDlmm = 3,
    /// Phoenix DEX (order book). 10 fixed accounts. hop_data: 17 bytes.
    PhoenixDex = 4,
    /// Raydium CPMM (CP-Swap / LaunchLab). 14 fixed accounts. No hop_data.
    RaydiumCpmm = 5,
    /// PumpSwap. 22 (sell) or 24 (buy) accounts. hop_data: 1 byte.
    PumpSwap = 6,
    /// Meteora DAMM V2 (CP-AMM). 15 fixed accounts. No hop_data.
    MeteoraDamm = 7,
}

impl DexType {
    pub fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::RaydiumAmm),
            1 => Some(Self::RaydiumClmm),
            2 => Some(Self::OrcaWhirlpool),
            3 => Some(Self::MeteoraDlmm),
            4 => Some(Self::PhoenixDex),
            5 => Some(Self::RaydiumCpmm),
            6 => Some(Self::PumpSwap),
            7 => Some(Self::MeteoraDamm),
            _ => None,
        }
    }
}

/// A single hop in a multi-hop swap route.
///
/// Each hop describes one DEX swap with its accounts and parameters.
/// The last account in `accounts` MUST be the DEX program ID (verified on-chain).
#[derive(Debug, Clone)]
pub struct HopDef {
    /// DEX type discriminator (0-6).
    pub dex_type: DexType,
    /// All accounts for this hop, in the exact order the on-chain CPI expects.
    /// The LAST account MUST be the DEX program ID (used for invoke and verified on-chain).
    pub accounts: Vec<AccountMeta>,
    /// Index within `accounts` of the user's output token account.
    /// Used by the on-chain program to read balance before/after CPI.
    pub output_token_index: u8,
    /// DEX-specific parameters encoded as bytes.
    /// See `hop_data` module for builders.
    pub hop_data: Vec<u8>,
}

/// Configuration for a single-transaction swap via RPC.
pub struct SwapConfig<'a> {
    /// RPC client for sending the transaction.
    pub rpc_client: &'a solana_client::rpc_client::RpcClient,
    /// Keypair that signs the transaction (payer + authority).
    pub signer: &'a solana_sdk::signer::keypair::Keypair,
    /// Input amount in smallest token units (lamports, micro-USDC, etc.).
    /// Set to 0 for "full balance" mode (on-chain reads actual balance).
    pub amount_in: u64,
    /// Minimum acceptable output after all hops (slippage protection).
    /// On-chain error `SlippageExceeded` (6000) if final output < this value.
    pub minimum_amount_out: u64,
    /// Ordered list of hops (1-5). Max 5 enforced on-chain.
    pub hops: Vec<HopDef>,
    /// Optional instructions to prepend (create ATA, wrap SOL, etc.).
    pub pre_instructions: Vec<Instruction>,
    /// Compute unit limit. Default: 300,000 per hop.
    pub compute_units: Option<u32>,
    /// Priority fee in microlamports per CU. Default: 100,000.
    pub priority_fee: Option<u64>,
    /// Pre-loaded Address Lookup Tables for transaction compression.
    pub address_lookup_tables: Vec<AddressLookupTableAccount>,
}

/// Result of a successful swap execution.
#[derive(Debug, Clone)]
pub struct SwapResult {
    /// Transaction signature.
    pub signature: Signature,
}

/// Result of a swap simulation.
#[derive(Debug, Clone)]
pub struct SimulationResult {
    /// Compute units consumed by the simulation.
    pub compute_units: u64,
    /// Program logs from the simulation.
    pub logs: Vec<String>,
    /// Output amount parsed from "Swap complete: input=X, output=Y" log.
    pub output_amount: Option<u64>,
}

/// A single transaction within a Jito bundle.
pub struct JitoBundleTx {
    /// Input amount in smallest token units.
    pub amount_in: u64,
    /// Minimum acceptable output (slippage protection).
    pub minimum_amount_out: u64,
    /// Ordered list of hops (1-5).
    pub hops: Vec<HopDef>,
    /// Optional instructions to prepend.
    pub pre_instructions: Vec<Instruction>,
    /// Compute unit limit override.
    pub compute_units: Option<u32>,
}

/// Configuration for a Jito bundle (multiple atomic transactions).
pub struct JitoBundleConfig<'a> {
    /// RPC client (for blockhash fetching).
    pub rpc_client: &'a solana_client::rpc_client::RpcClient,
    /// Keypair that signs all transactions.
    pub signer: &'a solana_sdk::signer::keypair::Keypair,
    /// Transactions to include in the bundle.
    pub transactions: Vec<JitoBundleTx>,
    /// Jito tip in lamports. Default: 1,000,000 (0.001 SOL).
    pub tip_lamports: Option<u64>,
    /// Priority fee in microlamports per CU. Default: 100,000.
    pub priority_fee: Option<u64>,
    /// Pre-loaded Address Lookup Tables.
    pub address_lookup_tables: Vec<AddressLookupTableAccount>,
    /// Override Jito block engine endpoints.
    pub jito_endpoints: Option<Vec<String>>,
}

/// Result of a Jito bundle submission.
#[derive(Debug, Clone)]
pub struct JitoBundleResult {
    /// Bundle ID returned by Jito.
    pub bundle_id: String,
    /// Endpoint that accepted the bundle.
    pub endpoint: String,
    /// Transaction signatures (one per TX in the bundle).
    pub signatures: Vec<String>,
    /// Bundle confirmation status.
    pub status: Option<String>,
}

/// Errors returned by the SDK.
#[derive(Debug, thiserror::Error)]
pub enum SdkError {
    #[error("RPC error: {0}")]
    Rpc(#[from] solana_client::client_error::ClientError),

    #[error("Simulation failed: {0}")]
    SimulationFailed(String),

    #[error("Transaction failed: {0}")]
    TransactionFailed(String),

    #[error("Timeout after {0} seconds")]
    Timeout(u64),

    #[error("No swap output found in logs")]
    OutputNotFound,

    #[error("Invalid hop count: {0} (must be 1-5)")]
    InvalidHopCount(usize),

    #[error("Jito error: {0}")]
    JitoError(String),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, SdkError>;
