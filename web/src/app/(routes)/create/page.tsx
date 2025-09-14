"use client";

import { useState } from "react";
import { call } from "@/lib/near";
import { nearConfig as config } from "@/lib/config";

export default function CreateMarketPage() {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [date, setDate] = useState("");
  const [resolutionDate, setResolutionDate] = useState("");
  const [category, setCategory] = useState("crypto");
  const [resolver, setResolver] = useState(config.contracts.resolver);
  const [submitting, setSubmitting] = useState(false);
  const [txHash, setTxHash] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function onSubmit(e: React.FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    setError(null);
    setTxHash(null);
    try {
      const args: {
        title: string;
        description: string;
        end_time: number;
        resolution_time: number;
        category: string;
        resolver: string;
      } = {
        title,
        description,
        end_time: Math.floor(new Date(date).getTime() * 1_000_000), // ns
        resolution_time: Math.floor(new Date(resolutionDate).getTime() * 1_000_000), // ns
        category,
        resolver,
      };
      const res = await call({
        contractId: config.contracts.verifier,
        method: "create_market",
        args,
        gas: "150000000000000",
        deposit: "0",
      });
      const result = res as unknown as { transaction?: { hash?: string } };
      setTxHash(result?.transaction?.hash ?? null);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      setError(message);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <main className="min-h-screen bg-gradient-to-br from-slate-900 via-purple-900 to-slate-900">
      {/* Header */}
      <header className="sticky top-0 z-50 bg-gradient-to-r from-black/90 to-black/70 backdrop-blur-md border-b border-white/10">
        <div className="mx-auto flex max-w-7xl items-center justify-between px-6 py-4">
          <div className="flex items-center gap-3">
            <a href="/" className="flex items-center gap-2">
              <div className="size-10 rounded-lg bg-gradient-to-br from-indigo-500 to-purple-600 flex items-center justify-center">
                <span className="text-white font-bold text-lg">N</span>
              </div>
              <span className="text-xl font-bold bg-gradient-to-r from-white to-gray-300 bg-clip-text text-transparent">
                Near Intent
              </span>
            </a>
          </div>
        </div>
      </header>

      <div className="mx-auto max-w-4xl px-6 py-12">
        {/* Hero Section */}
        <div className="text-center mb-12">
          <h1 className="text-4xl md:text-6xl font-black text-white mb-4">
            Create a
            <span className="block bg-gradient-to-r from-indigo-400 via-purple-400 to-pink-400 bg-clip-text text-transparent">
              Prediction Market
            </span>
          </h1>
          <p className="text-xl text-gray-300 max-w-2xl mx-auto">
            Set up your own prediction market and let the community trade on real-world events
          </p>
        </div>

        {/* Form */}
        <div className="relative">
          <div className="absolute inset-0 bg-gradient-to-r from-indigo-500/20 via-purple-500/20 to-pink-500/20 rounded-3xl blur-xl"></div>
          <form onSubmit={onSubmit} className="relative space-y-8 rounded-3xl bg-gradient-to-br from-gray-800/50 to-gray-900/50 backdrop-blur-sm border border-white/10 p-8 shadow-2xl">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="space-y-2">
                <label className="block text-sm font-semibold text-white">Market Title</label>
                <input 
                  value={title} 
                  onChange={(e) => setTitle(e.target.value)} 
                  className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white placeholder-gray-400 backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200" 
                  placeholder="Will Bitcoin reach $100,000 by end of 2024?" 
                />
              </div>
              <div className="space-y-2">
                <label className="block text-sm font-semibold text-white">Category</label>
                <select 
                  value={category} 
                  onChange={(e) => setCategory(e.target.value)} 
                  className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200"
                >
                  <option value="crypto" className="bg-gray-800">Crypto & DeFi</option>
                  <option value="politics" className="bg-gray-800">Politics</option>
                  <option value="sports" className="bg-gray-800">Sports</option>
                  <option value="technology" className="bg-gray-800">Technology</option>
                  <option value="economics" className="bg-gray-800">Economics</option>
                </select>
              </div>
            </div>

            <div className="space-y-2">
              <label className="block text-sm font-semibold text-white">Description</label>
              <textarea 
                value={description} 
                onChange={(e) => setDescription(e.target.value)} 
                rows={4}
                className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white placeholder-gray-400 backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200 resize-none" 
                placeholder="Provide a detailed description of what this market is predicting..."
              />
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="space-y-2">
                <label className="block text-sm font-semibold text-white">Trading End Date</label>
                <input 
                  value={date} 
                  onChange={(e) => setDate(e.target.value)} 
                  type="datetime-local" 
                  className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200" 
                />
              </div>
              <div className="space-y-2">
                <label className="block text-sm font-semibold text-white">Resolution Date</label>
                <input 
                  value={resolutionDate} 
                  onChange={(e) => setResolutionDate(e.target.value)} 
                  type="datetime-local" 
                  className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200" 
                />
              </div>
            </div>

            <div className="space-y-2">
              <label className="block text-sm font-semibold text-white">Resolver Account</label>
              <input 
                value={resolver} 
                onChange={(e) => setResolver(e.target.value)} 
                className="w-full rounded-xl border border-white/20 bg-white/5 px-4 py-3 text-white placeholder-gray-400 backdrop-blur-sm focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 focus:outline-none transition-all duration-200" 
                placeholder="resolver.ashpk20.testnet" 
              />
            </div>

            <div className="flex flex-col sm:flex-row gap-4 pt-6">
              <button 
                disabled={submitting} 
                type="submit" 
                className="flex-1 inline-flex items-center justify-center gap-2 px-8 py-4 bg-gradient-to-r from-indigo-600 to-purple-600 text-white font-semibold rounded-xl hover:from-indigo-700 hover:to-purple-700 disabled:opacity-50 disabled:cursor-not-allowed transition-all duration-300 transform hover:scale-105 shadow-lg"
              >
                {submitting ? (
                  <>
                    <div className="w-5 h-5 border-2 border-white/30 border-t-white rounded-full animate-spin"></div>
                    Creating Market...
                  </>
                ) : (
                  <>
                    <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 6v6m0 0v6m0-6h6m-6 0H6" />
                    </svg>
                    Create Market
                  </>
                )}
              </button>
              <a 
                href="/" 
                className="flex-1 inline-flex items-center justify-center gap-2 px-8 py-4 bg-white/10 backdrop-blur-sm text-white font-semibold rounded-xl border border-white/20 hover:bg-white/20 transition-all duration-300"
              >
                <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M10 19l-7-7m0 0l7-7m-7 7h18" />
                </svg>
                Cancel
              </a>
            </div>

            {txHash && (
              <div className="mt-6 p-4 bg-green-500/10 border border-green-500/20 rounded-xl">
                <div className="flex items-center gap-2 text-green-400 font-medium mb-2">
                  <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M5 13l4 4L19 7" />
                  </svg>
                  Market Created Successfully!
                </div>
                <p className="text-sm text-gray-300 break-all">Transaction: {txHash}</p>
              </div>
            )}

            {error && (
              <div className="mt-6 p-4 bg-red-500/10 border border-red-500/20 rounded-xl">
                <div className="flex items-center gap-2 text-red-400 font-medium mb-2">
                  <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
                  </svg>
                  Error Creating Market
                </div>
                <p className="text-sm text-gray-300">{error}</p>
              </div>
            )}
          </form>
        </div>
      </div>
    </main>
  );
}


