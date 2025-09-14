"use client";

import { useState } from "react";
import { call } from "@/lib/near";
import { nearConfig as config } from "@/lib/config";
import { showToast } from "@/lib/toast";
import { SmartWalletSDK } from "../../../../../src/frontend/smart_wallet_sdk";

export default function TradeIntentPage() {
  const [market, setMarket] = useState("");
  const [side, setSide] = useState("buy_yes");
  const [amount, setAmount] = useState("");
  const [price, setPrice] = useState("");
  const [deadline, setDeadline] = useState("");
  const [orderType, setOrderType] = useState("Limit");
  const [useSession, setUseSession] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [txHash, setTxHash] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  function buildIntentArgs() {
    const intentId = `intent_${Date.now()}`;
    const isBuy = side.startsWith("buy");
    const outcome = side.endsWith("yes") ? 1 : 0;
    const maxPrice = isBuy && price ? Math.floor(parseFloat(price) * 100) : undefined; // bps
    const minPrice = !isBuy && price ? Math.floor(parseFloat(price) * 100) : undefined;

    return {
      intent_id: intentId,
      user: "", // contract derives when needed
      market_id: market,
      intent_type: isBuy ? "BuyShares" : "SellShares",
      outcome,
      amount: amount ? (parseFloat(amount) * 1_000_000).toString() : "0",
      max_price: maxPrice,
      min_price: minPrice,
      deadline: deadline ? Math.floor(new Date(deadline).getTime() * 1_000_000) : 0,
      order_type: orderType as "Market" | "Limit",
      cross_chain: null,
    } as const;
  }

  async function onSubmit() {
    setSubmitting(true);
    setError(null);
    setTxHash(null);
    try {
      if (useSession) {
        const acc = localStorage.getItem("near.accountId");
        if (!acc) throw new Error("Connect NEAR wallet first");
        const sdk = new SmartWalletSDK(
          { networkId: config.networkId, nodeUrl: config.nodeUrl },
          { smartWallet: config.contracts.smartWallet, verifier: config.contracts.verifier, solver: config.contracts.solver }
        );
        await sdk.initialize(acc);
        const intent = buildIntentArgs();
        await sdk.executeCrossChainIntent({
          marketId: intent.market_id,
          intentType: intent.intent_type,
          outcome: intent.outcome,
          amount: Number((Number(intent.amount) / 1_000_000).toFixed(0)),
        });
        showToast("Submitted via session", 'success');
        return;
      }

      const args = { intent: buildIntentArgs() } as Record<string, unknown>;
      const res = await call({
        contractId: config.contracts.verifier,
        method: "verify_intent",
        args,
        gas: "200000000000000",
        deposit: "0",
      });
      const result = res as unknown as { transaction?: { hash?: string } };
      setTxHash(result?.transaction?.hash ?? null);
      showToast("Intent submitted", 'success');
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      setError(message);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <main className="mx-auto min-h-screen max-w-3xl px-6 py-10">
      <h1 className="mb-6 text-2xl font-semibold">Buy / Sell Intent</h1>
      <div className="space-y-5 rounded-xl border border-white/10 bg-white/5 p-6 backdrop-blur">
        <div>
          <label className="block text-sm text-neutral-300">Market</label>
          <input value={market} onChange={(e) => setMarket(e.target.value)} className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600" placeholder="market_xxx.your.testnet" />
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label className="block text-sm text-neutral-300">Side</label>
            <select value={side} onChange={(e) => setSide(e.target.value)} className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600">
              <option value="buy_yes">Buy YES</option>
              <option value="buy_no">Buy NO</option>
              <option value="sell_yes">Sell YES</option>
              <option value="sell_no">Sell NO</option>
            </select>
          </div>
          <div>
            <label className="block text-sm text-neutral-300">Amount (USDC)</label>
            <input value={amount} onChange={(e) => setAmount(e.target.value)} type="number" className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600" placeholder="50" />
          </div>
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label className="block text-sm text-neutral-300">Limit Price ($)</label>
            <input value={price} onChange={(e) => setPrice(e.target.value)} type="number" step="0.01" className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600" placeholder="0.75" />
          </div>
          <div>
            <label className="block text-sm text-neutral-300">Deadline</label>
            <input value={deadline} onChange={(e) => setDeadline(e.target.value)} type="datetime-local" className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600" />
          </div>
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label className="block text-sm text-neutral-300">Order Type</label>
            <select value={orderType} onChange={(e) => setOrderType(e.target.value)} className="mt-1 w-full rounded border border-white/10 bg-black/40 px-3 py-2 outline-none backdrop-blur focus:ring-2 focus:ring-indigo-600">
              <option>Limit</option>
              <option>Market</option>
            </select>
          </div>
          <div className="flex items-end justify-end">
            <label className="flex items-center gap-2 text-sm text-neutral-300">
              <input type="checkbox" checked={useSession} onChange={(e) => setUseSession(e.target.checked)} />
              Use Smart Wallet session
            </label>
          </div>
        </div>
        <button disabled={submitting} onClick={onSubmit} className="rounded-md bg-white/90 px-4 py-2 text-sm font-semibold text-neutral-900 backdrop-blur hover:bg-white disabled:opacity-60">{submitting ? 'Submitting…' : 'Submit Intent'}</button>
        {txHash && (
          <p className="pt-2 text-xs text-neutral-400">Tx: {txHash}</p>
        )}
        {error && (
          <p className="pt-2 text-sm text-rose-400">{error}</p>
        )}
      </div>
    </main>
  );
}


