"use client";

import { useEffect, useState } from "react";
import { SmartWalletSDK } from "../../../src/frontend/smart_wallet_sdk";
import { nearConfig as config } from "@/lib/config";
import { showToast } from "@/lib/toast";

type SessionSdk = {
  initialize: (accountId: string) => Promise<void>;
  linkCrossChainAccount: (addr: string, chainId: number, pk: string) => Promise<unknown>;
  createSession: (
    permissions: {
      max_amount_per_intent: string;
      max_total_amount: string;
      allowed_markets: string[];
      allowed_intent_types: string[];
      gasless_enabled: boolean;
    },
    durationHours?: number,
  ) => Promise<string>;
  executeCrossChainIntent: (params: { marketId: string; intentType: string; outcome: number; amount: number }) => Promise<unknown>;
};

export default function SmartWalletPanel() {
  const [sdk, setSdk] = useState<SessionSdk | null>(null);
  const [accountId, setAccountId] = useState<string>("");
  const [linking, setLinking] = useState(false);
  const [creating, setCreating] = useState(false);
  const [executing, setExecuting] = useState(false);
  const [marketId, setMarketId] = useState("");

  useEffect(() => {
    (async () => {
      const s = new SmartWalletSDK(
        { networkId: config.networkId, nodeUrl: config.nodeUrl },
        {
          smartWallet: config.contracts.smartWallet,
          verifier: config.contracts.verifier,
          solver: config.contracts.solver,
        }
      );
      // Note: using Wallet Selector account would be ideal; prompt for now
      const acc = window.localStorage.getItem("near.accountId") || "";
      setAccountId(acc);
      if (acc) {
        await s.initialize(acc);
        setSdk(s as unknown as SessionSdk);
      }
    })();
  }, []);

  type EthereumProvider = { request: (args: { method: string; params?: unknown[] }) => Promise<unknown> };

  async function onLink() {
    if (!sdk) return;
    setLinking(true);
    try {
      const evm = (window as unknown as { ethereum?: EthereumProvider }).ethereum;
      let addr = "0x742d35cc6e8a00dc72b0a9e4a8c52a25c8c12345";
      let signature = "";
      if (evm) {
        const res = await evm.request({ method: "eth_requestAccounts" });
        const accounts = res as string[] | undefined;
        const first = accounts && accounts[0];
        if (first) {
          addr = first;
          const message = `Link ${addr} to NEAR account session`;
          const sigRes = await evm.request({ method: "personal_sign", params: [message, addr] });
          signature = String(sigRes);
        }
      }
      await sdk.linkCrossChainAccount(addr, 1, signature || "0x" + "a".repeat(130));
      showToast("Cross-chain account linked", 'success');
    } finally {
      setLinking(false);
    }
  }

  async function onCreateSession() {
    if (!sdk) return;
    setCreating(true);
    try {
      await sdk.createSession({
        max_amount_per_intent: "25000000", // 25 USDC (6dp)
        max_total_amount: "200000000", // 200 USDC (6dp)
        allowed_markets: [],
        allowed_intent_types: ["BuyShares", "SellShares"],
        gasless_enabled: true,
      }, 1);
      showToast("Session created", 'success');
    } finally {
      setCreating(false);
    }
  }

  async function onExecute() {
    if (!sdk || !marketId) return;
    setExecuting(true);
    try {
      await sdk.executeCrossChainIntent({
        marketId,
        intentType: "BuyShares",
        outcome: 1,
        amount: 10, // 10 USDC
      });
      showToast("Intent submitted via session", 'success');
    } finally {
      setExecuting(false);
    }
  }

  return (
    <div className="space-y-4 rounded-xl border border-neutral-800 bg-neutral-900 p-6">
      <h3 className="text-sm font-semibold text-neutral-300">Smart Wallet Session</h3>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <button disabled={!sdk || linking} onClick={onLink} className="rounded-md border border-neutral-700 px-3 py-2 text-sm hover:bg-neutral-800 disabled:opacity-50">{linking ? "Linking…" : "Link Cross-Chain Account"}</button>
        <button disabled={!sdk || creating} onClick={onCreateSession} className="rounded-md border border-neutral-700 px-3 py-2 text-sm hover:bg-neutral-800 disabled:opacity-50">{creating ? "Creating…" : "Create Session"}</button>
      </div>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <input value={marketId} onChange={(e) => setMarketId(e.target.value)} placeholder="market_id" className="w-full rounded border border-neutral-700 bg-neutral-950 px-3 py-2 text-sm outline-none focus:ring-2 focus:ring-indigo-600" />
        <button disabled={!sdk || executing || !marketId} onClick={onExecute} className="rounded-md bg-indigo-500 px-3 py-2 text-sm font-medium text-white hover:bg-indigo-400 disabled:opacity-50">{executing ? "Executing…" : "Execute Buy YES (10 USDC)"}</button>
      </div>
      {!accountId && <p className="text-xs text-neutral-500">Tip: connect a wallet on home first to set account ID.</p>}
    </div>
  );
}


