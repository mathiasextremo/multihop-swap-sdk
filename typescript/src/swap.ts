import {
  PublicKey,
  SystemProgram,
  TransactionMessage,
  VersionedTransaction,
  ComputeBudgetProgram,
  AddressLookupTableAccount,
} from "@solana/web3.js";
import { buildSwapInstruction } from "./instruction";
import { collectAddresses, getOrReuseAlts } from "./alt";
import { sendAndConfirm, submitJitoBundle, pollBundleStatus, parseSwapOutput, JITO_TIP_ACCOUNTS, JITO_ENDPOINTS } from "./sender";
import type { SwapConfig, SwapResult, JitoBundleConfig, JitoBundleResult, SimulationResult } from "./types";

const DEFAULT_PRIORITY_FEE = 100_000;
const DEFAULT_CU_PER_HOP = 300_000;
const DEFAULT_TIP_LAMPORTS = 1_000_000;

// ============================================================================
// executeSwap - Single TX via RPC
// ============================================================================

/**
 * Execute a multi-hop swap in a single transaction via RPC.
 *
 * @example
 * ```ts
 * import { executeSwap, makeOrcaHopData, DexType } from "solana-on-chain-v2/sdk";
 *
 * const result = await executeSwap({
 *   connection,
 *   signer: wallet,
 *   amountIn: 10_000_000n,
 *   minimumAmountOut: 9_500_000n,
 *   hops: [
 *     { dexType: DexType.OrcaWhirlpool, accounts: [...], outputTokenIndex: 7, hopData: makeOrcaHopData(false) },
 *   ],
 *   preInstructions: [createAtaIx, wrapSolIx],
 * });
 * console.log("Swap TX:", result.signature);
 * ```
 */
export async function executeSwap(config: SwapConfig): Promise<SwapResult> {
  const {
    connection,
    signer,
    amountIn,
    minimumAmountOut,
    hops,
    preInstructions = [],
    computeUnits,
    priorityFee = DEFAULT_PRIORITY_FEE,
    altEnvKey,
  } = config;

  // Resolve ALTs
  let alts: AddressLookupTableAccount[] = config.addressLookupTables ?? [];
  if (!config.addressLookupTables && altEnvKey !== null) {
    const altAddresses = collectAddresses(hops);
    alts = await getOrReuseAlts(connection, signer, altAddresses, altEnvKey ?? "ALT_ADDRESS", priorityFee);
  }

  // Build instruction
  const swapIx = buildSwapInstruction(signer.publicKey, amountIn, minimumAmountOut, hops);

  const cu = computeUnits ?? DEFAULT_CU_PER_HOP * hops.length;
  const { blockhash } = await connection.getLatestBlockhash("confirmed");

  const msg = new TransactionMessage({
    payerKey: signer.publicKey,
    recentBlockhash: blockhash,
    instructions: [
      ComputeBudgetProgram.setComputeUnitLimit({ units: cu }),
      ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
      ...preInstructions,
      swapIx,
    ],
  }).compileToV0Message(alts);

  const tx = new VersionedTransaction(msg);
  tx.sign([signer]);

  console.log(`  TX size: ${tx.serialize().length} bytes`);
  const signature = await sendAndConfirm(connection, tx, "Swap");

  return { signature };
}

// ============================================================================
// simulateSwap - Simulation only
// ============================================================================

/**
 * Simulate a swap without submitting it.
 *
 * @example
 * ```ts
 * const sim = await simulateSwap({
 *   connection,
 *   signer: wallet,
 *   amountIn: 10_000_000n,
 *   minimumAmountOut: 1n,
 *   hops: [...],
 *   preInstructions: [createAtaIx, wrapSolIx],
 * });
 * console.log(`CU: ${sim.computeUnits}, Output: ${sim.outputAmount}`);
 * ```
 */
export async function simulateSwap(config: SwapConfig): Promise<SimulationResult> {
  const {
    connection,
    signer,
    amountIn,
    minimumAmountOut,
    hops,
    preInstructions = [],
    computeUnits,
    priorityFee = DEFAULT_PRIORITY_FEE,
    altEnvKey,
  } = config;

  let alts: AddressLookupTableAccount[] = config.addressLookupTables ?? [];
  if (!config.addressLookupTables && altEnvKey !== null) {
    const altAddresses = collectAddresses(hops);
    alts = await getOrReuseAlts(connection, signer, altAddresses, altEnvKey ?? "ALT_ADDRESS", priorityFee);
  }

  const swapIx = buildSwapInstruction(signer.publicKey, amountIn, minimumAmountOut, hops);

  const cu = computeUnits ?? 1_000_000;
  const { blockhash } = await connection.getLatestBlockhash("confirmed");

  const msg = new TransactionMessage({
    payerKey: signer.publicKey,
    recentBlockhash: blockhash,
    instructions: [
      ComputeBudgetProgram.setComputeUnitLimit({ units: cu }),
      ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
      ...preInstructions,
      swapIx,
    ],
  }).compileToV0Message(alts);

  const tx = new VersionedTransaction(msg);
  tx.sign([signer]);

  const sim = await connection.simulateTransaction(tx, { replaceRecentBlockhash: true });
  const logs = sim.value.logs ?? [];

  if (sim.value.err) {
    console.error("  Simulation FAILED:", JSON.stringify(sim.value.err));
    for (const log of logs) console.error(`    ${log}`);
    throw new Error(`Simulation failed: ${JSON.stringify(sim.value.err)}`);
  }

  let outputAmount: bigint | undefined;
  try {
    outputAmount = parseSwapOutput(logs);
  } catch {}

  return {
    computeUnits: sim.value.unitsConsumed ?? 0,
    logs,
    outputAmount,
  };
}

// ============================================================================
// executeJitoBundle - Multi-TX atomic bundle
// ============================================================================

/**
 * Execute multiple swap transactions as a Jito bundle (atomic, MEV-protected).
 *
 * @example
 * ```ts
 * import { executeJitoBundle, DexType, makeOrcaHopData } from "solana-on-chain-v2/sdk";
 *
 * const result = await executeJitoBundle({
 *   connection,
 *   signer: wallet,
 *   transactions: [
 *     { amountIn: 10_000_000n, minimumAmountOut: 1n, hops: [...], preInstructions: [...] },
 *     { amountIn: 8_000_000n, minimumAmountOut: 1n, hops: [...] },
 *     { amountIn: 6_000_000n, minimumAmountOut: 1n, hops: [...] },
 *   ],
 *   tipLamports: 1_000_000,
 * });
 * console.log("Bundle ID:", result.bundleId);
 * ```
 */
export async function executeJitoBundle(config: JitoBundleConfig): Promise<JitoBundleResult> {
  const {
    connection,
    signer,
    transactions,
    tipLamports = DEFAULT_TIP_LAMPORTS,
    priorityFee = DEFAULT_PRIORITY_FEE,
    jitoEndpoints = JITO_ENDPOINTS,
    altEnvKey,
  } = config;

  // Resolve ALTs
  let alts: AddressLookupTableAccount[] = config.addressLookupTables ?? [];
  if (!config.addressLookupTables && altEnvKey !== null) {
    const allHops = transactions.map((t) => t.hops);
    const altAddresses = collectAddresses(...allHops);
    alts = await getOrReuseAlts(connection, signer, altAddresses, altEnvKey ?? "ALT_JITO_ADDRESS", priorityFee);
  }

  // All TXs share the same blockhash for Jito
  const { blockhash } = await connection.getLatestBlockhash("confirmed");

  const tipAccount = new PublicKey(
    JITO_TIP_ACCOUNTS[Math.floor(Math.random() * JITO_TIP_ACCOUNTS.length)]
  );

  const signedTxs: VersionedTransaction[] = [];

  for (let i = 0; i < transactions.length; i++) {
    const txDef = transactions[i];
    const isLast = i === transactions.length - 1;

    const swapIx = buildSwapInstruction(
      signer.publicKey,
      txDef.amountIn,
      txDef.minimumAmountOut,
      txDef.hops,
    );

    const cu = txDef.computeUnits ?? DEFAULT_CU_PER_HOP * txDef.hops.length;
    const instructions = [
      ComputeBudgetProgram.setComputeUnitLimit({ units: cu }),
      ComputeBudgetProgram.setComputeUnitPrice({ microLamports: priorityFee }),
      ...(txDef.preInstructions ?? []),
      swapIx,
    ];

    // Jito tip on last TX (NOT via ALT so block engine detects the write-lock)
    if (isLast) {
      instructions.push(
        SystemProgram.transfer({
          fromPubkey: signer.publicKey,
          toPubkey: tipAccount,
          lamports: tipLamports,
        }),
      );
    }

    const msg = new TransactionMessage({
      payerKey: signer.publicKey,
      recentBlockhash: blockhash,
      instructions,
    }).compileToV0Message(alts);

    const tx = new VersionedTransaction(msg);
    tx.sign([signer]);
    signedTxs.push(tx);

    console.log(`  TX${i + 1} size: ${tx.serialize().length} bytes`);
  }

  // Submit bundle
  console.log("\n  Submitting Jito bundle...");
  const { bundleId, endpoint } = await submitJitoBundle(signedTxs, jitoEndpoints);
  console.log(`  Bundle ID: ${bundleId}`);

  // Poll for landing
  console.log("  Polling for bundle landing...");
  const status = await pollBundleStatus(bundleId, endpoint);

  const signatures: string[] = [];
  if (status.transactions) {
    for (let i = 0; i < status.transactions.length; i++) {
      signatures.push(status.transactions[i]);
      console.log(`  TX${i + 1}: https://solscan.io/tx/${status.transactions[i]}`);
    }
  }

  return {
    bundleId,
    endpoint,
    signatures,
    status: status.confirmation_status,
  };
}
