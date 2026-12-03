use std::cmp::min;
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub incoming_order_id: u64,
    pub resting_order_id: u64,
    pub price: u64,
    pub quantity: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookError {
    ZeroPrice,
    ZeroQuantity,
    OrderIdExhausted,
}

#[derive(Debug)]
struct RestingOrder {
    id: u64,
    remaining: u64,
}

#[derive(Debug)]
pub struct OrderBook {
    // BTreeMap keeps prices sorted. Each queue keeps same-price orders FIFO.
    bids: BTreeMap<u64, VecDeque<RestingOrder>>,
    asks: BTreeMap<u64, VecDeque<RestingOrder>>,
    next_order_id: u64,
}

impl OrderBook {
    pub fn new() -> Self {
        Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            next_order_id: 1,
        }
    }

    /// Add a limit order and return its ID plus any trades it caused.
    pub fn place_limit_order(
        &mut self,
        side: Side,
        price: u64,
        quantity: u64,
    ) -> Result<(u64, Vec<Trade>), BookError> {
        if price == 0 {
            return Err(BookError::ZeroPrice);
        }
        if quantity == 0 {
            return Err(BookError::ZeroQuantity);
        }

        let id = self.next_order_id;
        self.next_order_id = id.checked_add(1).ok_or(BookError::OrderIdExhausted)?;
        let mut remaining = quantity;
        let mut trades = Vec::new();

        self.match_order(id, side, price, &mut remaining, &mut trades);

        if remaining > 0 {
            let book_side = match side {
                Side::Buy => &mut self.bids,
                Side::Sell => &mut self.asks,
            };
            book_side
                .entry(price)
                .or_default()
                .push_back(RestingOrder { id, remaining });
        }

        Ok((id, trades))
    }

    fn match_order(
        &mut self,
        incoming_id: u64,
        side: Side,
        limit_price: u64,
        remaining: &mut u64,
        trades: &mut Vec<Trade>,
    ) {
        loop {
            if *remaining == 0 {
                break;
            }

            // A buy consumes the cheapest ask; a sell consumes the highest bid.
            let (best_price, opposite) = match side {
                Side::Buy => (self.asks.first_key_value().map(|(&p, _)| p), &mut self.asks),
                Side::Sell => (self.bids.last_key_value().map(|(&p, _)| p), &mut self.bids),
            };
            let Some(best_price) = best_price else { break };

            let crosses = match side {
                Side::Buy => best_price <= limit_price,
                Side::Sell => best_price >= limit_price,
            };
            if !crosses {
                break;
            }

            let remove_level = {
                let queue = opposite.get_mut(&best_price).expect("best price exists");
                let resting = queue.front_mut().expect("price level is not empty");
                let traded = min(*remaining, resting.remaining);
                resting.remaining -= traded;
                *remaining -= traded;
                trades.push(Trade {
                    incoming_order_id: incoming_id,
                    resting_order_id: resting.id,
                    price: best_price,
                    quantity: traded,
                });
                if resting.remaining == 0 {
                    queue.pop_front();
                }
                queue.is_empty()
            };
            if remove_level {
                opposite.remove(&best_price);
            }
        }
    }

    pub fn best_bid(&self) -> Option<u64> {
        self.bids.last_key_value().map(|(&price, _)| price)
    }

    pub fn best_ask(&self) -> Option<u64> {
        self.asks.first_key_value().map(|(&price, _)| price)
    }

    pub fn quantity_at(&self, side: Side, price: u64) -> u64 {
        let book_side = match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        };
        book_side
            .get(&price)
            .map(|orders| orders.iter().map(|order| order.remaining).sum())
            .unwrap_or(0)
    }
}

impl Default for OrderBook {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_crossing_orders_rest_in_the_book() {
        let mut book = OrderBook::new();
        let _ = book.place_limit_order(Side::Buy, 100, 5).unwrap();
        let (ask_id, trades) = book.place_limit_order(Side::Sell, 105, 3).unwrap();

        assert!(trades.is_empty());
        assert_eq!(ask_id, 2);
        assert_eq!(book.best_bid(), Some(100));
        assert_eq!(book.best_ask(), Some(105));
    }

    #[test]
    fn crossing_orders_trade_at_the_resting_price() {
        let mut book = OrderBook::new();
        let (resting_id, _) = book.place_limit_order(Side::Sell, 99, 4).unwrap();
        let (incoming_id, trades) = book.place_limit_order(Side::Buy, 100, 4).unwrap();

        assert_eq!(
            trades,
            vec![Trade {
                incoming_order_id: incoming_id,
                resting_order_id: resting_id,
                price: 99,
                quantity: 4,
            }]
        );
        assert_eq!(book.best_ask(), None);
    }

    #[test]
    fn partial_fill_leaves_the_remainder_resting() {
        let mut book = OrderBook::new();
        book.place_limit_order(Side::Sell, 100, 7).unwrap();
        book.place_limit_order(Side::Buy, 100, 3).unwrap();

        assert_eq!(book.quantity_at(Side::Sell, 100), 4);
        assert_eq!(book.best_ask(), Some(100));
    }

    #[test]
    fn best_price_is_matched_first() {
        let mut book = OrderBook::new();
        let (worse_id, _) = book.place_limit_order(Side::Sell, 102, 2).unwrap();
        let (better_id, _) = book.place_limit_order(Side::Sell, 101, 2).unwrap();
        let (_, trades) = book.place_limit_order(Side::Buy, 105, 3).unwrap();

        assert_eq!(trades[0].resting_order_id, better_id);
        assert_eq!(trades[0].price, 101);
        assert_eq!(trades[1].resting_order_id, worse_id);
        assert_eq!(trades[1].price, 102);
        assert_eq!(book.quantity_at(Side::Sell, 102), 1);
    }

    #[test]
    fn earlier_order_at_same_price_is_matched_first() {
        let mut book = OrderBook::new();
        let (first_id, _) = book.place_limit_order(Side::Sell, 100, 2).unwrap();
        let (second_id, _) = book.place_limit_order(Side::Sell, 100, 2).unwrap();
        let (_, trades) = book.place_limit_order(Side::Buy, 100, 3).unwrap();

        assert_eq!(trades[0].resting_order_id, first_id);
        assert_eq!(trades[1].resting_order_id, second_id);
        assert_eq!(book.quantity_at(Side::Sell, 100), 1);
    }

    #[test]
    fn rejects_zero_price_and_quantity() {
        let mut book = OrderBook::new();
        assert_eq!(
            book.place_limit_order(Side::Buy, 0, 1),
            Err(BookError::ZeroPrice)
        );
        assert_eq!(
            book.place_limit_order(Side::Buy, 1, 0),
            Err(BookError::ZeroQuantity)
        );
    }
}
