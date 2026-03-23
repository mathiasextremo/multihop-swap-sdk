//! High-level swap execution and simulation via RPC.

use solana_sdk::compute_budget::ComputeBudgetInstruction;
use solana_sdk::message::{v0, VersionedMessage};
use solana_sdk::signer::Signer;
use solana_sdk::transaction::VersionedTransaction;

use crate::constants::DEFAULT_CU_PER_HOP;
use crate::instruction::build_swap_instruction;
use crate::sender::{parse_swap_output, send_and_confirm};
use crate::types::{Result, SdkError, SimulationResult, SwapConfig, SwapResult};

/// Execute a multi-hop swap in a single transaction via RPC.
///
/// # Workflow
/// 1. Build swap instruction from config
/// 2. Create versioned transaction with compute budget + pre-instructions + swap
/// 3. Sign and send via `send_and_confirm` (skip_preflight=true, polls for confirmation)
///
/// # Example
/// ```rust,ignore
/// let result = execute_swap(&SwapConfig {
///     rpc_client: &rpc,
///     signer: &keypair,
///     amount_in: 10_000_000,  // 0.01 SOL
///     minimum_amount_out: 850_000,
///     hops: vec![hop],
///     pre_instructions: vec![create_ata_ix],
///     compute_units: Some(400_000),
///     priority_fee: Some(100_000),
///     address_lookup_tables: alts,
/// })?;
/// println!("Confirmed: {}", result.signature);
/// ```
pub fn execute_swap(config: &SwapConfig) -> Result<SwapResult> {
    let swap_ix = build_swap_instruction(
        &config.signer.pubkey(),
        config.amount_in,
        config.minimum_amount_out,
        &config.hops,
    );

    let cu = config
        .compute_units
        .unwrap_or(DEFAULT_CU_PER_HOP * config.hops.len() as u32);
    let priority_fee = config.priority_fee.unwrap_or(crate::constants::DEFAULT_PRIORITY_FEE);

    let mut instructions = vec![
        ComputeBudgetInstruction::set_compute_unit_limit(cu),
        ComputeBudgetInstruction::set_compute_unit_price(priority_fee),
    ];
    instructions.extend_from_slice(&config.pre_instructions);
    instructions.push(swap_ix);

    let blockhash = config.rpc_client.get_latest_blockhash().map_err(SdkError::Rpc)?;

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
    eprintln!("  TX size: {} bytes", serialized.len());

    let signature = send_and_confirm(config.rpc_client, &tx, "Swap", 60)?;

    Ok(SwapResult { signature })
}

/// Simulate a multi-hop swap without submitting.
///
/// Returns compute units consumed, program logs, and the parsed output amount.
/// Throws `SdkError::SimulationFailed` if the simulation fails (e.g. SlippageExceeded).
///
/// # Example
/// ```rust,ignore
/// let sim = simulate_swap(&SwapConfig {
///     rpc_client: &rpc,
///     signer: &keypair,
///     amount_in: 10_000_000,
///     minimum_amount_out: 1,  // Use 1 for simulation to get actual output
///     hops: vec![hop],
///     ..Default::default()
/// })?;
/// println!("Output: {}, CU: {}", sim.output_amount.unwrap(), sim.compute_units);
/// ```
pub fn simulate_swap(config: &SwapConfig) -> Result<SimulationResult> {
    let swap_ix = build_swap_instruction(
        &config.signer.pubkey(),
        config.amount_in,
        config.minimum_amount_out,
        &config.hops,
    );

    let cu = config
        .compute_units
        .unwrap_or(DEFAULT_CU_PER_HOP * config.hops.len() as u32);
    let priority_fee = config.priority_fee.unwrap_or(crate::constants::DEFAULT_PRIORITY_FEE);

    let mut instructions = vec![
        ComputeBudgetInstruction::set_compute_unit_limit(cu),
        ComputeBudgetInstruction::set_compute_unit_price(priority_fee),
    ];
    instructions.extend_from_slice(&config.pre_instructions);
    instructions.push(swap_ix);

    let blockhash = config.rpc_client.get_latest_blockhash().map_err(SdkError::Rpc)?;

    let msg = v0::Message::try_compile(
        &config.signer.pubkey(),
        &instructions,
        &config.address_lookup_tables,
        blockhash,
    )
    .map_err(|e| SdkError::Other(format!("Compile error: {}", e)))?;

    let tx = VersionedTransaction::try_new(VersionedMessage::V0(msg), &[config.signer])
        .map_err(|e| SdkError::Other(format!("Sign error: {}", e)))?;

    let sim_result = config
        .rpc_client
        .simulate_transaction(&tx)
        .map_err(SdkError::Rpc)?;

    let sim = sim_result.value;

    if let Some(err) = sim.err {
        let logs = sim.logs.unwrap_or_default();
        // Include logs in error for debugging
        let log_excerpt: Vec<&String> = logs.iter().filter(|l| {
            l.contains("Error") || l.contains("failed") || l.contains("AnchorError")
        }).collect();
        return Err(SdkError::SimulationFailed(format!(
            "{:?}\n  Logs: {:?}",
            err, log_excerpt
        )));
    }

    let logs = sim.logs.unwrap_or_default();
    let compute_units = sim.units_consumed.unwrap_or(0);
    let output_amount = parse_swap_output(&logs).ok();

    Ok(SimulationResult {
        compute_units,
        logs,
        output_amount,
    })
}
