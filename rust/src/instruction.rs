use sha2::{Sha256, Digest};
use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::pubkey::Pubkey;

use crate::constants::{PROGRAM_ID, TOKEN_PROGRAM_ID};
use crate::types::HopDef;

/// Compute the Anchor instruction discriminator.
///
/// Formula: SHA256("global:{name}")[0..8]
///
/// For `execute_swap`, the discriminator is computed from "global:execute_swap".
pub fn compute_discriminator(name: &str) -> [u8; 8] {
    let mut hasher = Sha256::new();
    hasher.update(format!("global:{}", name).as_bytes());
    let hash = hasher.finalize();
    let mut disc = [0u8; 8];
    disc.copy_from_slice(&hash[..8]);
    disc
}

/// Build the `execute_swap` instruction.
///
/// # Arguments
/// * `user` - Signer/payer public key
/// * `amount_in` - Input amount in smallest units (0 = full balance mode)
/// * `minimum_amount_out` - Minimum output amount (slippage protection)
/// * `hops` - Ordered list of swap hops (1-5)
///
/// # Panics
/// Panics if hops is empty or has more than 5 entries.
///
/// # Instruction data layout (compact)
/// ```text
/// [disc(8)] [amount_in(8 LE)] [min_out(8 LE)] [borsh_vec_len(4 LE)] [hop_blob...]
/// hop_blob: [hop_count(1)] [per_hop: dex_type(1) + acc_len(1) + out_idx(1) + data_len(1) + data(...)]
/// ```
pub fn build_swap_instruction(
    user: &Pubkey,
    amount_in: u64,
    minimum_amount_out: u64,
    hops: &[HopDef],
) -> Instruction {
    assert!(!hops.is_empty() && hops.len() <= 5, "hop count must be 1-5");

    let disc = compute_discriminator("execute_swap");

    // Compact hop blob: hop_count(1) + per_hop[dex(1)+acc(1)+out(1)+data_len(1)+data(N)]
    let mut hop_blob_size = 1usize; // hop_count u8
    for hop in hops {
        hop_blob_size += 1 + 1 + 1 + 1 + hop.hop_data.len();
    }

    // Total: disc(8) + amount_in(8) + min_out(8) + borsh_vec_len(4) + hop_blob
    let data_size = 8 + 8 + 8 + 4 + hop_blob_size;

    let mut data = vec![0u8; data_size];
    let mut offset = 0;

    // Discriminator
    data[offset..offset + 8].copy_from_slice(&disc);
    offset += 8;

    // amount_in (u64 LE)
    data[offset..offset + 8].copy_from_slice(&amount_in.to_le_bytes());
    offset += 8;

    // minimum_amount_out (u64 LE)
    data[offset..offset + 8].copy_from_slice(&minimum_amount_out.to_le_bytes());
    offset += 8;

    // Borsh Vec<u8> length prefix (total bytes of compact blob)
    data[offset..offset + 4].copy_from_slice(&(hop_blob_size as u32).to_le_bytes());
    offset += 4;

    // Compact blob: hop_count as u8
    data[offset] = hops.len() as u8;
    offset += 1;

    // Per-hop data
    for hop in hops {
        data[offset] = hop.dex_type as u8;
        offset += 1;

        data[offset] = hop.accounts.len() as u8;
        offset += 1;

        data[offset] = hop.output_token_index;
        offset += 1;

        data[offset] = hop.hop_data.len() as u8; // u8 instead of u32
        offset += 1;

        if !hop.hop_data.is_empty() {
            data[offset..offset + hop.hop_data.len()].copy_from_slice(&hop.hop_data);
            offset += hop.hop_data.len();
        }
    }

    // Build account keys
    let mut keys = vec![
        AccountMeta::new(*user, true),                  // user (signer, writable)
        AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false), // SPL Token program
    ];

    // Flatten all hop accounts
    for hop in hops {
        keys.extend_from_slice(&hop.accounts);
    }

    Instruction {
        program_id: PROGRAM_ID,
        accounts: keys,
        data,
    }
}

/// Build the `execute_swap` instruction in "full balance" mode.
///
/// When `amount_in = 0`, the on-chain program reads the actual balance
/// of the first hop's input token account and uses it as the swap amount.
///
/// Useful for consuming the exact token balance without rounding issues.
pub fn build_swap_instruction_full_balance(
    user: &Pubkey,
    minimum_amount_out: u64,
    hops: &[HopDef],
) -> Instruction {
    build_swap_instruction(user, 0, minimum_amount_out, hops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::DexType;

    #[test]
    fn test_discriminator() {
        let disc = compute_discriminator("execute_swap");
        // Verify it's 8 bytes and non-zero
        assert_eq!(disc.len(), 8);
        assert_ne!(disc, [0u8; 8]);
    }

    #[test]
    fn test_build_instruction_single_hop() {
        let user = Pubkey::new_unique();
        let account1 = Pubkey::new_unique();
        let account2 = Pubkey::new_unique();

        let hop = HopDef {
            dex_type: DexType::RaydiumCpmm,
            accounts: vec![
                AccountMeta::new(account1, false),
                AccountMeta::new(account2, false),
            ],
            output_token_index: 1,
            hop_data: vec![],
        };

        let ix = build_swap_instruction(&user, 1_000_000, 500_000, &[hop]);

        // Check program ID
        assert_eq!(ix.program_id, PROGRAM_ID);

        // Check accounts: user + token_program + 2 hop accounts = 4
        assert_eq!(ix.accounts.len(), 4);
        assert_eq!(ix.accounts[0].pubkey, user);
        assert!(ix.accounts[0].is_signer);

        // Compact layout: disc(8) + amount_in(8) + min_out(8) + borsh_vec_len(4) + hop_count(1) + per_hop[dex(1)+acc(1)+out(1)+data_len(1)]
        assert_eq!(ix.data.len(), 8 + 8 + 8 + 4 + 1 + (1 + 1 + 1 + 1));
        // amount_in at offset 8
        let amount_in = u64::from_le_bytes(ix.data[8..16].try_into().unwrap());
        assert_eq!(amount_in, 1_000_000);
        // min_out at offset 16
        let min_out = u64::from_le_bytes(ix.data[16..24].try_into().unwrap());
        assert_eq!(min_out, 500_000);
        // borsh vec len at offset 24 = total hop blob size (1 + 4 = 5)
        let borsh_len = u32::from_le_bytes(ix.data[24..28].try_into().unwrap());
        assert_eq!(borsh_len, 5);
        // hop_count at offset 28
        assert_eq!(ix.data[28], 1);
    }

    #[test]
    fn test_full_balance_mode() {
        let user = Pubkey::new_unique();
        let hop = HopDef {
            dex_type: DexType::RaydiumCpmm,
            accounts: vec![AccountMeta::new(Pubkey::new_unique(), false)],
            output_token_index: 0,
            hop_data: vec![],
        };

        let ix = build_swap_instruction_full_balance(&user, 1, &[hop]);
        let amount_in = u64::from_le_bytes(ix.data[8..16].try_into().unwrap());
        assert_eq!(amount_in, 0); // Full balance sentinel
    }
}
