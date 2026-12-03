//! Shortest routes, precomputed: for every destination, which street to take from every
//! intersection. Following a route is then one table lookup per intersection.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::city::{City, NO_EDGE};

pub const NO_HOP: u8 = u8::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Routing {
    nodes: usize,
    /// `next[dest * nodes + node]` is the out-edge slot to take at `node` when heading to `dest`.
    next: Vec<u8>,
}

impl Routing {
    pub fn build(city: &City) -> Self {
        let nodes = city.nodes.len();
        let slots = edge_slots(city);
        let mut next = vec![NO_HOP; nodes * nodes];

        let workers = worker_count().min(nodes);
        let rows_per_worker = nodes.div_ceil(workers);
        std::thread::scope(|scope| {
            for (worker, rows) in next.chunks_mut(rows_per_worker * nodes).enumerate() {
                let slots = &slots;
                scope.spawn(move || {
                    let mut search = Search::new(nodes);
                    for (index, row) in rows.chunks_mut(nodes).enumerate() {
                        let dest = worker * rows_per_worker + index;
                        search.routes_to(city, slots, dest, row);
                    }
                });
            }
        });

        Self { nodes, next }
    }

    /// The out-edge slot to take at `node` on the way to `dest`, or [`NO_HOP`] when already there.
    pub fn next_slot(&self, node: u16, dest: u16) -> u8 {
        self.next[usize::from(dest) * self.nodes + usize::from(node)]
    }

    /// The whole table, row per destination, as shipped to browsers and uploaded to the GPU.
    pub fn as_bytes(&self) -> &[u8] {
        &self.next
    }
}

fn worker_count() -> usize {
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// For each edge, its slot among the out-edges of the node it leaves.
fn edge_slots(city: &City) -> Vec<u8> {
    let mut slots = vec![NO_HOP; city.edges.len()];
    for out_edges in &city.out_edges {
        for (slot, &edge) in out_edges.iter().enumerate() {
            if edge != NO_EDGE {
                slots[usize::from(edge)] = slot as u8;
            }
        }
    }
    slots
}

struct Search {
    distance: Vec<u32>,
    queue: BinaryHeap<Reverse<(u32, u16)>>,
}

impl Search {
    fn new(nodes: usize) -> Self {
        Self {
            distance: vec![u32::MAX; nodes],
            queue: BinaryHeap::new(),
        }
    }

    /// Dijkstra outward from `dest`. Streets are symmetric, so the street a node was reached by,
    /// walked the other way, is that node's first step towards `dest`.
    fn routes_to(&mut self, city: &City, slots: &[u8], dest: usize, row: &mut [u8]) {
        self.distance.fill(u32::MAX);
        self.distance[dest] = 0;
        self.queue.push(Reverse((0, dest as u16)));

        while let Some(Reverse((travelled, node))) = self.queue.pop() {
            if travelled > self.distance[usize::from(node)] {
                continue;
            }
            for &edge in city.out_edges[usize::from(node)]
                .iter()
                .filter(|&&edge| edge != NO_EDGE)
            {
                let street = city.edges[usize::from(edge)];
                let candidate = travelled + u32::from(street.len);
                if candidate < self.distance[usize::from(street.to)] {
                    self.distance[usize::from(street.to)] = candidate;
                    row[usize::from(street.to)] = slots[usize::from(edge ^ 1)];
                    self.queue.push(Reverse((candidate, street.to)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityConfig;

    fn route_length(city: &City, routing: &Routing, from: u16, dest: u16) -> u32 {
        let mut node = from;
        let mut length = 0;
        let mut hops = 0;
        while node != dest {
            let street = city.edges[usize::from(city.out_edge(node, routing.next_slot(node, dest)))];
            length += u32::from(street.len);
            node = street.to;
            hops += 1;
            assert!(hops <= city.nodes.len(), "a route must not loop");
        }
        length
    }

    #[test]
    fn every_route_arrives_and_is_as_short_in_both_directions() {
        let city = City::generate(CityConfig {
            closed_street_percent: 40,
            ..CityConfig::small(5)
        });
        let routing = Routing::build(&city);
        let nodes = city.nodes.len() as u16;

        for from in 0..nodes {
            assert_eq!(routing.next_slot(from, from), NO_HOP);
            for dest in (from + 1)..nodes {
                assert_eq!(
                    route_length(&city, &routing, from, dest),
                    route_length(&city, &routing, dest, from)
                );
            }
        }
    }

    #[test]
    fn a_neighbour_is_reached_by_the_direct_street_or_something_shorter() {
        let city = City::generate(CityConfig::small(9));
        let routing = Routing::build(&city);

        for street in &city.edges {
            assert!(route_length(&city, &routing, street.from, street.to) <= u32::from(street.len));
        }
    }
}
