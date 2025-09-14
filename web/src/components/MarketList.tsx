"use client";

import { useEffect, useState } from "react";
import { view } from "@/lib/near";
import { nearConfig as config } from "@/lib/config";

type Market = {
  market_id: string;
  title: string;
  description: string;
  category: string;
  end_time: number;
  resolution_time: number;
  is_active: boolean;
};

export default function MarketList() {
  const [loading, setLoading] = useState(true);
  const [markets, setMarkets] = useState<Market[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    (async () => {
      try {
        // Try to fetch from contract first
        const result = await view<Market[]>({
          contractId: config.contracts.verifier,
          method: "get_markets",
          args: { category: null, is_active: true },
        });
        setMarkets(result || []);
      } catch (e: unknown) {
        console.warn("Contract call failed, using mock data:", e);
        
        // Fallback to mock data for demonstration
        const mockMarkets: Market[] = [
          {
            market_id: "market_1",
            title: "Will Bitcoin reach $100,000 by end of 2024?",
            description: "Prediction market for Bitcoin price reaching $100,000 by December 31, 2024",
            category: "crypto",
            end_time: 1735689600000000000, // Dec 31, 2024 in nanoseconds
            resolution_time: 1735776000000000000, // Jan 1, 2025 in nanoseconds
            is_active: true,
          },
          {
            market_id: "market_2", 
            title: "Will Ethereum 2.0 merge complete by Q2 2024?",
            description: "Prediction on Ethereum's transition to proof-of-stake consensus",
            category: "crypto",
            end_time: 1714521600000000000, // April 30, 2024 in nanoseconds
            resolution_time: 1714608000000000000, // May 1, 2024 in nanoseconds
            is_active: true,
          },
          {
            market_id: "market_3",
            title: "Will the US election result be decided by midnight?",
            description: "Prediction on election night results being clear by midnight",
            category: "politics", 
            end_time: 1731024000000000000, // Nov 5, 2024 in nanoseconds
            resolution_time: 1731110400000000000, // Nov 6, 2024 in nanoseconds
            is_active: true,
          }
        ];
        
        setMarkets(mockMarkets);
        setError(null); // Clear error since we have mock data
      } finally {
        setLoading(false);
      }
    })();
  }, []);

  if (loading) {
    return (
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
        {[...Array(6)].map((_, i) => (
          <div key={i} className="animate-pulse">
            <div className="bg-gray-800/50 rounded-2xl p-6 space-y-4">
              <div className="h-4 bg-gray-700 rounded w-3/4"></div>
              <div className="h-3 bg-gray-700 rounded w-1/2"></div>
              <div className="h-3 bg-gray-700 rounded w-full"></div>
              <div className="h-3 bg-gray-700 rounded w-2/3"></div>
            </div>
          </div>
        ))}
      </div>
    );
  }
  
  if (error) {
    return (
      <div className="text-center py-12">
        <div className="text-red-400 text-lg mb-2">Failed to load markets</div>
        <div className="text-gray-400 text-sm">{error}</div>
      </div>
    );
  }
  
  if (!markets.length) {
    return (
      <div className="text-center py-12">
        <div className="text-gray-400 text-lg mb-2">No active markets yet</div>
        <div className="text-gray-500 text-sm">Be the first to create a market!</div>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-4 sm:gap-6">
      {markets.map((m) => (
        <a 
          key={m.market_id} 
          href={`/trade?market=${encodeURIComponent(m.market_id)}`} 
          className="group relative overflow-hidden rounded-2xl bg-gradient-to-br from-gray-800/50 to-gray-900/50 backdrop-blur-sm border border-white/10 hover:border-white/20 transition-all duration-300 transform hover:scale-[1.02] hover:shadow-2xl min-h-[280px] sm:min-h-[320px]"
        >
          {/* Polymarket-style gradient overlay */}
          <div className="absolute inset-0 bg-gradient-to-br from-indigo-500/10 via-purple-500/5 to-pink-500/10 opacity-0 group-hover:opacity-100 transition-opacity duration-300"></div>
          
          <div className="relative p-4 sm:p-6 h-full flex flex-col">
            {/* Category Badge */}
            <div className="flex items-center justify-between mb-3 sm:mb-4">
              <span className={`inline-flex items-center px-2.5 py-1 sm:px-3 sm:py-1 rounded-full text-xs font-semibold ${
                m.category === 'crypto' ? 'bg-orange-500/20 text-orange-300 border border-orange-500/30' :
                m.category === 'politics' ? 'bg-blue-500/20 text-blue-300 border border-blue-500/30' :
                m.category === 'sports' ? 'bg-green-500/20 text-green-300 border border-green-500/30' :
                'bg-purple-500/20 text-purple-300 border border-purple-500/30'
              }`}>
                {m.category.toUpperCase()}
              </span>
              <div className="flex items-center gap-1.5">
                <div className="w-1.5 h-1.5 sm:w-2 sm:h-2 bg-green-400 rounded-full animate-pulse"></div>
                <span className="text-xs text-gray-400 font-medium">Active</span>
              </div>
            </div>

            {/* Market Title */}
            <h3 className="text-base sm:text-lg font-bold text-white mb-2 sm:mb-3 group-hover:text-indigo-300 transition-colors duration-300 line-clamp-2 leading-tight">
              {m.title}
            </h3>

            {/* Market Description */}
            <p className="text-sm text-gray-400 mb-4 sm:mb-5 line-clamp-2 leading-relaxed flex-grow">
              {m.description}
            </p>

            {/* Polymarket-style Price Display */}
            <div className="mb-4 sm:mb-5">
              <div className="flex items-center justify-between mb-2">
                <span className="text-xs sm:text-sm text-gray-500 font-semibold">YES</span>
                <span className="text-xs sm:text-sm text-gray-500 font-semibold">NO</span>
              </div>
              <div className="flex h-3 sm:h-4 bg-gray-700 rounded-full overflow-hidden">
                <div className="bg-gradient-to-r from-green-500 to-emerald-400 w-1/2 flex items-center justify-center">
                  <span className="text-xs sm:text-sm font-bold text-white">52¢</span>
                </div>
                <div className="bg-gradient-to-r from-red-500 to-pink-400 w-1/2 flex items-center justify-center">
                  <span className="text-xs sm:text-sm font-bold text-white">48¢</span>
                </div>
              </div>
            </div>

            {/* Market Stats */}
            <div className="flex items-center justify-between text-xs sm:text-sm text-gray-400 mt-auto">
              <div className="flex items-center gap-1.5">
                <svg className="w-3 h-3 sm:w-4 sm:h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
                </svg>
                <span className="font-medium truncate">
                  Ends {new Date(Number(m.end_time) / 1_000_000).toLocaleDateString('en-US', { 
                    month: 'short', 
                    day: 'numeric' 
                  })}
                </span>
              </div>
              <div className="flex items-center gap-1.5">
                <svg className="w-3 h-3 sm:w-4 sm:h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M17 20h5v-2a3 3 0 00-5.356-1.857M17 20H7m10 0v-2c0-.656-.126-1.283-.356-1.857M7 20H2v-2a3 3 0 015.356-1.857M7 20v-2c0-.656.126-1.283.356-1.857m0 0a5.002 5.002 0 019.288 0M15 7a3 3 0 11-6 0 3 3 0 016 0zm6 3a2 2 0 11-4 0 2 2 0 014 0zM7 10a2 2 0 11-4 0 2 2 0 014 0z" />
                </svg>
                <span className="font-medium">1.2k</span>
              </div>
            </div>

            {/* Hover Effect Arrow */}
            <div className="absolute top-3 right-3 sm:top-4 sm:right-4 opacity-0 group-hover:opacity-100 transition-opacity duration-300">
              <svg className="w-4 h-4 sm:w-5 sm:h-5 text-indigo-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M13 7l5 5m0 0l-5 5m5-5H6" />
              </svg>
            </div>
          </div>
        </a>
      ))}
    </div>
  );
}


