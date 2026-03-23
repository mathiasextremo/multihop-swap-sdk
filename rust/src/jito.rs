//! Jito bundle submission for MEV-protected atomic swaps.
//!
//! Jito bundles allow multiple transactions to be executed atomically:
//! either all succeed or none do. This is essential for arbitrage where
//! partial execution would result in losses.
//!
//! # Bundle rules
//! - All transactions share the same recent blockhash
//! - Jito tip is added to the LAST transaction only
//! - Tip must be a direct `SystemProgram::transfer` (NOT via ALT)
//! - Bundle is submitted to multiple endpoints with fallback

use solana_sdk::compute_budget::ComputeBudgetInstruction;
use solana_sdk::message::{v0, VersionedMessage};
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signer::Signer;
use solana_sdk::system_instruction;
use solana_sdk::transaction::VersionedTransaction;
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use crate::constants::{
    DEFAULT_CU_PER_HOP, DEFAULT_PRIORITY_FEE, DEFAULT_TIP_LAMPORTS,
    JITO_ENDPOINTS, JITO_TIP_ACCOUNTS,
};
use crate::instruction::build_swap_instruction;
use crate::types::{JitoBundleConfig, JitoBundleResult, Result, SdkError};

/// Execute multiple swap transactions as an atomic Jito bundle.
///
/// # Workflow
/// 1. Fetch single blockhash (shared by all TXs)
/// 2. Randomly select Jito tip account
/// 3. Build each transaction with swap instruction + compute budget
/// 4. Add tip instruction to LAST transaction only
/// 5. Submit bundle to Jito endpoints with fallback
/// 6. Poll for confirmation
///
/// # Example
/// ```rust,ignore
/// let result = execute_jito_bundle(&JitoBundleConfig {
///     rpc_client: &rpc,
///     signer: &keypair,
///     transactions: vec![tx1, tx2],
///     tip_lamports: Some(1_000_000),
///     address_lookup_tables: alts,
///     ..Default::default()
/// })?;
/// ```
pub fn execute_jito_bundle(config: &JitoBundleConfig) -> Result<JitoBundleResult> {
    let blockhash = config.rpc_client.get_latest_blockhash().map_err(SdkError::Rpc)?;

    // Random tip account
    let tip_idx = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos() as usize)
        % JITO_TIP_ACCOUNTS.len();
    let tip_account = Pubkey::from_str(JITO_TIP_ACCOUNTS[tip_idx])
        .map_err(|e| SdkError::Other(format!("Invalid tip account: {}", e)))?;

    let tip_lamports = config.tip_lamports.unwrap_or(DEFAULT_TIP_LAMPORTS);
    let priority_fee = config.priority_fee.unwrap_or(DEFAULT_PRIORITY_FEE);
    let mut signed_txs: Vec<VersionedTransaction> = Vec::new();

    for (i, bundle_tx) in config.transactions.iter().enumerate() {
        let is_last = i == config.transactions.len() - 1;

        let swap_ix = build_swap_instruction(
            &config.signer.pubkey(),
            bundle_tx.amount_in,
            bundle_tx.minimum_amount_out,
            &bundle_tx.hops,
        );

        let cu = bundle_tx
            .compute_units
            .unwrap_or(DEFAULT_CU_PER_HOP * bundle_tx.hops.len() as u32);

        let mut instructions = vec![
            ComputeBudgetInstruction::set_compute_unit_limit(cu),
            ComputeBudgetInstruction::set_compute_unit_price(priority_fee),
        ];
        instructions.extend_from_slice(&bundle_tx.pre_instructions);
        instructions.push(swap_ix);

        // Add tip on last TX (NOT via ALT to preserve write-lock detection)
        if is_last {
            instructions.push(system_instruction::transfer(
                &config.signer.pubkey(),
                &tip_account,
                tip_lamports,
            ));
        }

        let msg = v0::Message::try_compile(
            &config.signer.pubkey(),
            &instructions,
            &config.address_lookup_tables,
            blockhash,
        )
        .map_err(|e| SdkError::Other(format!("Compile error: {}", e)))?;

        let tx = VersionedTransaction::try_new(VersionedMessage::V0(msg), &[config.signer])
            .map_err(|e| SdkError::Other(format!("Sign error: {}", e)))?;

        let serialized = bincode::serialize(&tx).unwrap_or_default();
        eprintln!("  Bundle TX {}: {} bytes", i, serialized.len());

        signed_txs.push(tx);
    }

    // Submit bundle
    let endpoints = config
        .jito_endpoints
        .as_ref()
        .map(|e| e.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        .unwrap_or_else(|| JITO_ENDPOINTS.to_vec());

    let (bundle_id, endpoint) = submit_jito_bundle(&signed_txs, &endpoints)?;

    // Poll for status
    let status = poll_bundle_status(&bundle_id, &endpoint, 60)?;

    // Extract signatures
    let signatures: Vec<String> = signed_txs
        .iter()
        .map(|tx| bs58::encode(&tx.signatures[0]).into_string())
        .collect();

    Ok(JitoBundleResult {
        bundle_id,
        endpoint,
        signatures,
        status: Some(status),
    })
}

/// Submit a bundle of signed transactions to Jito block engines.
///
/// Tries each endpoint in order until one succeeds. Returns (bundle_id, endpoint).
fn submit_jito_bundle(
    txs: &[VersionedTransaction],
    endpoints: &[&str],
) -> Result<(String, String)> {
    let encoded: Vec<String> = txs
        .iter()
        .map(|tx| {
            let serialized = bincode::serialize(tx).unwrap();
            bs58::encode(&serialized).into_string()
        })
        .collect();

    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "sendBundle",
        "params": [encoded]
    });

    let client = reqwest::blocking::Client::new();
    let mut last_error = String::new();

    for endpoint in endpoints {
        match client.post(*endpoint).json(&body).send() {
            Ok(resp) => {
                match resp.json::<serde_json::Value>() {
                    Ok(json) => {
                        if let Some(err) = json.get("error") {
                            last_error = format!("{}: {}", endpoint, err);
                            eprintln!("  Jito {}: error {}", endpoint, err);
                            continue;
                        }
                        if let Some(result) = json.get("result").and_then(|r| r.as_str()) {
                            eprintln!("  Jito bundle submitted: {} via {}", result, endpoint);
                            return Ok((result.to_string(), endpoint.to_string()));
                        }
                        last_error = format!("{}: unexpected response", endpoint);
                    }
                    Err(e) => {
                        last_error = format!("{}: parse error: {}", endpoint, e);
                    }
                }
            }
            Err(e) => {
                last_error = format!("{}: {}", endpoint, e);
                eprintln!("  Jito {}: connection failed", endpoint);
            }
        }
    }

    Err(SdkError::JitoError(format!(
        "All Jito endpoints failed. Last error: {}",
        last_error
    )))
}

/// Poll a Jito bundle status until confirmed or timeout.
fn poll_bundle_status(
    bundle_id: &str,
    endpoint: &str,
    timeout_secs: u64,
) -> Result<String> {
    let client = reqwest::blocking::Client::new();
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getBundleStatuses",
        "params": [[bundle_id]]
    });

    let start = std::time::Instant::now();
    let timeout = Duration::from_secs(timeout_secs);

    loop {
        if start.elapsed() > timeout {
            return Err(SdkError::Timeout(timeout_secs));
        }

        thread::sleep(Duration::from_secs(2));

        match client.post(endpoint).json(&body).send() {
            Ok(resp) => {
                if let Ok(json) = resp.json::<serde_json::Value>() {
                    if let Some(status) = json
                        .pointer("/result/value/0/confirmation_status")
                        .and_then(|s| s.as_str())
                    {
                        if status == "confirmed" || status == "finalized" {
                            eprintln!("  Bundle {}: {}", bundle_id, status);
                            return Ok(status.to_string());
                        }
                    }
                }
            }
            Err(_) => {} // Retry on error
        }
    }
}
