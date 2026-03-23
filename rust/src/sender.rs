//! Low-level transaction sending and log parsing utilities.

use regex::Regex;
use solana_client::rpc_client::RpcClient;
use solana_sdk::signature::Signature;
use solana_sdk::transaction::VersionedTransaction;
use std::time::{Duration, Instant};
use std::thread;

use crate::types::{SdkError, Result};

/// Send a versioned transaction and poll for confirmation.
///
/// Sends with `skip_preflight = true` for speed, then polls `getSignatureStatus`
/// every second until confirmed or timeout.
///
/// # Arguments
/// * `rpc` - RPC client
/// * `tx` - Signed versioned transaction
/// * `label` - Label for log messages (e.g. "Swap")
/// * `timeout_secs` - Maximum wait time (default: 60)
pub fn send_and_confirm(
    rpc: &RpcClient,
    tx: &VersionedTransaction,
    label: &str,
    timeout_secs: u64,
) -> Result<Signature> {
    let sig = rpc
        .send_transaction_with_config(
            tx,
            solana_client::rpc_config::RpcSendTransactionConfig {
                skip_preflight: true,
                ..Default::default()
            },
        )
        .map_err(SdkError::Rpc)?;

    let sig_str = sig.to_string();
    eprintln!("  {}: {}... (polling)", label, &sig_str[..20.min(sig_str.len())]);

    let start = Instant::now();
    let timeout = Duration::from_secs(timeout_secs);

    loop {
        if start.elapsed() > timeout {
            return Err(SdkError::Timeout(timeout_secs));
        }

        thread::sleep(Duration::from_secs(1));

        let status = rpc.get_signature_status(&sig).map_err(SdkError::Rpc)?;

        if let Some(result) = status {
            match result {
                Ok(()) => {
                    eprintln!("  {} confirmed!", label);
                    return Ok(sig);
                }
                Err(e) => {
                    return Err(SdkError::TransactionFailed(format!("{:?}", e)));
                }
            }
        }
    }
}

/// Parse the output amount from program logs.
///
/// Searches for the pattern `Swap complete: input=X, output=Y` and extracts Y.
///
/// # Returns
/// The output amount as u64, or `SdkError::OutputNotFound` if the pattern is not found.
pub fn parse_swap_output(logs: &[String]) -> Result<u64> {
    let re = Regex::new(r"Swap complete: input=\d+, output=(\d+)").unwrap();

    for log in logs {
        if let Some(caps) = re.captures(log) {
            if let Some(m) = caps.get(1) {
                return m
                    .as_str()
                    .parse::<u64>()
                    .map_err(|e| SdkError::Other(format!("Failed to parse output: {}", e)));
            }
        }
    }

    Err(SdkError::OutputNotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_swap_output_success() {
        let logs = vec![
            "Program log: Instruction: ExecuteSwap".to_string(),
            "Program log: Hop 0: amount_in=10000000, amount_out=855083".to_string(),
            "Program log: Swap complete: input=10000000, output=855083, min_expected=1".to_string(),
        ];
        let output = parse_swap_output(&logs).unwrap();
        assert_eq!(output, 855083);
    }

    #[test]
    fn test_parse_swap_output_not_found() {
        let logs = vec!["Program log: some other log".to_string()];
        assert!(parse_swap_output(&logs).is_err());
    }

    #[test]
    fn test_parse_swap_output_multi_hop() {
        let logs = vec![
            "Program log: Hop 0: amount_in=10000000, amount_out=854544".to_string(),
            "Program log: Hop 1: amount_in=854544, amount_out=9991685".to_string(),
            "Program log: Swap complete: input=10000000, output=9991685, min_expected=1".to_string(),
        ];
        let output = parse_swap_output(&logs).unwrap();
        assert_eq!(output, 9991685);
    }
}
