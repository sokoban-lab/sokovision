//! Union-find over appearance indices.

#[allow(unused_imports)]
use creusot_std::prelude::{View, ensures, invariant, proof_assert, requires};

/// Disjoint sets with path halving, used to group appearances that look alike.
pub(super) struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    #[ensures(result.parent@.len() == len@)]
    #[ensures(forall<i> 0 <= i && i < len@ ==> result.parent@[i]@ == i)]
    pub fn new(len: usize) -> Self {
        let mut parent: Vec<usize> = Vec::with_capacity(len);
        let mut index = 0usize;
        #[invariant(index@ <= len@)]
        #[invariant(parent@.len() == index@)]
        #[invariant(forall<i> 0 <= i && i < index@ ==> parent@[i]@ == i)]
        while index < len {
            parent.push(index);
            index += 1;
        }
        Self { parent }
    }

    #[requires(index@ < self.parent@.len())]
    #[requires(forall<i> 0 <= i && i < self.parent@.len() ==> self.parent@[i]@ < self.parent@.len())]
    #[ensures(result@ < self.parent@.len())]
    #[ensures((^self).parent@.len() == self.parent@.len())]
    #[ensures((^self).parent@[result@]@ == result@)]
    #[ensures(forall<i> 0 <= i && i < (^self).parent@.len()
        ==> (^self).parent@[i]@ < (^self).parent@.len())]
    pub fn find(&mut self, mut index: usize) -> usize {
        let initial_len = self.parent.len();
        #[invariant(index@ < self.parent@.len())]
        #[invariant(self.parent@.len() == initial_len@)]
        #[invariant(forall<i> 0 <= i && i < self.parent@.len()
            ==> self.parent@[i]@ < self.parent@.len())]
        while self.parent[index] != index {
            let next = self.parent[self.parent[index]];
            proof_assert!(next@ < self.parent@.len());
            self.parent[index] = next;
            proof_assert!(forall<i> 0 <= i && i < self.parent@.len()
                ==> self.parent@[i]@ < self.parent@.len());
            index = next;
            proof_assert!(index@ < self.parent@.len());
        }
        proof_assert!(self.parent@[index@]@ == index@);
        let _ = initial_len;
        index
    }

    #[requires(left@ < self.parent@.len() && right@ < self.parent@.len())]
    #[requires(forall<i> 0 <= i && i < self.parent@.len() ==> self.parent@[i]@ < self.parent@.len())]
    #[ensures((^self).parent@.len() == self.parent@.len())]
    #[ensures(forall<i> 0 <= i && i < (^self).parent@.len()
        ==> (^self).parent@[i]@ < (^self).parent@.len())]
    pub fn union(&mut self, left: usize, right: usize) {
        let (left, right) = (self.find(left), self.find(right));
        if left != right {
            self.parent[right] = left;
        }
    }

    /// Every non-empty set, in root order. Each set keeps the order in which its
    /// members were given.
    #[cfg(not(creusot))]
    pub fn groups(&mut self, members: impl IntoIterator<Item = usize>) -> Vec<Vec<usize>> {
        let mut groups = vec![Vec::new(); self.parent.len()];
        for index in members {
            let root = self.find(index);
            groups[root].push(index);
        }
        groups.retain(|group| !group.is_empty());
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_transitively_and_keeps_order() {
        let mut set = DisjointSet::new(5);
        set.union(0, 3);
        set.union(3, 4);

        assert_eq!(set.find(4), set.find(0));
        assert_eq!(set.groups(0..5), vec![vec![0, 3, 4], vec![1], vec![2]]);
    }
}
