import {
  PublicKey,
  AccountMeta,
  TransactionInstruction,
} from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type { HopDef } from "./types";

export const PROGRAM_ID = new PublicKey("F6CXjPBu3WYQNCaXNaCFWE6X755gK4h3mK4Jagrjb4Cq");

export function computeDiscriminator(name: string = "execute_swap"): Buffer {
  const crypto = require("crypto");
  return crypto.createHash("sha256").update(`global:${name}`).digest().slice(0, 8);
}

/**
 * Build a swap instruction using the full balance of the input token account.
 * On-chain, amount_in=0 triggers reading the actual ATA balance before the first CPI.
 */
export function buildSwapInstructionFullBalance(
  user: PublicKey,
  minimumAmountOut: bigint,
  hops: HopDef[],
): TransactionInstruction {
  return buildSwapInstruction(user, 0n, minimumAmountOut, hops);
}

export function buildSwapInstruction(
  user: PublicKey,
  amountIn: bigint,
  minimumAmountOut: bigint,
  hops: HopDef[],
): TransactionInstruction {
  const disc = computeDiscriminator();

  // Compact hop blob: hop_count(1) + per_hop[dex(1)+acc(1)+out(1)+data_len(1)+data(N)]
  let hopBlobSize = 1; // hop_count u8
  for (const hop of hops) hopBlobSize += 1 + 1 + 1 + 1 + hop.hopData.length;

  // Total: disc(8) + amount_in(8) + min_out(8) + borsh_vec_len(4) + hopBlob
  const dataSize = 8 + 8 + 8 + 4 + hopBlobSize;

  const data = Buffer.alloc(dataSize);
  let offset = 0;

  disc.copy(data, offset); offset += 8;
  data.writeBigUInt64LE(amountIn, offset); offset += 8;
  data.writeBigUInt64LE(minimumAmountOut, offset); offset += 8;

  // Borsh Vec<u8> length prefix (total bytes of compact blob)
  data.writeUInt32LE(hopBlobSize, offset); offset += 4;

  // Compact blob: hop_count as u8
  data.writeUInt8(hops.length, offset); offset += 1;

  for (const hop of hops) {
    data.writeUInt8(hop.dexType, offset); offset += 1;
    data.writeUInt8(hop.accounts.length, offset); offset += 1;
    data.writeUInt8(hop.outputTokenIndex, offset); offset += 1;
    data.writeUInt8(hop.hopData.length, offset); offset += 1; // u8 instead of u32
    if (hop.hopData.length > 0) {
      hop.hopData.copy(data, offset);
      offset += hop.hopData.length;
    }
  }

  const remainingAccounts: AccountMeta[] = hops.flatMap((h) => h.accounts);

  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      ...remainingAccounts,
    ],
    data,
  });
}
