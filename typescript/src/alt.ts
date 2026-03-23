import {
  Connection,
  Keypair,
  PublicKey,
  TransactionMessage,
  VersionedTransaction,
  ComputeBudgetProgram,
  AddressLookupTableProgram,
  AddressLookupTableAccount,
} from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type { HopDef } from "./types";
import { sendAndConfirm } from "./sender";

export const MAX_ALT_ADDRESSES = 256;
export const ALT_EXTEND_BATCH = 20;

/**
 * Collect all unique addresses from hops for ALT inclusion.
 * Accepts one or more hop arrays (for multi-TX scenarios).
 */
export function collectAddresses(...hopSets: HopDef[][]): PublicKey[] {
  const seen = new Set<string>();
  const addresses: PublicKey[] = [];

  const add = (pk: PublicKey) => {
    const key = pk.toBase58();
    if (!seen.has(key)) {
      seen.add(key);
      addresses.push(pk);
    }
  };

  add(TOKEN_PROGRAM_ID);
  for (const hops of hopSets) {
    for (const hop of hops) {
      for (const acc of hop.accounts) add(acc.pubkey);
    }
  }
  return addresses;
}

/**
 * Extend an existing ALT with new addresses (batched).
 */
export async function extendAlt(
  connection: Connection,
  user: Keypair,
  altAddress: PublicKey,
  addresses: PublicKey[],
  priorityFee: number = 100_000,
): Promise<void> {
  for (let i = 0; i < addresses.length; i += ALT_EXTEND_BATCH) {
    const batch = addresses.slice(i, i + ALT_EXTEND_BATCH);
    const ix = AddressLookupTableProgram.extendLookupTable({
      lookupTable: altAddress,
      authority: user.publicKey,
      payer: user.publicKey,
      addresses: batch,
    });
    const { blockhash } = await connection.getLatestBlockhash("confirmed");
    const msg = new TransactionMessage({
      payerKey: user.publicKey,
      recentBlockhash: blockhash,
      instructions: [
        ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
        ix,
      ],
    }).compileToV0Message();
    const tx = new VersionedTransaction(msg);
    tx.sign([user]);
    await sendAndConfirm(connection, tx, `ALT Extend ${Math.floor(i / ALT_EXTEND_BATCH) + 1}`);
  }
  console.log("  Waiting for ALT activation...");
  await new Promise((r) => setTimeout(r, 3000));
}

/**
 * Create a new ALT and populate it with addresses.
 */
export async function createAlt(
  connection: Connection,
  user: Keypair,
  addresses: PublicKey[],
  priorityFee: number = 100_000,
): Promise<AddressLookupTableAccount> {
  const slot = await connection.getSlot("confirmed");
  const [createIx, altAddress] = AddressLookupTableProgram.createLookupTable({
    authority: user.publicKey,
    payer: user.publicKey,
    recentSlot: slot - 1,
  });

  const batches: PublicKey[][] = [];
  for (let i = 0; i < addresses.length; i += ALT_EXTEND_BATCH) {
    batches.push(addresses.slice(i, i + ALT_EXTEND_BATCH));
  }

  console.log(`  New ALT: ${altAddress.toBase58()} (${addresses.length} addr, ${batches.length} batch)`);

  // Batch 1: create + extend
  const extendIx1 = AddressLookupTableProgram.extendLookupTable({
    lookupTable: altAddress,
    authority: user.publicKey,
    payer: user.publicKey,
    addresses: batches[0],
  });
  const { blockhash: bh1 } = await connection.getLatestBlockhash("confirmed");
  const msg1 = new TransactionMessage({
    payerKey: user.publicKey,
    recentBlockhash: bh1,
    instructions: [
      ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
      createIx,
      extendIx1,
    ],
  }).compileToV0Message();
  const tx1 = new VersionedTransaction(msg1);
  tx1.sign([user]);
  await sendAndConfirm(connection, tx1, "ALT Create+Batch 1");

  for (let i = 1; i < batches.length; i++) {
    const ix = AddressLookupTableProgram.extendLookupTable({
      lookupTable: altAddress,
      authority: user.publicKey,
      payer: user.publicKey,
      addresses: batches[i],
    });
    const { blockhash } = await connection.getLatestBlockhash("confirmed");
    const msg = new TransactionMessage({
      payerKey: user.publicKey,
      recentBlockhash: blockhash,
      instructions: [
        ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
        ix,
      ],
    }).compileToV0Message();
    const tx = new VersionedTransaction(msg);
    tx.sign([user]);
    await sendAndConfirm(connection, tx, `ALT Batch ${i + 1}`);
  }

  console.log("  Waiting for ALT activation...");
  await new Promise((r) => setTimeout(r, 3000));

  const altInfo = await connection.getAddressLookupTable(altAddress);
  if (!altInfo.value) throw new Error("Failed to fetch ALT");
  console.log(`  ALT active with ${altInfo.value.state.addresses.length} addresses`);
  return altInfo.value;
}

/**
 * Load existing ALTs from env, extend if needed, create new ones for overflow.
 * Supports comma-separated ALT addresses in the env variable.
 *
 * @returns Array of ALT accounts covering all requested addresses
 */
export async function getOrReuseAlts(
  connection: Connection,
  user: Keypair,
  addresses: PublicKey[],
  envKey: string = "ALT_ADDRESS",
  priorityFee: number = 100_000,
): Promise<AddressLookupTableAccount[]> {
  const alts: AddressLookupTableAccount[] = [];
  let remaining = [...addresses];

  // 1. Load existing ALTs from env (comma-separated)
  const existingStr = process.env[envKey];
  if (existingStr) {
    const altKeys = existingStr.split(",").map((s) => s.trim()).filter(Boolean);
    for (const keyStr of altKeys) {
      try {
        const info = await connection.getAddressLookupTable(new PublicKey(keyStr));
        if (info.value) {
          alts.push(info.value);
          const existing = new Set(info.value.state.addresses.map((a) => a.toBase58()));
          remaining = remaining.filter((a) => !existing.has(a.toBase58()));
        } else {
          console.log(`  ALT ${keyStr.slice(0, 12)}... not found on-chain`);
        }
      } catch (e: any) {
        console.log(`  Could not load ALT ${keyStr.slice(0, 12)}...: ${e.message}`);
      }
    }
    console.log(`  Loaded ${alts.length} ALT(s), ${remaining.length} addresses still needed`);
  }

  if (remaining.length === 0) {
    console.log(`  All ${addresses.length} addresses covered!`);
    return alts;
  }

  // 2. Extend last ALT if it has capacity
  if (alts.length > 0) {
    const lastAlt = alts[alts.length - 1];
    const capacity = MAX_ALT_ADDRESSES - lastAlt.state.addresses.length;
    if (capacity > 0) {
      const toAdd = remaining.slice(0, capacity);
      remaining = remaining.slice(capacity);
      console.log(`  Extending ALT with ${toAdd.length} addresses (${capacity} slots free)...`);
      await extendAlt(connection, user, lastAlt.key, toAdd, priorityFee);
      const refreshed = await connection.getAddressLookupTable(lastAlt.key);
      if (refreshed.value) alts[alts.length - 1] = refreshed.value;
    }
  }

  // 3. Create new ALTs for overflow
  while (remaining.length > 0) {
    const batch = remaining.slice(0, MAX_ALT_ADDRESSES);
    remaining = remaining.slice(MAX_ALT_ADDRESSES);
    console.log(`  Creating new ALT for ${batch.length} addresses...`);
    const newAlt = await createAlt(connection, user, batch, priorityFee);
    alts.push(newAlt);
  }

  // 4. Print env update hint
  const altStr = alts.map((a) => a.key.toBase58()).join(",");
  console.log(`\n  >>> Update .env: ${envKey}=${altStr}`);
  return alts;
}
