//! Address Lookup Table (ALT) management for transaction size optimization.
//!
//! ALTs reduce transaction size by storing frequently-used account addresses
//! in an on-chain table. Each account reference becomes 1-2 bytes instead of 32.
//!
//! # Typical workflow
//! ```rust,ignore
//! let addresses = collect_addresses(&[&hops]);
//! let alts = get_or_reuse_alts(&rpc, &payer, &addresses, &existing_alt_keys, priority_fee)?;
//! // Pass `alts` to SwapConfig.address_lookup_tables
//! ```

use solana_sdk::address_lookup_table::state::AddressLookupTable;
use solana_sdk::address_lookup_table::{self, AddressLookupTableAccount};
use solana_sdk::compute_budget::ComputeBudgetInstruction;
use solana_sdk::message::{v0, VersionedMessage};
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signer::Signer;
use solana_sdk::signer::keypair::Keypair;
use solana_sdk::transaction::VersionedTransaction;
use solana_client::rpc_client::RpcClient;
use std::collections::HashSet;
use std::thread;
use std::time::Duration;

use crate::constants::{ALT_EXTEND_BATCH, MAX_ALT_ADDRESSES, TOKEN_PROGRAM_ID};
use crate::sender::send_and_confirm;
use crate::types::{HopDef, Result, SdkError};

/// Collect all unique addresses from one or more hop arrays.
///
/// Deduplicates addresses and always includes TOKEN_PROGRAM_ID.
/// The result can be used to populate or extend an ALT.
pub fn collect_addresses(hop_sets: &[&[HopDef]]) -> Vec<Pubkey> {
    let mut seen = HashSet::new();
    let mut addresses = Vec::new();

    // Always include TOKEN_PROGRAM_ID
    seen.insert(TOKEN_PROGRAM_ID);
    addresses.push(TOKEN_PROGRAM_ID);

    for hops in hop_sets {
        for hop in *hops {
            for meta in &hop.accounts {
                if seen.insert(meta.pubkey) {
                    addresses.push(meta.pubkey);
                }
            }
        }
    }

    addresses
}

/// Extend an existing ALT with new addresses, batching in groups of 20.
///
/// Waits 3 seconds after extension for ALT activation.
pub fn extend_alt(
    rpc: &RpcClient,
    payer: &Keypair,
    alt_address: &Pubkey,
    addresses: &[Pubkey],
    priority_fee: u64,
) -> Result<()> {
    for chunk in addresses.chunks(ALT_EXTEND_BATCH) {
        let extend_ix = address_lookup_table::instruction::extend_lookup_table(
            *alt_address,
            payer.pubkey(),
            Some(payer.pubkey()),
            chunk.to_vec(),
        );

        let priority_ix = ComputeBudgetInstruction::set_compute_unit_price(priority_fee);
        let blockhash = rpc.get_latest_blockhash().map_err(SdkError::Rpc)?;

        let msg = v0::Message::try_compile(
            &payer.pubkey(),
            &[priority_ix, extend_ix],
            &[],
            blockhash,
        )
        .map_err(|e| SdkError::Other(format!("Compile error: {}", e)))?;

        let tx = VersionedTransaction::try_new(VersionedMessage::V0(msg), &[payer])
            .map_err(|e| SdkError::Other(format!("Sign error: {}", e)))?;

        send_and_confirm(rpc, &tx, "ALT extend", 30)?;
    }

    // Wait for ALT activation
    thread::sleep(Duration::from_secs(3));
    Ok(())
}

/// Create a new ALT and populate it with addresses.
///
/// Creates the table in one transaction, then extends with batches of 20.
/// Returns the loaded `AddressLookupTableAccount`.
pub fn create_alt(
    rpc: &RpcClient,
    payer: &Keypair,
    addresses: &[Pubkey],
    priority_fee: u64,
) -> Result<AddressLookupTableAccount> {
    let slot = rpc.get_slot().map_err(SdkError::Rpc)?;

    let (create_ix, alt_address) = address_lookup_table::instruction::create_lookup_table(
        payer.pubkey(),
        payer.pubkey(),
        slot.saturating_sub(1),
    );

    eprintln!("  Creating ALT: {}", alt_address);

    // First batch of addresses to include with create
    let first_batch: Vec<Pubkey> = addresses
        .iter()
        .take(ALT_EXTEND_BATCH)
        .copied()
        .collect();

    let extend_ix = address_lookup_table::instruction::extend_lookup_table(
        alt_address,
        payer.pubkey(),
        Some(payer.pubkey()),
        first_batch,
    );

    let priority_ix = ComputeBudgetInstruction::set_compute_unit_price(priority_fee);
    let blockhash = rpc.get_latest_blockhash().map_err(SdkError::Rpc)?;

    let msg = v0::Message::try_compile(
        &payer.pubkey(),
        &[priority_ix, create_ix, extend_ix],
        &[],
        blockhash,
    )
    .map_err(|e| SdkError::Other(format!("Compile error: {}", e)))?;

    let tx = VersionedTransaction::try_new(VersionedMessage::V0(msg), &[payer])
        .map_err(|e| SdkError::Other(format!("Sign error: {}", e)))?;

    send_and_confirm(rpc, &tx, "ALT create", 30)?;

    // Extend with remaining batches
    if addresses.len() > ALT_EXTEND_BATCH {
        extend_alt(rpc, payer, &alt_address, &addresses[ALT_EXTEND_BATCH..], priority_fee)?;
    } else {
        thread::sleep(Duration::from_secs(3));
    }

    // Fetch and return the ALT
    let account = rpc
        .get_account(&alt_address)
        .map_err(SdkError::Rpc)?;

    let table = AddressLookupTable::deserialize(&account.data)
        .map_err(|e| SdkError::Other(format!("ALT deserialize error: {}", e)))?;

    Ok(AddressLookupTableAccount {
        key: alt_address,
        addresses: table.addresses.to_vec(),
    })
}

/// Load existing ALTs and extend/create as needed to cover all addresses.
///
/// Unlike the TS SDK which reads env vars, this function takes explicit ALT keys.
///
/// # Arguments
/// * `rpc` - RPC client
/// * `payer` - Keypair for signing ALT creation/extension
/// * `addresses` - All addresses that need to be in ALTs
/// * `existing_alt_keys` - Previously created ALT public keys to load first
/// * `priority_fee` - Priority fee for ALT management transactions
///
/// # Returns
/// Vec of loaded `AddressLookupTableAccount` covering all addresses.
pub fn get_or_reuse_alts(
    rpc: &RpcClient,
    payer: &Keypair,
    addresses: &[Pubkey],
    existing_alt_keys: &[Pubkey],
    priority_fee: u64,
) -> Result<Vec<AddressLookupTableAccount>> {
    let mut alts: Vec<AddressLookupTableAccount> = Vec::new();
    let mut covered: HashSet<Pubkey> = HashSet::new();

    // Load existing ALTs
    for alt_key in existing_alt_keys {
        match rpc.get_account(alt_key) {
            Ok(account) => {
                match AddressLookupTable::deserialize(&account.data) {
                    Ok(table) => {
                        let addrs = table.addresses.to_vec();
                        for addr in &addrs {
                            covered.insert(*addr);
                        }
                        eprintln!(
                            "  Loaded ALT {} ({} addresses)",
                            alt_key,
                            addrs.len()
                        );
                        alts.push(AddressLookupTableAccount {
                            key: *alt_key,
                            addresses: addrs,
                        });
                    }
                    Err(e) => {
                        eprintln!("  Warning: ALT {} deserialize failed: {}", alt_key, e);
                    }
                }
            }
            Err(e) => {
                eprintln!("  Warning: ALT {} not found: {}", alt_key, e);
            }
        }
    }

    // Determine remaining addresses
    let remaining: Vec<Pubkey> = addresses
        .iter()
        .filter(|a| !covered.contains(a))
        .copied()
        .collect();

    if remaining.is_empty() {
        return Ok(alts);
    }

    eprintln!("  {} addresses remaining to add to ALTs", remaining.len());

    // Try to extend the last ALT if it has capacity
    let mut remaining_slice = &remaining[..];
    if let Some(last_alt) = alts.last() {
        let capacity = MAX_ALT_ADDRESSES.saturating_sub(last_alt.addresses.len());
        if capacity > 0 {
            let to_add = remaining_slice.len().min(capacity);
            extend_alt(rpc, payer, &last_alt.key, &remaining_slice[..to_add], priority_fee)?;
            remaining_slice = &remaining_slice[to_add..];

            // Refresh the ALT
            let account = rpc.get_account(&last_alt.key).map_err(SdkError::Rpc)?;
            let table = AddressLookupTable::deserialize(&account.data)
                .map_err(|e| SdkError::Other(format!("ALT refresh error: {}", e)))?;
            let idx = alts.len() - 1;
            alts[idx].addresses = table.addresses.to_vec();
        }
    }

    // Create new ALTs for any overflow
    while !remaining_slice.is_empty() {
        let batch_size = remaining_slice.len().min(MAX_ALT_ADDRESSES);
        let new_alt = create_alt(rpc, payer, &remaining_slice[..batch_size], priority_fee)?;
        alts.push(new_alt);
        remaining_slice = &remaining_slice[batch_size..];
    }

    // Print all ALT keys for reference
    let alt_keys: Vec<String> = alts.iter().map(|a| a.key.to_string()).collect();
    eprintln!("  ALT keys: {}", alt_keys.join(","));

    Ok(alts)
}
