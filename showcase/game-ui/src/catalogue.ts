// Sable's stall: what she sells, for how much, under which tab. The price is
// the game's rule; the Shop component only shows it.
export interface Offer {
  /** The row of base/kit/items a purchase adds. */
  readonly row: string;
  readonly tab: "supplies" | "gear" | "rare";
  readonly price: number;
  /** The price before the fair's discount; 0 when there is none. */
  readonly was: number;
  readonly badge: "" | "sale" | "new";
  readonly featured: boolean;
  /** How many she has; 0 sells out. */
  readonly stock: number;
}

export const OFFERS: readonly Offer[] = [
  { row: "elixir", tab: "supplies", price: 48, was: 60, badge: "sale", featured: true, stock: 3 },
  { row: "herb", tab: "supplies", price: 12, was: 0, badge: "", featured: false, stock: 8 },
  { row: "bread", tab: "supplies", price: 6, was: 0, badge: "", featured: false, stock: 8 },
  { row: "buckler", tab: "gear", price: 95, was: 0, badge: "new", featured: false, stock: 1 },
  { row: "lantern", tab: "gear", price: 30, was: 0, badge: "", featured: false, stock: 2 },
  { row: "map", tab: "rare", price: 120, was: 0, badge: "", featured: false, stock: 1 },
  { row: "key", tab: "rare", price: 400, was: 0, badge: "", featured: false, stock: 1 },
];

export const STARTING_GOLD = 240;
