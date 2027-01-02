# Futures: which contracts Atlas opens (LIVE-R7)

His limits are in dollars, and the prop firm's system (ProjectX) doesn't say what a contract is priced in. So Atlas opens a contract only when the broker's own figures are those of one contract on the list below; everything else is refused
with the reason. Closing always works, and asks first when the worth in dollars isn't known. All of it is decided in Rust (`rust/crates/atlas-rules/src/futures.rs`); both apps hold a copy and both must say yes
(`traderules.js`, `FuturesRules.kt`). The cases: `tools/futures-fixtures.json`.

## To put to King Anjy

- **MCD, the micro Canadian dollar:** ProjectX's documentation shows it, the exchange's figures for it weren't found, and his firm's list doesn't name it. Refused until somebody confirms it.
- **Heating oil (HO):** its figures come from Barchart, not from the exchange's own page. They fit what was found of the exchange: its micro contract is 4,200 gallons, a tenth of them. It opens.
- **The ids of 26 contracts aren't documented** (marked below). They open by the second proof. One read of his firm's contract list with his sign-in, only if he says so, would give the ids and make it the first proof.
- **Nobody opened the exchange's pages themselves:** its site didn't answer this computer, so they were read as a search engine's excerpts on 2027-01-02. Where ProjectX documents a contract its figures agree in every row; for most of the others
  [another prop firm's table](https://tradeday.freshdesk.com/support/solutions/articles/103000008862) gives the same worth of a step. Someone who can open the pages should look once more.

## The two proofs

1. **The id is documented:** the code in the id, the name with its month, the step, and the worth of a step must all be that contract's.
2. **It isn't:** the same but for the code, and the code must not be another contract's.

In both the id must be a US one (`CON.F.US.`) and of the same month as the name. A made-up contract that shares the name but not the figures is refused, and so is anything missing, different or unreadable.

## Every contract that ProjectX or his firm lists publicly

Looked up on 2027-01-02. The id and the figures: [ProjectX, available contracts](https://gateway.docs.projectx.com/docs/api-reference/market-data/available-contracts/) and
[search contracts](https://gateway.docs.projectx.com/docs/api-reference/market-data/search-contracts/). Whether his firm offers it: [Topstep's list](https://help.topstep.com/en/articles/8284206-when-and-what-products-can-i-trade).
All are priced in dollars (grains, livestock and soybean oil in cents).

| Name | What | His firm lists it | Code in the id | Step | A step in dollars | A point in dollars | Atlas | Source of the figures |
|---|---|---|---|---|---|---|---|---|
| ES | E-mini S&P 500 | yes | `EP` | 0.25 | 12.5 | 50 | opens | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| MES | Micro E-mini S&P 500 | yes | `MES` | 0.25 | 1.25 | 5 | opens | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| NQ | E-mini Nasdaq-100 | yes | `ENQ` | 0.25 | 5 | 20 | opens | [E-mini Nasdaq-100 specs](https://www.cmegroup.com/markets/equities/nasdaq/e-mini-nasdaq-100.contractSpecs.html) |
| MNQ | Micro E-mini Nasdaq-100 | yes | `MNQ` | 0.25 | 0.5 | 2 | opens | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| RTY | E-mini Russell 2000 | yes | `RTY` | 0.1 | 5 | 50 | opens | [E-mini Russell 2000](https://www.cmegroup.com/education/courses/learn-about-e-mini-russell-2000-futures/introduction-to-e-mini-russell-2000) |
| M2K | Micro E-mini Russell 2000 | yes | `M2K` | 0.1 | 0.5 | 5 | opens | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| EMD | E-mini MidCap 400 | no | `EMD` | 0.1 | 10 | 100 | opens | [Micro E-mini FAQ](https://www.cmegroup.com/articles/faqs/micro-e-mini-equity-index-futures-frequently-asked-questions.html) |
| YM | E-mini Dow | yes | not documented | 1 | 5 | 5 | opens | [E-mini Dow](https://www.cmegroup.com/markets/equities/dow-jones/e-mini-dow), [Micro E-mini Dow specs](https://www.cmegroup.com/markets/equities/dow-jones/micro-e-mini-dow/specs) |
| MYM | Micro E-mini Dow | yes | not documented | 1 | 0.5 | 0.5 | opens | [E-mini Dow](https://www.cmegroup.com/markets/equities/dow-jones/e-mini-dow), [Micro E-mini Dow specs](https://www.cmegroup.com/markets/equities/dow-jones/micro-e-mini-dow/specs) |
| NKD | Nikkei 225 in dollars | yes | `NKD` | 5 | 25 | 5 | opens | [Nikkei fact card](https://www.cmegroup.com/trading/equity-index/files/nikkei-225-futures-and-options-fc.pdf) |
| MBT | Micro Bitcoin | yes | `MBT` | 5 | 0.5 | 0.1 | opens | [Micro Bitcoin specs](https://www.cmegroup.com/markets/cryptocurrencies/bitcoin/micro-bitcoin/specs) |
| MET | Micro Ether | yes | `GMET` | 0.5 | 0.05 | 0.1 | opens | [Micro Ether fact card](https://www.cmegroup.com/content/dam/cmegroup/markets/cryptocurrencies/files/micro-ether-futures-fact-card.pdf) |
| 6A | Australian dollar | yes | `DA6` | 0.00005 | 5 | 100,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| M6A | Micro AUD/USD | yes | `M6A` | 0.0001 | 1 | 10,000 | opens | [Micro FX](https://www.cmegroup.com/markets/microsuite/fx.html) |
| 6B | British pound | yes | `BP6` | 0.0001 | 6.25 | 62,500 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| M6B | Micro GBP/USD | yes | `M6B` | 0.0001 | 0.625 | 6,250 | opens | [Micro FX](https://www.cmegroup.com/markets/microsuite/fx.html) |
| 6C | Canadian dollar | yes | `CA6` | 0.00005 | 5 | 100,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| 6E | Euro | yes | `EU6` | 0.00005 | 6.25 | 125,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| M6E | Micro EUR/USD | yes | `M6E` | 0.0001 | 1.25 | 12,500 | opens | [Micro FX](https://www.cmegroup.com/markets/microsuite/fx.html) |
| E7 | E-mini Euro | yes | `EEU` | 0.0001 | 6.25 | 62,500 | opens | [rule filing 17-392](https://www.cmegroup.com/market-regulation/rule-filings/2017/10/17-392.pdf) |
| 6J | Japanese yen | yes | `JY6` | 0.0000005 | 6.25 | 12,500,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| 6S | Swiss franc | yes | `SF6` | 0.00005 | 6.25 | 125,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| 6M | Mexican peso | yes | `MX6` | 0.00001 | 5 | 500,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| 6N | New Zealand dollar | yes | `NE6` | 0.00005 | 5 | 100,000 | opens | [FX product guide](https://www.cmegroup.com/trading/fx/files/fx-product-guide-2023-us.pdf), [rule filing 22-564](https://www.cmegroup.com/content/dam/cmegroup/market-regulation/rule-filings/2022/12/22-564.pdf) |
| HE | Lean hogs | yes | `HE` | 0.025 | 10 | 400 | opens | [Livestock overview](https://www.cmegroup.com/education/courses/introduction-to-agriculture/livestock/the-livestock-overview), [Cattle overview](https://www.cmegroup.com/education/lessons/live-cattle-product-overview) |
| LE | Live cattle | yes | `GLE` | 0.025 | 10 | 400 | opens | [Livestock overview](https://www.cmegroup.com/education/courses/introduction-to-agriculture/livestock/the-livestock-overview), [Cattle overview](https://www.cmegroup.com/education/lessons/live-cattle-product-overview) |
| GF | Feeder cattle | no | `GF` | 0.025 | 12.5 | 500 | opens | [Livestock overview](https://www.cmegroup.com/education/courses/introduction-to-agriculture/livestock/the-livestock-overview), [Cattle overview](https://www.cmegroup.com/education/lessons/live-cattle-product-overview) |
| CL | Crude oil | yes | not documented | 0.01 | 10 | 1,000 | opens | [Crude Oil specs](https://www.cmegroup.com/markets/energy/crude-oil/light-sweet-crude.contractSpecs.html), [Micro WTI fact card](https://www.cmegroup.com/trading/energy/files/micro-wti-crude-oil-futures-fact-card.pdf) |
| MCL | Micro crude oil | yes | not documented | 0.01 | 1 | 100 | opens | [Crude Oil specs](https://www.cmegroup.com/markets/energy/crude-oil/light-sweet-crude.contractSpecs.html), [Micro WTI fact card](https://www.cmegroup.com/trading/energy/files/micro-wti-crude-oil-futures-fact-card.pdf) |
| QM | E-mini crude oil | yes | `NQM` | 0.025 | 12.5 | 500 | opens | [Crude Oil specs](https://www.cmegroup.com/markets/energy/crude-oil/light-sweet-crude.contractSpecs.html), [Micro WTI fact card](https://www.cmegroup.com/trading/energy/files/micro-wti-crude-oil-futures-fact-card.pdf) |
| NG | Natural gas | yes | not documented | 0.001 | 10 | 10,000 | opens | [Micro Henry Hub fact card](https://www.cmegroup.com/markets/energy/files/micro-henry-hub-natural-gas-fact-card.pdf) |
| MNG | Micro natural gas | yes | not documented | 0.001 | 1 | 1,000 | opens | [Micro Henry Hub fact card](https://www.cmegroup.com/markets/energy/files/micro-henry-hub-natural-gas-fact-card.pdf) |
| QG | E-mini natural gas | yes | `NQG` | 0.005 | 12.5 | 2,500 | opens | [Micro Henry Hub fact card](https://www.cmegroup.com/markets/energy/files/micro-henry-hub-natural-gas-fact-card.pdf) |
| RB | Gasoline (RBOB) | yes | not documented | 0.0001 | 4.2 | 42,000 | opens | [RBOB specs](https://www.cmegroup.com/markets/energy/refined-products/rbob-gasoline.contractSpecs.options.html) (the page of its options) |
| HO | Heating oil (ULSD) | yes | not documented | 0.0001 | 4.2 | 42,000 | opens | [Barchart, HO](https://www.barchart.com/futures/quotes/HO*0/profile) (not the exchange) |
| GC | Gold | yes | not documented | 0.1 | 10 | 100 | opens | [Micro Gold and Silver overview](https://www.cmegroup.com/education/lessons/micro-gold-and-micro-silver-futures-product-overview), [Micro Metals](https://www.cmegroup.com/markets/microsuite/metals.html) |
| MGC | Micro gold | yes | not documented | 0.1 | 1 | 10 | opens | [Micro Gold and Silver overview](https://www.cmegroup.com/education/lessons/micro-gold-and-micro-silver-futures-product-overview), [Micro Metals](https://www.cmegroup.com/markets/microsuite/metals.html) |
| SI | Silver | yes | not documented | 0.005 | 25 | 5,000 | opens | [Micro Gold and Silver overview](https://www.cmegroup.com/education/lessons/micro-gold-and-micro-silver-futures-product-overview), [Micro Metals](https://www.cmegroup.com/markets/microsuite/metals.html) |
| SIL | Micro silver | yes | not documented | 0.005 or 0.01 | 5 or 10 | 1,000 | opens | [COMEX chapter 121](https://www.cmegroup.com/rulebook/COMEX/1a/121.pdf) ($0.005), [Micro Metals](https://www.cmegroup.com/markets/microsuite/metals.html) ($0.01) |
| HG | Copper | yes | not documented | 0.0005 | 12.5 | 25,000 | opens | [Micro Copper FAQ](https://www.cmegroup.com/articles/faqs/micro-copper-futures-faq.html) |
| MHG | Micro copper | yes | not documented | 0.0005 | 1.25 | 2,500 | opens | [Micro Copper FAQ](https://www.cmegroup.com/articles/faqs/micro-copper-futures-faq.html) |
| PL | Platinum | yes | not documented | 0.1 | 5 | 50 | opens | [Platinum specs](https://www.cmegroup.com/markets/metals/precious/platinum/specs) |
| ZC | Corn | yes | not documented | 0.25 | 12.5 | 50 | opens | [Grain fact card](https://www.cmegroup.com/trading/agricultural/files/AC-268_Grains_FC_FINAL_SR.pdf), [Corn overview](https://www.cmegroup.com/education/lessons/corn-product-overview) |
| ZW | Wheat | yes | not documented | 0.25 | 12.5 | 50 | opens | [Grain fact card](https://www.cmegroup.com/trading/agricultural/files/AC-268_Grains_FC_FINAL_SR.pdf), [Corn overview](https://www.cmegroup.com/education/lessons/corn-product-overview) |
| ZS | Soybeans | yes | not documented | 0.25 | 12.5 | 50 | opens | [Grain fact card](https://www.cmegroup.com/trading/agricultural/files/AC-268_Grains_FC_FINAL_SR.pdf), [Corn overview](https://www.cmegroup.com/education/lessons/corn-product-overview) |
| ZM | Soybean meal | yes | not documented | 0.1 | 10 | 100 | opens | [CBOT chapter 13](https://www.cmegroup.com/rulebook/CBOT/II/13/13.pdf) |
| ZL | Soybean oil | yes | not documented | 0.01 or 0.005 | 6 or 3 | 600 | opens | [CBOT chapter 12](https://www.cmegroup.com/rulebook/CBOT/II/12/12.pdf) (1/100 cent), [Grain fact card](https://www.cmegroup.com/trading/agricultural/files/AC-268_Grains_FC_FINAL_SR.pdf) (5/1000) |
| ZT | 2-year note | yes | not documented | 0.00390625 | 7.8125 | 2,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| ZF | 5-year note | yes | not documented | 0.0078125 | 7.8125 | 1,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| ZN | 10-year note | yes | not documented | 0.015625 | 15.625 | 1,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| TN | Ultra 10-year note | yes | not documented | 0.015625 | 15.625 | 1,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| ZB | 30-year bond | yes | not documented | 0.03125 | 31.25 | 1,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| UB | Ultra bond | yes | not documented | 0.03125 | 31.25 | 1,000 | opens | [Treasury contract specifications](https://www.cmegroup.com/education/courses/introduction-to-treasuries/understand-treasuries-contract-specifications), [Basics of Treasury futures](https://www.cmegroup.com/trading/interest-rates/basics-of-us-treasury-futures.html) |
| SR3 | 3-month SOFR | no | `SR3` | 0.005 or 0.0025 | 12.5 or 6.25 | 2,500 | opens | [Three-Month SOFR specs](https://www.cmegroup.com/markets/interest-rates/stirs/three-month-sofr.contractSpecs.html) |
| MCD | Micro CAD/USD | no | `GMCD` | 0.0001 | 1 | 10,000 | refused, because the exchange's figures weren't found | ProjectX only |

**Not in either list, so refused:** contracts in another currency (NIY, the Nikkei in yen; one foreign currency against another, such as RP; the dollar in yuan); softs such as coffee, sugar and cocoa, which trade on another exchange (ICE) that his
firm doesn't offer; and the micro Treasury and micro grain contracts, which neither list names. Each is refused with the same plain sentence.

## Which contract a short name means

ProjectX's search gives back whatever is like the words. Before, Atlas took the first active contract that *began* with them, and failing that any active one: "SI" could become micro silver (SIL), and "gold" whatever came first. That was so on
the PC, on the phone and in the shadow trader. Now a full name is that contract, and a root is the active one of that very root in any month. When none or more than one product fits, nothing is sent, and he reads which ones were found.

## Treasuries

They are quoted in 32nds of a point: 110'16 is 110 and 16/32, or 110.5. ProjectX gives them as decimals, and all steps (1/32, 1/64, 1/128, 1/256) are exact in a computer's numbers, so nothing is rounded away; the cases were worked out apart, with
exact fractions. Two things guard against a slip: a price that isn't a whole number of steps, such as 110.16, is refused and says how to write it; and the question he allows gives each price once more in 32nds. What can't be caught is a slip that is a
price itself: 110.25 for 110'25. He sees "110'08" in the question then.
